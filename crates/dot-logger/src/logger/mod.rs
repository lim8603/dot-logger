//! Default execution layer: one builder, a default worker and `'static` writers.
//!
//! ```no_run
//! use dot_logger::logger::{Budget, Logger, Record, Retention, Schema, EncodeError, WriterQuota};
//! use std::time::Duration;
//!
//! struct Pose([u8; 8]);
//! impl Record for Pose {
//!     const SCHEMA: Schema = Schema::new(1, 1, "pose");
//!     fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
//!         out.get_mut(..8).ok_or(EncodeError)?.copy_from_slice(&self.0);
//!         Ok(8)
//!     }
//! }
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! std::fs::create_dir_all(".logger")?;
//! let logger = Logger::builder()
//!     .budget(Budget::new()
//!         .memory_bytes(64 << 20)
//!         .sync_every(Duration::from_millis(100))
//!         .drop_deadline(Duration::from_secs(3))
//!         .writer_quota(WriterQuota::small(256, 64)))
//!     .file_output(".logger", Retention::ring(1 << 30))
//!     .channel::<Pose>("robot/pose")
//!     .writer("control")
//!     .start()?;
//! let pose = logger.channel::<Pose>("robot/pose")?;
//! let mut writer = logger.take_writer("control")?;
//! std::thread::spawn(move || { let _ = writer.try_log(pose, &Pose([0; 8])); }).join().ok();
//! let report = logger.shutdown(Duration::from_secs(3))?;
//! # let _ = report;
//! # Ok(()) }
//! ```
//!
//! # Outputs and what each guarantees
//!
//! A logger has file outputs ([`LoggerBuilder::file_output`](crate::logger::LoggerBuilder::file_output)), at most one
//! network output (`LoggerBuilder::network_output`, feature `remote`), or
//! both. The legacy `LoggerBuilder::remote` tap serves copies next to files
//! and cannot be combined with a network output.
//!
//! | Outputs | Durability | By the shutdown deadline | Who knows about losses | [`Health::durability`](crate::logger::Health::durability) |
//! |---|---|---|---|---|
//! | Files only | Synchronized every `sync_every` | Records written and synchronized | The logger: shutdown report and the `.logger/loss` topic in the files | `File { sync_every }` |
//! | Files + `remote()` tap | Files as above | Files only; shutdown does not wait for the tap | Files: the logger. Tap copies: the logger counts the copies dropped on a full window (`gap`), never sent at shutdown (`cut`) and sent without an acknowledgement (`unacked`) in `FacadeReport::tap` and live in `Health::tap` (feature `remote`); the subscriber sees the gaps, a plain subscription is not told of the rest | `File { .. }` |
//! | Files + network output | Files as above; copies are not stored | Files written and synchronized. Copies: sent and acknowledged where possible; what is still queued or unacknowledged at the deadline is counted as lost | Files: the logger. Network: `Health::network` accounting and the subscriber's gaps | `File { .. }` |
//! | Network output only | None: records live in memory only | Copies sent and acknowledged where possible; at the deadline the rest is counted as lost | `Health::network` accounting (and the optional `NetworkOutput::loss_file`) and the subscriber's gaps | `None` |
//!
//! The network output waits for acknowledgements until the deadline (or a
//! subscriber's lease); then it stops waiting and settles the counts.
//!
//! With no file output (no record file; an explicit
//! `NetworkOutput::loss_file` is still written), [`Plan::sync_every`](crate::logger::Plan::sync_every) is [`Duration::ZERO`](std::time::Duration::ZERO) (no
//! periodic sync; a given `Budget::sync_every` is reported as
//! [`PlanWarning::Unused`](crate::logger::PlanWarning::Unused)), `drop_deadline` is still required,
//! [`Logger::directories`](crate::logger::Logger::directories) is empty and [`Logger::mark_event`](crate::logger::Logger::mark_event) returns
//! [`EventError::NotConfigured`](crate::logger::EventError::NotConfigured).
//!
//! At shutdown, [`Shutdown::Closed`](crate::logger::Shutdown::Closed) waits only for the configured outputs.
//! [`FacadeReport::is_success`](crate::logger::FacadeReport::is_success) judges the file side
//! ([`FacadeReport::files_complete`](crate::logger::FacadeReport::files_complete): every record written, synchronized and
//! published by the deadline; with no file output, the core closed in time).
//! `FacadeReport::is_lossless` adds the network side: its counts are final
//! and `FacadeReport::network_loss` is zero. A copy that reached no
//! subscriber is a counted loss, so a network-only logger with nobody
//! listening succeeds but is not lossless.
//!
//! The detailed modules remain the advanced path. Ownership: the shared
//! capture core lives behind one management-held `Arc`; each
//! [`crate::logger::Writer`] owns its endpoint and only builds borrowed views of the core.

mod affinity;
mod budget;
mod config;
#[cfg(feature = "config-file")]
mod config_file;
mod disk;
mod event;
mod health;
mod host;
#[cfg(feature = "remote")]
mod loss_file;
#[cfg(feature = "remote")]
mod network;
mod output;
#[cfg(all(test, any(unix, windows)))]
mod path_tests;
mod preset;
mod remote;
#[cfg(feature = "tracing-adapter")]
mod sink;
#[cfg(feature = "remote")]
mod switch;
#[cfg(all(test, any(unix, windows)))]
mod tests;
mod writer;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Diagnostic severity of a record ([`Channel::at`]) and the threshold of
/// [`ChannelOptions::important_from`]; the same type as
/// `dot_logger::capture::Level`.
pub use crate::capture::Level;
pub use budget::{Budget, EventWindow, Retention, WriterQuota};
pub use config::{LoggerConfig, PlanSources, ValueSource};
#[cfg(feature = "config-file")]
pub use config_file::{ConfigFileError, ConfigFileErrorKind};
pub use event::{EventError, EventMark};
pub use health::{Degradation, Durability, Failure, Health, HealthState, OutputHealth, WritePath};
#[cfg(feature = "remote")]
pub use network::{NetworkHealth, RingCounts, SubscriptionCounts, SubscriptionReport};
#[cfg(feature = "remote")]
pub use output::NetworkOutput;
pub use preset::{Preset, Sizing};
#[cfg(feature = "tracing-adapter")]
pub use sink::TracingSink;
#[cfg(feature = "remote")]
pub use switch::{CommandId, OutputState, SwitchError, SwitchReceipt, SwitchStatus};
pub use writer::{Channel, EncodeError, LogError, Logged, Record, Schema, Writer};

use crate::capture::{
    CaptureBuildError, CaptureOwner, ChannelConfig, Importance, ImportanceMapping,
};
use crate::completion::ProducerRange;
use crate::config::{
    ConfigError as CoreConfigError, MemoryBudget, Resource, SessionBuilder, ValidatedConfig,
};
use crate::control::config_update::ConfigUpdateError;
use crate::control::{ControlError, ShutdownReport};
use crate::routing::RoutingError;
use crate::storage::{RetentionError, StorageChannel, StorageError};

use health::Shared;
use host::{Command, HostPlan, ShutdownProgress};
use writer::Owned;

/// A loss value or declaration that `start()` requires but did not receive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Missing {
    /// No `budget(...)` (or preset) was supplied.
    Budget,
    /// `Budget::memory_bytes`.
    Memory,
    /// `Budget::sync_every`.
    SyncEvery,
    /// `Budget::drop_deadline`.
    DropDeadline,
    /// A writer has no quota and the budget has no default `writer_quota`.
    WriterQuota,
    /// No output of any kind (`file_output`, `file_output_named` or
    /// `network_output`).
    Output,
    /// No `channel`.
    Channel,
    /// No `writer`.
    Writer,
    /// An [`EventWindow`] without [`hold`](EventWindow::hold).
    EventHold,
    /// An [`EventWindow`] without [`limits`](EventWindow::limits).
    EventLimits,
}

/// Why `start()` failed. Nothing is left running and no namespace remains.
#[derive(Debug)]
#[non_exhaustive]
pub enum StartError {
    /// Required values or declarations are absent; all of them are listed.
    Missing(Vec<Missing>),
    /// A topic, writer or output name was declared twice, or a name is
    /// empty. Output names are unique among outputs only.
    Duplicate,
    /// Declarations that cannot be combined: a second `network_output`, or a
    /// `network_output` together with `remote`/`remote_with` (0.2 serves one
    /// remote listener).
    Conflict,
    /// A value is zero or inconsistent (for example raw slots without bytes,
    /// an Important reserve not below the small slots, or an event window
    /// on a continuous output or with zero limits).
    InvalidBudget,
    /// A channel's output selection is empty, repeats an output, names an
    /// output index or name that was not declared, or mixes
    /// [`ChannelOptions::outputs`] with [`ChannelOptions::outputs_named`].
    /// Also: a selection by index inside a [`LoggerConfig`], or a final
    /// selection by index once a configuration replaced the outputs
    /// (API §25.3).
    InvalidOutputs,
    /// A [`LoggerConfig`] assigns a policy or quota to a topic or writer
    /// that code never registered (`channel`, `writer`; API §25.3).
    Undeclared,
    /// The memory budget is short: `resource` needs `required` bytes.
    Budget {
        /// Partition that does not fit.
        resource: Resource,
        /// Bytes it needs.
        required: usize,
        /// Bytes it was given.
        available: usize,
    },
    /// A retention size is below the smallest valid segment, or below an
    /// event window's protected bytes plus two segments.
    Retention {
        /// Smallest acceptable retention bytes.
        required: u64,
        /// Configured retention bytes.
        available: u64,
    },
    /// Platform or configuration validation failed.
    Config(CoreConfigError),
    /// Ingress construction failed.
    Capture(CaptureBuildError),
    /// Routing construction failed.
    Routing(RoutingError),
    /// Control construction or operation failed.
    Control(ControlError),
    /// File output construction failed.
    Storage(RetentionError),
    /// Thread or filesystem error.
    Io(std::io::Error),
    /// The default worker stopped before it was ready.
    WorkerFailed,
    /// Remote limits are invalid or the listener could not bind.
    #[cfg(feature = "remote")]
    Remote(crate::adapters::remote::RemoteError),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(missing) => write!(f, "missing required values: {missing:?}"),
            Self::Budget {
                resource,
                required,
                available,
            } => write!(
                f,
                "{resource:?} needs {required} bytes but the budget gives {available}"
            ),
            Self::Retention {
                required,
                available,
            } => write!(
                f,
                "retention of {available} bytes is below the minimum {required}"
            ),
            other => write!(f, "logger start failed: {other:?}"),
        }
    }
}
impl std::error::Error for StartError {}

fn budget_error(error: &CoreConfigError) -> Option<StartError> {
    match *error {
        CoreConfigError::BudgetExceeded {
            resource,
            required,
            available,
        } => Some(StartError::Budget {
            resource,
            required,
            available,
        }),
        _ => None,
    }
}
impl From<CoreConfigError> for StartError {
    fn from(error: CoreConfigError) -> Self {
        budget_error(&error).unwrap_or(Self::Config(error))
    }
}
impl From<CaptureBuildError> for StartError {
    fn from(error: CaptureBuildError) -> Self {
        match &error {
            CaptureBuildError::Config(e) => budget_error(e).unwrap_or(Self::Capture(error)),
            _ => Self::Capture(error),
        }
    }
}
impl From<RoutingError> for StartError {
    fn from(error: RoutingError) -> Self {
        match &error {
            RoutingError::Config(e) => budget_error(e).unwrap_or(Self::Routing(error)),
            _ => Self::Routing(error),
        }
    }
}
impl From<ControlError> for StartError {
    fn from(error: ControlError) -> Self {
        match &error {
            ControlError::Config(e) => budget_error(e).unwrap_or(Self::Control(error)),
            _ => Self::Control(error),
        }
    }
}
impl From<crate::completion::CompletionError> for StartError {
    fn from(error: crate::completion::CompletionError) -> Self {
        Self::Control(ControlError::Completion(error))
    }
}
impl From<RetentionError> for StartError {
    fn from(error: RetentionError) -> Self {
        match error {
            RetentionError::Storage(StorageError::Budget {
                required,
                available,
            }) => Self::Budget {
                resource: Resource::Output,
                required,
                available,
            },
            other => Self::Storage(other),
        }
    }
}

/// Channel or writer lookup failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum LookupError {
    /// No such topic or writer name.
    Unknown,
    /// The writer was already taken.
    AlreadyTaken,
    /// The topic was registered with another record type.
    SchemaMismatch,
}
impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "logger lookup failed: {self:?}")
    }
}
impl std::error::Error for LookupError {}

/// Why [`Logger::set_channel`] could not confirm a change (API §22.2).
/// Fixed codes, no dynamic diagnostics. Busy, Invalid and Closing do not post
/// this request; Failed can leave an unconfirmed posted revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ConfigError {
    /// The previous change has not settled within the bounded wait
    /// (`Budget::drop_deadline`): a writer taken with
    /// [`Logger::take_writer`] has neither logged nor called
    /// [`Writer::refresh`] since that change, or records admitted before it
    /// are still being written. Also returned if another local request already
    /// occupies the host's single waiting slot. Retry after the writer refreshes
    /// or the waiting call finishes.
    Busy,
    /// `sample_every` is 0, or the channel was issued by another logger.
    Invalid,
    /// Admission is closed (shutdown started, or a worker failed).
    Closing,
    /// The default worker stopped or did not answer in time, or the core
    /// refused the change for an internal reason (exhausted revisions,
    /// unavailable management state). After a missing answer the change may
    /// still have been posted.
    Failed,
}
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "channel change failed: {self:?}")
    }
}
impl std::error::Error for ConfigError {}

/// Shutdown could not report a result.
#[derive(Debug)]
#[non_exhaustive]
pub enum ShutdownError {
    /// The default worker stopped (panic or fatal error) before closing.
    WorkerFailed,
    /// No progress arrived well after the deadline; the worker keeps cleaning up.
    Unresponsive(PendingShutdown),
}
impl fmt::Display for ShutdownError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkerFailed => f.write_str("logger worker failed before closing"),
            Self::Unresponsive(_) => f.write_str("logger worker did not report in time"),
        }
    }
}
impl std::error::Error for ShutdownError {}

/// Shutdown result. Inspect `is_success()`: Closed alone does not mean every
/// record was synchronized.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct FacadeReport {
    /// Core drain/sync/cleanup report.
    pub core: ShutdownReport,
    /// Writers not yet dropped. Their memory stays with the worker until they are.
    pub writers_outstanding: usize,
    /// The default worker panicked or stopped on an internal error.
    pub worker_failed: bool,
    /// A file write, sync or final publication failed.
    pub io_failed: bool,
    /// Producer ranges frozen at close whose synchronization was not confirmed.
    /// Every accepted record when they were synchronized but their last file
    /// could not be published. Empty on success.
    pub unconfirmed: Vec<ProducerRange>,
    /// When the last file segment was published: the latest IO thread's
    /// time right after its last `finish`. `None` until every IO thread
    /// published, after a publication failure, and without a file output.
    pub files_closed_at: Option<Instant>,
    /// Whether that publication came after the shutdown deadline:
    /// `Some(false)`/`Some(true)` once every IO thread published, `None`
    /// while one has not (or one failed — then `io_failed` is set).
    /// `Some(false)` without a file output (nothing to publish).
    pub files_late: Option<bool>,
    /// The network output's final accounting; `None` without
    /// `LoggerBuilder::network_output` (including `remote()` alone).
    #[cfg(feature = "remote")]
    pub network: Option<NetworkReport>,
    /// What the legacy `remote()` tap lost: copies dropped because a
    /// subscription window was full, never sent at shutdown, or sent without
    /// an acknowledgement, summed over every subscription. `None` without a
    /// `remote()` tap (also with a network output, which has
    /// [`network`](Self::network)). Not part of
    /// [`is_success`](Self::is_success) or [`is_lossless`](Self::is_lossless):
    /// the tap is a best-effort copy of what the files hold.
    #[cfg(feature = "remote")]
    pub tap: Option<TapReport>,
    /// Every IO thread's publication result is known (internal, for
    /// [`files_settled`](Self::files_settled)).
    files_published: bool,
}

impl FacadeReport {
    pub(crate) fn new(
        core: ShutdownReport,
        writers_outstanding: usize,
        worker_failed: bool,
        io_failed: bool,
        files_closed_at: Option<Instant>,
        files_late: Option<bool>,
        files_published: bool,
    ) -> Self {
        Self {
            core,
            writers_outstanding,
            worker_failed,
            io_failed,
            unconfirmed: Vec::new(),
            files_closed_at,
            files_late,
            #[cfg(feature = "remote")]
            network: None,
            #[cfg(feature = "remote")]
            tap: None,
            files_published,
        }
    }

    /// On-time closure with every required record written and synchronized
    /// and every file segment published by the deadline: the core succeeded,
    /// every IO thread published, and none late (`files_late ==
    /// Some(false)`). Without a file output: the core succeeded. The network
    /// output is judged by [`is_lossless`](Self::is_lossless) (MS-013 H1).
    pub fn files_complete(&self) -> bool {
        self.core.is_success()
            && !self.worker_failed
            && !self.io_failed
            && self.files_published
            && self.files_late == Some(false)
    }

    /// The file verdict can no longer change: the core failed, a file failed,
    /// or every IO thread's result is known. Once true,
    /// [`files_complete`](Self::files_complete) stays as it is in every later
    /// report. A `Closed` report is always settled.
    pub fn files_settled(&self) -> bool {
        !self.core.is_success() || self.io_failed || self.files_published
    }

    /// Same as [`files_complete`](Self::files_complete): the file side of
    /// the shutdown succeeded.
    pub fn is_success(&self) -> bool {
        self.files_complete()
    }

    /// Accidental network losses: L1 `ring_full + copy_budget_dropped +
    /// output_failed`, L2 `no_subscriber + abandoned`, L3 `gap + too_large +
    /// adapter_failed + not_offered + cut` and `unacked`. Policy omissions
    /// (`switched_off`, `filtered`) are not losses. L1 and L2 count
    /// originals and L3 subscription copies, so the sum counts loss events,
    /// not distinct records. `None` without a network output.
    #[cfg(feature = "remote")]
    pub fn network_loss(&self) -> Option<crate::routing::Volume> {
        let n = &self.network.as_ref()?.counts;
        let (l1, l2, l3) = (&n.observed, &n.ring, &n.subscriptions);
        let parts = [
            l1.ring_full,
            l1.copy_budget_dropped,
            l1.output_failed,
            l2.no_subscriber,
            l2.abandoned,
            l3.gap,
            l3.too_large,
            l3.adapter_failed,
            l3.not_offered,
            l3.cut,
            l3.unacked,
        ];
        Some(crate::routing::Volume {
            records: parts.iter().map(|v| v.records).fold(0, u64::saturating_add),
            bytes: parts.iter().map(|v| v.bytes).fold(0, u64::saturating_add),
        })
    }

    /// Every configured output lost nothing: [`files_complete`] and, with a
    /// network output, its accounting is final and
    /// `network_loss()` is zero. A network-only logger
    /// can be lossless.
    ///
    /// [`files_complete`]: Self::files_complete
    pub fn is_lossless(&self) -> bool {
        #[cfg(feature = "remote")]
        if let Some(network) = &self.network {
            let lost = self.network_loss().is_some_and(|v| v.records > 0);
            return self.files_complete() && network.finalized && !lost;
        }
        self.files_complete()
    }
}

#[cfg(feature = "remote")]
impl NetworkReport {
    pub(crate) fn new(counts: NetworkHealth, finalized: bool, reclaimed: bool) -> Self {
        Self {
            counts,
            finalized,
            reclaimed,
        }
    }
}

/// The network output at shutdown, in [`FacadeReport::network`].
#[cfg(feature = "remote")]
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct NetworkReport {
    /// Its accounting, read by the worker itself. `stale` is false once
    /// [`finalized`](Self::finalized); a report at the deadline can be stale.
    pub counts: NetworkHealth,
    /// The counts are final: copying stopped and the network thread either
    /// finished its streams or was settled by the worker (§5.4). Only then
    /// do the identities hold with every current value at zero.
    pub finalized: bool,
    /// The network thread ended and was joined (its memory is released).
    pub reclaimed: bool,
}

/// What the legacy `LoggerBuilder::remote` tap did with the copies it offered
/// to its subscriptions, in [`FacadeReport::tap`] (final) and
/// [`Health::tap`] (running).
///
/// A *copy* is one written record offered to one subscription; with two
/// subscribers a record is two copies. A record written while no subscription
/// is active is not offered and is not counted. Every offered copy ends in
/// exactly one of `acked`, `gap`, `cut` and `unacked`, so once `finalized`
/// `offered == acked + gap + cut + unacked` (records and bytes). While the
/// logger runs the difference is the copies still queued or awaiting their
/// acknowledgement.
///
/// The tap never waits for a subscriber: shutdown does not drain it, so a
/// subscriber that is behind at shutdown shows up here, not as a delay.
/// Bytes are payload bytes.
#[cfg(feature = "remote")]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct TapReport {
    /// Copies offered to a subscription.
    pub offered: crate::routing::Volume,
    /// Acknowledged by the subscriber's receiver.
    pub acked: crate::routing::Volume,
    /// Dropped: the subscription window (records or bytes) was full. The
    /// subscriber sees each run as a gap; this counts them on the logger side.
    pub gap: crate::routing::Volume,
    /// Never sent: still queued or partly sent when its subscription ended,
    /// whatever the reason (shutdown, the subscriber's `Disconnect` overflow
    /// or its connection dropping, a lapsed lease, a discarded generation),
    /// or offered after shutdown closed the tap. A plain subscription is told
    /// nothing: its stream just ends. A stream that had already ended on its
    /// own refuses later copies without counting them.
    pub cut: crate::routing::Volume,
    /// Sent, but the subscription ended before the acknowledgement arrived.
    /// The subscriber may or may not have received them.
    pub unacked: crate::routing::Volume,
    /// The counts are final: every subscription ended and every IO thread
    /// published, so no later copy can change them. Always `false` in
    /// [`Health::tap`] and in a report taken at the shutdown deadline before
    /// the files closed.
    pub finalized: bool,
}

/// Result of [`Logger::shutdown`].
#[derive(Debug)]
pub enum Shutdown {
    /// Cleanup finished: the core closed, every IO thread published its
    /// segments and was joined, every deleted file is closed, and the network
    /// output's counts are final and its thread joined.
    Closed(FacadeReport),
    /// The deadline passed first: the core, a file IO thread, the deletion of
    /// a file, the network output or the legacy listener had not finished. The worker keeps
    /// draining without releasing memory or IO in use; `pending` waits for
    /// the final report. `report.files_settled()` tells whether the file
    /// verdict is already final.
    Incomplete {
        /// State at the deadline.
        report: FacadeReport,
        /// Wait for the final result; dropping it detaches. A detached
        /// network output keeps its memory until its thread ends, so a new
        /// logger in the same process may briefly add to it.
        pending: PendingShutdown,
    },
}

impl Shutdown {
    /// Closed and [`FacadeReport::is_success`]: every required record was
    /// written and synchronized on time. `Incomplete` is never success
    /// (dropping it detaches the pending wait, as below).
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Closed(report) if report.is_success())
    }
}

/// Remaining shutdown after a deadline. Dropping it detaches: the worker
/// finishes and frees everything on its own management thread.
#[derive(Debug)]
pub struct PendingShutdown {
    progress: ProgressReceiver,
}

/// The report channel. Test builds put `ObservedReceiver` here, so the one
/// receive call in [`PendingShutdown::wait`] is the same code in both builds
/// (REV-094 RV-374).
#[cfg(not(test))]
type ProgressReceiver = Receiver<ShutdownProgress>;
#[cfg(test)]
type ProgressReceiver = ObservedReceiver;

/// Test-only: what the report receive was bounded by, and whether to time it
/// out at once instead of receiving.
#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct ReceiveProbe {
    pub(crate) bound: Mutex<Option<Duration>>,
    pub(crate) time_out: std::sync::atomic::AtomicBool,
}

/// Test-only: the report channel behind a [`ReceiveProbe`].
#[cfg(test)]
#[derive(Debug)]
struct ObservedReceiver {
    channel: Receiver<ShutdownProgress>,
    probe: Arc<ReceiveProbe>,
}

#[cfg(test)]
impl ObservedReceiver {
    fn recv_timeout(&self, timeout: Duration) -> Result<ShutdownProgress, RecvTimeoutError> {
        if let Ok(mut bound) = self.probe.bound.lock() {
            *bound = Some(timeout);
        }
        if self.probe.time_out.load(Ordering::Acquire) {
            return Err(RecvTimeoutError::Timeout);
        }
        self.channel.recv_timeout(timeout)
    }
}

impl fmt::Debug for ShutdownProgress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ShutdownProgress")
    }
}

impl PendingShutdown {
    /// Wait up to `timeout` for the next report.
    ///
    /// The worker reports `Incomplete` at most once, when the shutdown
    /// deadline passes; every later report is the final `Closed`.
    ///
    /// # Errors
    ///
    /// [`ShutdownError::Unresponsive`] (returning this handle to wait again)
    /// when no report arrives within `timeout` — after an `Incomplete` this
    /// means the worker has not closed yet, not a second `Incomplete`.
    /// [`ShutdownError::WorkerFailed`] when the worker ended without closing.
    pub fn wait(self, timeout: Duration) -> Result<Shutdown, ShutdownError> {
        match self.progress.recv_timeout(timeout) {
            Ok(ShutdownProgress::Closed(report)) => Ok(Shutdown::Closed(report)),
            Ok(ShutdownProgress::Incomplete(report)) => Ok(Shutdown::Incomplete {
                report,
                pending: self,
            }),
            Err(RecvTimeoutError::Timeout) => Err(ShutdownError::Unresponsive(self)),
            Err(RecvTimeoutError::Disconnected) => Err(ShutdownError::WorkerFailed),
        }
    }
}

/// Grace beyond a shutdown deadline for the worker to report Incomplete.
const REPORT_GRACE: Duration = Duration::from_secs(5);

#[derive(Clone)]
struct ChannelSpec {
    topic: String,
    schema: Schema,
    /// Selected file output indices.
    outputs: Option<Vec<usize>>,
    /// Selected output names (any kind). With neither selection the channel
    /// follows the default path (H5).
    names: Option<Vec<String>>,
    /// Lowest level classified Important; `None` keeps every level Normal.
    important_from: Option<Level>,
    /// Lowest admitted level; `None` admits every level (Trace).
    minimum: Option<Level>,
}

impl ChannelSpec {
    /// Core importance mapping of this channel (API §22.4).
    fn importance(&self) -> ImportanceMapping {
        match self.important_from {
            None => ImportanceMapping::Default(Importance::Normal),
            Some(from) => {
                let mut by_level = [Importance::Normal; 6];
                // `ByLevel` has one entry per `Level` in declaration order.
                for slot in &mut by_level[from as usize..] {
                    *slot = Importance::Important;
                }
                ImportanceMapping::ByLevel(by_level)
            }
        }
    }
}

/// Registration options of one channel (API §18.2).
///
/// `ChannelOptions::new()` keeps the defaults of
/// [`LoggerBuilder::channel`]: every file output, every level Normal.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChannelOptions {
    outputs: Option<Vec<usize>>,
    names: Option<Vec<String>>,
    important_from: Option<Level>,
    minimum: Option<Level>,
}

impl ChannelOptions {
    /// Defaults: routed to every file output (to every output when no file
    /// output is declared), every level Normal, every level admitted.
    pub fn new() -> Self {
        Self::default()
    }
    /// Classify records sent at `level` or more severe as Important and the
    /// rest as Normal. A record marked with
    /// [`Channel::important`] stays Important at any level, and an explicit
    /// importance in advanced-path metadata always wins over this mapping.
    ///
    /// Important records only gain protection from a writer reserve
    /// ([`WriterQuota::important`]); when every writer's reserve is 0,
    /// [`plan`](LoggerBuilder::plan) reports
    /// [`PlanWarning::NoImportantReserve`].
    pub fn important_from(mut self, level: Level) -> Self {
        self.important_from = Some(level);
        self
    }
    /// Admit only records sent at `level` or more severe (API §22.2). Lower
    /// records return [`Logged::Skipped`] on
    /// the RT path without waiting, are not stored and are not counted as
    /// accidental losses (they remain intentional Policy omissions in loss
    /// reports). Change the policy while running with [`Logger::set_channel`].
    /// Default: every level (Trace).
    pub fn minimum(mut self, level: Level) -> Self {
        self.minimum = Some(level);
        self
    }
    /// Route only to these file outputs, by file output declaration order
    /// (`file_output` and `file_output_named` alike) starting at 0. Indices
    /// never select the network output; use
    /// [`outputs_named`](Self::outputs_named). An empty, repeated or undeclared index rejects
    /// `start()` and `plan()` with [`StartError::InvalidOutputs`].
    pub fn outputs(mut self, outputs: &[usize]) -> Self {
        self.outputs = Some(outputs.to_vec());
        self
    }
    /// Route only to these outputs, by the name given to
    /// [`file_output_named`](LoggerBuilder::file_output_named) or
    /// `network_output`. Use it to send a channel to the network output when
    /// file outputs exist: without a selection a channel goes to every file
    /// output only. An empty, repeated or undeclared name, or a channel that
    /// also uses [`outputs`](Self::outputs), rejects `start()` and `plan()`
    /// with [`StartError::InvalidOutputs`].
    pub fn outputs_named(mut self, names: &[&str]) -> Self {
        self.names = Some(names.iter().map(|n| (*n).to_owned()).collect());
        self
    }
}

/// Registrations with their assigned policies and quotas (API §25.3).
struct Merged {
    channels: Vec<ChannelSpec>,
    writers: Vec<(String, Option<WriterQuota>)>,
    routes: Vec<output::Selection>,
    /// Per channel: sources of the selection, `minimum`, `important_from`.
    channel_sources: Vec<[Option<ValueSource>; 3]>,
    /// Per writer: source of its quota (`None`: the budget default).
    writer_sources: Vec<Option<ValueSource>>,
    #[cfg(feature = "tracing-adapter")]
    tracing: Option<::tracing::Level>,
}

/// What `resolve` decided before any allocation or IO.
struct Resolved {
    sources: PlanSources,
    channels: Vec<ChannelSpec>,
    writers: Vec<String>,
    storage: Vec<StorageChannel>,
    derived: budget::Derived,
    plan: ValidatedConfig,
    filled: Vec<Missing>,
    default_quota: Option<WriterQuota>,
    warnings: Vec<PlanWarning>,
    #[cfg(feature = "tracing-adapter")]
    tracing: Option<::tracing::Level>,
    #[cfg(feature = "remote")]
    remote: Option<(crate::adapters::remote::RemoteLimits, usize)>,
}

/// Budget a builder resolves to, from [`LoggerBuilder::plan`].
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Plan {
    /// Exact memory partitions `start()` reserves (total includes any margin).
    pub memory: MemoryBudget,
    /// Memory the core needs for this plan, before the preset's 10 % margin.
    pub required_bytes: usize,
    /// Ordinary sync period; `Duration::ZERO` without a file output (no
    /// periodic sync).
    pub sync_every: Duration,
    /// Bounded shutdown on `Logger` drop.
    pub drop_deadline: Duration,
    /// Quota of writers declared without their own.
    pub writer_quota: Option<WriterQuota>,
    /// Loss values the budget left unset and the preset filled, in order.
    pub preset_filled: Vec<Missing>,
    /// IO batch actually used: the budget's batch size capped at half of a
    /// target's record budget.
    pub batch_records: usize,
    /// What a calibration profile on the preset flags, and an Important
    /// classification without reserve; never blocks start.
    pub warnings: Vec<PlanWarning>,
    /// How records get from the writers to the files.
    pub write_path: WritePath,
}

/// Something about a plan to look at: it exceeds what a calibration profile
/// observed (API §19.8), or classifies records Important without reserving room
/// for them (API §22.4), or as each variant says. These are warnings, not start
/// errors: the profile is a snapshot, and a reserve of 0 is the default (D3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PlanWarning {
    /// The memory budget is larger than the memory available when measured.
    Memory {
        /// Total memory budget of the plan.
        budget_bytes: usize,
        /// Available memory in the profile (cgroup headroom when lower).
        available_bytes: u64,
    },
    /// The declared load of writers using the preset exceeds 0.6 × the
    /// profile's sustained write estimate.
    Load {
        /// Declared bytes per second of those writers, metadata included.
        offered_bytes_per_second: u64,
        /// 0.6 × the sustained estimate.
        limit_bytes_per_second: u64,
    },
    /// A channel uses [`ChannelOptions::important_from`] but every writer's
    /// [`WriterQuota::important`] reserve is 0, so its Important records get
    /// no protection when the slots are full (API §22.4, D3). Records marked
    /// with [`Channel::important`] are invisible to the plan and never raise
    /// this warning.
    NoImportantReserve,
    /// A value nothing in this configuration uses was given. In 0.2 only
    /// `Unused(Missing::SyncEvery)`: `Budget::sync_every` without a file
    /// output (a network-only logger has no periodic sync; its
    /// [`Plan::sync_every`] is `Duration::ZERO`).
    Unused(Missing),
    /// [`WritePath::Direct`] needs more memory here than
    /// [`WritePath::Dispatched`] would. It counts records per writer, channel
    /// and file, which outweighs what it saves when there are thousands of
    /// channels, or hundreds and several files, and few slots. The path is taken all the same: raise a memory
    /// budget that `start()` refuses for it.
    DirectMemory {
        /// What the plan needs, [`Plan::required_bytes`].
        required_bytes: usize,
        /// What the other path would need.
        dispatched_bytes: usize,
    },
    /// [`Budget::sync_ahead`] was asked for, but this logger has no file output
    /// or this system does not support it: nothing is synchronized ahead.
    NoSyncAhead,
}

/// Collects declarations; allocates nothing until [`start`](Self::start).
#[derive(Default)]
pub struct LoggerBuilder {
    budget: Option<Budget>,
    /// Who last gave each budget field, in `budget::FIELDS` order.
    budget_sources: [Option<ValueSource>; budget::FIELDS.len()],
    outputs: output::Outputs,
    /// A `config()` replaced the outputs (H7): final selections by index
    /// are refused from then on, even after an output-less `config()`.
    replaced: bool,
    /// `config()` calls so far.
    config_calls: usize,
    /// Registered channels (topic and type); policies come from `policies`.
    channels: Vec<ChannelSpec>,
    /// Channel policy assignments in call order (API §25.3).
    policies: Vec<(String, ChannelOptions, ValueSource)>,
    /// Registered writers; quotas come from `quotas`.
    writers: Vec<(String, Option<WriterQuota>)>,
    /// Writer quota assignments in call order.
    quotas: Vec<(String, WriterQuota, ValueSource)>,
    telemetry: bool,
    /// Test-only: which write path to take where both can.
    #[cfg(test)]
    direct: Option<bool>,
    preset: Option<Sizing>,
    #[cfg(feature = "tracing-adapter")]
    tracing: Option<(String, ::tracing::Level, WriterQuota)>,
    #[cfg(feature = "remote")]
    remote: Option<(
        crate::adapters::remote::ServerConfig,
        Option<crate::adapters::remote::RemoteLimits>,
    )>,
}

/// Internal writer of the tracing connection; never returned by `take_writer`.
#[cfg(feature = "tracing-adapter")]
const TRACING_WRITER: &str = "dot-logger/tracing";

impl LoggerBuilder {
    /// Write the files straight from the rings where that is possible.
    fn direct(&self) -> bool {
        #[cfg(test)]
        if let Some(direct) = self.direct {
            return direct;
        }
        true
    }
    #[cfg(test)]
    pub(crate) fn write_directly(mut self, direct: bool) -> Self {
        self.direct = Some(direct);
        self
    }
    /// Explicit budget; required (here, in a [`LoggerConfig`] or through a
    /// preset). A later call overrides only the fields its budget sets
    /// (API §25.3): `budget(b1).budget(b2)` keeps what `b2` leaves unset.
    pub fn budget(mut self, budget: Budget) -> Self {
        self.merge_budget(&budget, ValueSource::Code);
        self
    }
    /// Merge a [`LoggerConfig`] in call order with the code declarations
    /// (API §25.3): outputs replaced as a whole when it has any, channel
    /// policies and writer quotas assigned, budget fields merged. See
    /// [`LoggerConfig`] for the rules and [`explain`](Self::explain) for the
    /// result.
    pub fn config(mut self, config: LoggerConfig) -> Self {
        let source = ValueSource::Config {
            call: self.config_calls,
        };
        self.config_calls += 1;
        if let Some(budget) = &config.budget {
            self.merge_budget(budget, source);
        }
        if !config.outputs.is_empty() {
            self.replaced = true;
            self.outputs.replace(
                config
                    .outputs
                    .into_iter()
                    .map(|mut output| {
                        output.source = source;
                        output
                    })
                    .collect(),
            );
        }
        for (topic, options) in config.channels {
            self.policies.push((topic, options, source));
        }
        for (name, quota) in config.writer_quotas {
            self.quotas.push((name, quota, source));
        }
        self
    }
    fn merge_budget(&mut self, budget: &Budget, source: ValueSource) {
        for (field, slot) in self.budget_sources.iter_mut().enumerate() {
            if budget.gave(field) {
                *slot = Some(source);
            }
        }
        // The first budget is kept as given (`Budget::default()` keeps its
        // zero performance values, as before); later ones merge (REV-088
        // RV-321).
        match &mut self.budget {
            Some(earlier) => earlier.merge(budget),
            None => self.budget = Some(budget.clone()),
        }
    }
    /// Compute the loss values the budget leaves unset (or the whole budget,
    /// without `budget`) from a [`Preset`] or custom [`Sizing`] at start, for
    /// the declared writers, outputs and channels. Values set on the budget
    /// are never overridden; [`plan`](Self::plan) shows the result.
    pub fn preset(mut self, sizing: Sizing) -> Self {
        self.preset = Some(sizing);
        self
    }
    /// Add a file output below an existing directory. A fresh session/target
    /// namespace is created inside it. May be called more than once.
    pub fn file_output(mut self, directory: impl AsRef<Path>, retention: Retention) -> Self {
        self.outputs.push(output::OutputSpec::file(
            None,
            directory.as_ref().to_path_buf(),
            retention,
        ));
        self
    }
    /// Like [`file_output`](Self::file_output), with a name that
    /// [`ChannelOptions::outputs_named`] can select. It is still a file
    /// output for [`ChannelOptions::outputs`] indices. Names are non-empty and
    /// unique among outputs ([`StartError::Duplicate`]).
    pub fn file_output_named(
        mut self,
        name: &str,
        directory: impl AsRef<Path>,
        retention: Retention,
    ) -> Self {
        self.outputs.push(output::OutputSpec::file(
            Some(name.to_owned()),
            directory.as_ref().to_path_buf(),
            retention,
        ));
        self
    }
    /// Add the network output `name` (API §25.2): subscribers receive copies
    /// of the records routed to it, counted by the logger. It is not a
    /// completion target, so file recording never waits for or fails on the
    /// network. At most one, and not together with [`remote`](Self::remote)
    /// ([`StartError::Conflict`]). Channels without a selection still go to
    /// the file outputs only; select it with
    /// [`ChannelOptions::outputs_named`]. Without file outputs every channel
    /// goes to it.
    #[cfg(feature = "remote")]
    pub fn network_output(mut self, name: &str, output: NetworkOutput) -> Self {
        self.outputs
            .push(output::OutputSpec::network(name.to_owned(), output));
        self
    }
    /// Register a channel for records of type `T`, routed to every file output.
    ///
    /// Records are sent at `Info` unless [`Channel::at`] picks another level;
    /// the channel itself admits every level (its minimum is `Trace`), so a
    /// lower sending level is never filtered out by the registration. Use
    /// [`ChannelOptions::minimum`] or [`Logger::set_channel`] to filter.
    pub fn channel<T: Record + ?Sized>(self, topic: &str) -> Self {
        self.channel_with::<T>(topic, ChannelOptions::new())
    }
    /// Register a channel for records of type `T` with explicit options, for
    /// example routed to a subset of the file outputs.
    pub fn channel_with<T: Record + ?Sized>(
        mut self,
        topic: &str,
        options: ChannelOptions,
    ) -> Self {
        self.channels.push(ChannelSpec {
            topic: topic.into(),
            schema: T::SCHEMA,
            outputs: None,
            names: None,
            important_from: None,
            minimum: None,
        });
        self.policies
            .push((topic.into(), options, ValueSource::Code));
        self
    }
    /// Register a writer. Its quota is the last one assigned to it
    /// ([`writer_with`](Self::writer_with) or a [`LoggerConfig`]), else the
    /// budget's default quota; registering assigns nothing (API §25.3).
    pub fn writer(mut self, name: &str) -> Self {
        self.writers.push((name.into(), None));
        self
    }
    /// Register a writer and assign it its own quota. A later assignment
    /// (another `config()`) replaces the quota.
    pub fn writer_with(mut self, name: &str, quota: WriterQuota) -> Self {
        self.writers.push((name.into(), None));
        self.quotas.push((name.into(), quota, ValueSource::Code));
        self
    }
    /// Enable fixed producer counters, sampled once per second into
    /// [`Health::telemetry`]. Counters are reserved in the control partition;
    /// each RT record then also updates producer-local atomics.
    pub fn telemetry(mut self) -> Self {
        self.telemetry = true;
        self
    }
    /// Connect `tracing` and `log` events at `min` level or more severe to a
    /// JSON text channel `topic` (schema 99/v1 `"json"`), served by an
    /// internal writer with `quota`. The quota is a loss value: events that
    /// do not fit are dropped and counted. Get the sink from
    /// [`Logger::tracing`]. Ordinary threads only.
    #[cfg(feature = "tracing-adapter")]
    pub fn tracing(mut self, topic: &str, min: ::tracing::Level, quota: WriterQuota) -> Self {
        self.tracing = Some((topic.into(), min, quota));
        self
    }
    /// Serve a gRPC listener (`server.enabled` must be true; loopback-only
    /// unless TLS and tokens are set, as `ServerConfig::validate` requires).
    /// Subscribers receive best-effort copies of records the first file output
    /// wrote, so a channel routed away from output 0 with
    /// [`ChannelOptions::outputs`] is not observed; copies are not completion
    /// targets, and their overflow is their own
    /// Gap/Disconnect. GetStatus and channel level/sampling ApplyConfig are
    /// served by the default worker. Route patches are InvalidInput and memory
    /// changes RestartRequired; other data requests are Unsupported. Compare
    /// has no registered snapshots and cannot produce a comparison.
    /// Limits are derived from the writer quotas (see API §18.11) and their
    /// buffers are charged to `Budget::memory_bytes`. Not together with
    /// [`network_output`](Self::network_output) ([`StartError::Conflict`]).
    #[cfg(feature = "remote")]
    pub fn remote(mut self, server: crate::adapters::remote::ServerConfig) -> Self {
        self.remote = Some((server, None));
        self
    }
    /// Like [`remote`](Self::remote) with explicit limits.
    #[cfg(feature = "remote")]
    pub fn remote_with(
        mut self,
        server: crate::adapters::remote::ServerConfig,
        limits: crate::adapters::remote::RemoteLimits,
    ) -> Self {
        self.remote = Some((server, Some(limits)));
        self
    }

    /// Everything `start()` decides before any allocation or IO; shared with
    /// [`plan`](Self::plan) so both report the same budget.
    /// Apply the policy and quota assignments to the registrations and
    /// check the merge (API §25.3): names (`Duplicate`), registrations
    /// (`Undeclared`), then selections (`InvalidOutputs`). These come before
    /// the start validation in `resolve` (RV-318).
    fn merge(&self) -> Result<Merged, StartError> {
        #[cfg_attr(not(feature = "tracing-adapter"), allow(unused_mut))]
        let mut channels = self.channels.clone();
        #[cfg_attr(not(feature = "tracing-adapter"), allow(unused_mut))]
        let mut writers = self.writers.clone();
        // The tracing connection is one more channel and writer, declared last.
        #[cfg(feature = "tracing-adapter")]
        let tracing = self.tracing.as_ref().map(|(topic, min, quota)| {
            channels.push(ChannelSpec {
                topic: topic.clone(),
                schema: sink::SCHEMA,
                outputs: None,
                names: None,
                important_from: None,
                minimum: None,
            });
            writers.push((TRACING_WRITER.into(), Some(*quota)));
            *min
        });
        let duplicate = |names: Vec<&str>| {
            names
                .iter()
                .enumerate()
                .any(|(i, name)| name.is_empty() || names[..i].contains(name))
        };
        if duplicate(channels.iter().map(|c| c.topic.as_str()).collect())
            || duplicate(writers.iter().map(|(n, _)| n.as_str()).collect())
            || !self.outputs.names_valid()
        {
            return Err(StartError::Duplicate);
        }
        // Policies and quotas reach user registrations only: the tracing
        // channel and its internal writer are code-only (REV-088 RV-322).
        let (user_channels, user_writers) = (self.channels.len(), self.writers.len());
        if self
            .policies
            .iter()
            .any(|(topic, ..)| !channels[..user_channels].iter().any(|c| &c.topic == topic))
            || self
                .quotas
                .iter()
                .any(|(name, ..)| !writers[..user_writers].iter().any(|(n, _)| n == name))
        {
            return Err(StartError::Undeclared);
        }
        // Per channel: who last set the selection, minimum, important_from.
        let mut channel_sources = vec![[None; 3]; channels.len()];
        for (topic, options, source) in &self.policies {
            let index = channels[..user_channels]
                .iter()
                .position(|c| &c.topic == topic)
                .ok_or(StartError::Undeclared)?;
            let (spec, sources) = (&mut channels[index], &mut channel_sources[index]);
            let by_index = options.outputs.is_some();
            // Both kinds in one options, or an index inside a configuration.
            if by_index && (options.names.is_some() || matches!(source, ValueSource::Config { .. }))
            {
                return Err(StartError::InvalidOutputs);
            }
            if by_index || options.names.is_some() {
                spec.outputs.clone_from(&options.outputs);
                spec.names.clone_from(&options.names);
                sources[0] = Some(*source);
            }
            if let Some(level) = options.minimum {
                spec.minimum = Some(level);
                sources[1] = Some(*source);
            }
            if let Some(level) = options.important_from {
                spec.important_from = Some(level);
                sources[2] = Some(*source);
            }
        }
        if self.replaced && channels.iter().any(|c| c.outputs.is_some()) {
            return Err(StartError::InvalidOutputs);
        }
        let mut writer_sources = vec![None; writers.len()];
        for (name, quota, source) in &self.quotas {
            if let Some(index) = writers[..user_writers].iter().position(|(n, _)| n == name) {
                writers[index].1 = Some(*quota);
                writer_sources[index] = Some(*source);
            }
        }
        // Output targets per channel, 1-based like the core target IDs, and
        // whether the network output observes the channel.
        let routes = channels
            .iter()
            .map(|spec| {
                self.outputs
                    .select(spec.outputs.as_deref(), spec.names.as_deref())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Merged {
            channels,
            writers,
            routes,
            channel_sources,
            writer_sources,
            #[cfg(feature = "tracing-adapter")]
            tracing,
        })
    }

    /// Everything `start()` decides before any allocation or IO; shared with
    /// [`plan`](Self::plan) and [`explain`](Self::explain) so all report the
    /// same budget and the same first error.
    fn resolve(&self) -> Result<Resolved, StartError> {
        let Merged {
            channels,
            writers,
            routes,
            channel_sources,
            writer_sources,
            #[cfg(feature = "tracing-adapter")]
            tracing,
        } = self.merge()?;
        let mut budget = self.budget.clone();
        // `sync_every` only applies to file outputs (MS-013 §5.8). With no
        // output at all the usual list is reported, `Missing::Output` included.
        let files = self.outputs.file_count() > 0 || self.outputs.is_empty();
        let sync_given = budget.as_ref().is_some_and(Budget::has_sync_every);
        let mut filled = Vec::new();
        if let Some(sizing) = &self.preset {
            filled = budget.get_or_insert_with(Budget::new).apply(sizing);
            if !files {
                // Nothing would use it: not reported as filled.
                filled.retain(|m| *m != Missing::SyncEvery);
            }
        }
        let quotas: Vec<_> = writers.iter().map(|(_, q)| *q).collect();
        let mut missing = match &budget {
            None => vec![Missing::Budget],
            Some(budget) => budget::missing(budget, &quotas, files),
        };
        for item in self.outputs.files().flat_map(|(_, r)| r.missing()) {
            if !missing.contains(&item) {
                missing.push(item);
            }
        }
        for (absent, item) in [
            (self.outputs.is_empty(), Missing::Output),
            (channels.is_empty(), Missing::Channel),
            (writers.is_empty(), Missing::Writer),
        ] {
            if absent {
                missing.push(item);
            }
        }
        if !missing.is_empty() {
            return Err(StartError::Missing(missing));
        }
        #[cfg(feature = "remote")]
        if self.outputs.networks().count() > 1
            || (self.outputs.has_network() && self.remote.is_some())
        {
            return Err(StartError::Conflict);
        }
        let budget = budget.ok_or(StartError::InvalidBudget)?;
        let sources = self.sources(&filled, &channels, &channel_sources, &writer_sources);
        let storage: Vec<StorageChannel> = channels
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                Ok(StorageChannel {
                    channel: ChannelConfig {
                        importance: spec.importance(),
                        minimum_level: spec.minimum.unwrap_or(Level::Trace),
                        ..ChannelConfig::new(
                            u32::try_from(index + 1).map_err(|_| StartError::InvalidBudget)?,
                            spec.schema.id(),
                            spec.schema.version(),
                        )
                    },
                    topic: spec.topic.clone(),
                    payload_encoding: spec.schema.encoding().into(),
                    schema: spec.schema.payload_schema(),
                })
            })
            .collect::<Result<_, StartError>>()?;
        let retention: Vec<Retention> = self.outputs.files().map(|(_, r)| r).collect();
        // One listener: the legacy tap's or the network output's.
        #[cfg(feature = "remote")]
        let network = self.outputs.networks().next();
        #[cfg(feature = "remote")]
        let listener = match (&self.remote, network) {
            (Some((_, limits)), _) => Some(limits.as_ref()),
            (None, Some(network)) => Some(network.limits.as_ref()),
            (None, None) => None,
        };
        #[cfg(feature = "remote")]
        let remote = match listener {
            None => None,
            Some(limits) => {
                let mut limits = match limits {
                    Some(limits) => (*limits).clone(),
                    None => remote::default_limits(
                        &budget::resolve(&budget, &quotas).ok_or(StartError::InvalidBudget)?,
                    ),
                };
                // `NetworkOutput::window` replaces only the subscription
                // window; the ring default below follows it (TASK-058 S1b).
                if let Some((records, bytes)) = network.and_then(|n| n.window) {
                    if records == 0 || bytes < limits.record_bytes {
                        return Err(StartError::InvalidBudget);
                    }
                    limits.subscription_records = records;
                    limits.subscription_bytes = bytes;
                }
                let mut reserve = limits.reservation().map_err(StartError::Remote)?;
                // The network output's hub also keeps the accounting ledger
                // and the switch markers' places (MS-013 §5.10).
                if network.is_some() {
                    // Every marker-stream control frame, at its worst values,
                    // fits one message (MS-013 §5.6 인코딩 상한).
                    if !crate::adapters::remote::marker_frames_fit(&limits, quotas.len()) {
                        return Err(StartError::InvalidBudget);
                    }
                    let hub = crate::adapters::remote::RemoteHub::ledger_bytes(&limits).ok();
                    let markers =
                        crate::adapters::remote::RemoteHub::marker_bytes(&limits, quotas.len());
                    reserve = hub
                        .zip(markers)
                        .and_then(|(ledger, markers)| ledger.checked_add(markers))
                        .and_then(|extra| reserve.checked_add(extra))
                        .ok_or(StartError::InvalidBudget)?;
                }
                Some((limits, reserve))
            }
        };
        let mut extra = budget::Extra {
            telemetry: self.telemetry,
            direct: self.direct(),
            ..budget::Extra::default()
        };
        #[cfg(feature = "remote")]
        if let Some((limits, reserve)) = &remote {
            extra.external_bytes = *reserve;
            // The listener, the network output's thread, and its loss file
            // writer (MS-013 §5.10).
            let loss = network.and_then(|n| n.loss_file.as_ref());
            if loss.is_some_and(|(_, max)| *max < loss_file::MIN_BYTES) {
                return Err(StartError::InvalidBudget);
            }
            extra.threads = 1 + usize::from(network.is_some()) + usize::from(loss.is_some());
            if loss.is_some() {
                extra.control_bytes = loss_file::control_bytes(limits.subscriptions)
                    .ok_or(StartError::InvalidBudget)?;
            }
            extra.switch = network.is_some();
            extra.observer = network.map(|n| budget::RingSpec {
                records: n.ring.map_or(limits.subscription_records, |r| r.0),
                bytes: n.ring.map_or(limits.subscription_bytes, |r| r.1),
                copy_bytes_per_turn: n.copy_bytes_per_turn,
                enabled: n.enabled,
            });
        }
        let derived = budget::derive(&budget, &quotas, &storage, &routes, &retention, extra)?;
        let plan = SessionBuilder::new(derived.session.clone()).validate(&derived.platform)?;
        let mut warnings = self.preset.as_ref().map_or_else(Vec::new, |sizing| {
            warnings(sizing, plan.config().memory.total_bytes, &quotas)
        });
        // Only user writers can log to a classified channel; the tracing
        // writer is excluded. `derive` already checked every quota resolves.
        let reserved = writers[..self.writers.len()]
            .iter()
            .filter_map(|(_, q)| q.or(budget.default_quota()))
            .any(|q| q.important_slots > 0);
        if !reserved && channels.iter().any(|c| c.important_from.is_some()) {
            warnings.push(PlanWarning::NoImportantReserve);
        }
        if !files && sync_given {
            warnings.push(PlanWarning::Unused(Missing::SyncEvery));
        }
        if derived.sync_ahead == Some(false) {
            warnings.push(PlanWarning::NoSyncAhead);
        }
        if derived.direct {
            // The same plan on the other path, whatever memory it is given.
            let budget = budget.clone().memory_bytes(usize::MAX / 4);
            extra.direct = false;
            // A path that is not taken refuses nothing: its error is no warning.
            let other = budget::derive(&budget, &quotas, &storage, &routes, &retention, extra);
            if let Some(dispatched_bytes) = other.ok().map(|other| other.required) {
                if derived.required > dispatched_bytes {
                    warnings.push(PlanWarning::DirectMemory {
                        required_bytes: derived.required,
                        dispatched_bytes,
                    });
                }
            }
        }
        Ok(Resolved {
            sources,
            channels,
            writers: writers.into_iter().map(|(name, _)| name).collect(),
            storage,
            derived,
            plan,
            filled,
            default_quota: budget.default_quota(),
            warnings,
            #[cfg(feature = "tracing-adapter")]
            tracing,
            #[cfg(feature = "remote")]
            remote,
        })
    }

    /// `PlanSources` keys in their documented order (API §25.3).
    fn sources(
        &self,
        filled: &[Missing],
        channels: &[ChannelSpec],
        channel_sources: &[[Option<ValueSource>; 3]],
        writer_sources: &[Option<ValueSource>],
    ) -> PlanSources {
        let or_default = |s: Option<ValueSource>| s.unwrap_or(ValueSource::Default);
        let mut entries = Vec::new();
        for (field, name) in budget::FIELDS.iter().enumerate() {
            let preset = match field {
                budget::MEMORY => Some(Missing::Memory),
                budget::SYNC_EVERY => Some(Missing::SyncEvery),
                budget::DROP_DEADLINE => Some(Missing::DropDeadline),
                budget::WRITER_QUOTA => Some(Missing::WriterQuota),
                _ => None,
            };
            let source = if field == budget::SYNC_EVERY && self.outputs.file_count() == 0 {
                ValueSource::Derived
            } else if preset.is_some_and(|m| filled.contains(&m)) {
                ValueSource::Preset
            } else {
                or_default(self.budget_sources[field])
            };
            entries.push((format!("budget.{name}"), source));
        }
        entries.extend(self.outputs.sources());
        for (spec, sources) in channels.iter().zip(channel_sources) {
            for (field, source) in ["outputs", "minimum", "important_from"].iter().zip(sources) {
                entries.push((
                    format!("channel.{}.{field}", spec.topic),
                    or_default(*source),
                ));
            }
        }
        // The tracing writer is internal: user writers only.
        for ((name, _), source) in self.writers.iter().zip(writer_sources) {
            entries.push((format!("writer.{name}.quota"), or_default(*source)));
        }
        PlanSources { entries }
    }

    /// Where every configured value came from (API §25.3): budget fields,
    /// outputs, channel policy fields and writer quotas, each as
    /// [`ValueSource`]. Resolves like [`plan`](Self::plan) and fails with the
    /// same first error.
    pub fn explain(&self) -> Result<PlanSources, StartError> {
        Ok(self.resolve()?.sources)
    }

    /// The budget `start()` would use, without allocating, binding or creating
    /// files: exact memory partitions, the requirement before any preset
    /// margin, the loss values and which of them the preset filled. Record it
    /// to reproduce a deployment. Errors are those `start()` would return
    /// before IO (missing values, shortfalls with their amounts).
    pub fn plan(&self) -> Result<Plan, StartError> {
        let resolved = self.resolve()?;
        Ok(Plan {
            memory: resolved.plan.config().memory.clone(),
            required_bytes: resolved.derived.required,
            sync_every: resolved.derived.tuning.sync_every,
            drop_deadline: resolved.derived.tuning.drop_deadline,
            writer_quota: resolved.default_quota,
            preset_filled: resolved.filled,
            batch_records: resolved.derived.tuning.batch_records,
            warnings: resolved.warnings,
            write_path: WritePath::of(resolved.derived.direct),
        })
    }

    /// Validate, preallocate, start the default worker and create the output
    /// namespaces. On error nothing keeps running and nothing is left on disk.
    ///
    /// Call it from an ordinary thread, before it becomes a real-time one. On
    /// Linux all of the logger's threads, for files as for the network, take over
    /// the scheduling policy, real-time priority, nice value and CPU set of the
    /// thread that calls this, and the logger changes none of them but the CPUs
    /// ([`Budget::worker_cpus`]). Started from a `SCHED_FIFO` thread, they would
    /// all compete with your control loop at its own priority.
    #[cfg_attr(not(feature = "remote"), allow(unused_mut))]
    pub fn start(mut self) -> Result<Logger, StartError> {
        let Resolved {
            channels,
            writers: names,
            storage,
            mut derived,
            plan,
            #[cfg(feature = "tracing-adapter")]
            tracing,
            #[cfg(feature = "remote")]
            remote,
            ..
        } = self.resolve()?;
        // One external ledger per session, shared by the copy ring and the
        // server buffers (REV-085 RV-282).
        #[cfg(feature = "remote")]
        let ledger = crate::query::QueryBudget::new(&plan);
        #[cfg(feature = "remote")]
        if let Some(observer) = derived.routing.observer.as_mut() {
            observer.budget = ledger.clone();
        }
        for (directory, _) in self.outputs.files() {
            if !directory.is_dir() {
                return Err(StartError::Io(std::io::ErrorKind::NotFound.into()));
            }
        }
        #[cfg(feature = "remote")]
        let network_switch = self.outputs.network_switch();
        #[cfg(feature = "remote")]
        let mut network = self.outputs.take_network();
        #[cfg(feature = "remote")]
        let loss_file = network.as_mut().and_then(|n| n.loss_file.take());
        #[cfg(feature = "remote")]
        let observed = network.is_some();
        #[cfg(feature = "remote")]
        let server = match (self.remote.take(), network) {
            (Some((server, _)), _) => Some(server),
            (None, Some(network)) => Some(network.server),
            (None, None) => None,
        };
        #[cfg(feature = "remote")]
        let remote = match (server, remote) {
            (Some(server), Some((limits, reserve))) => Some((server, limits, reserve)),
            _ => None,
        };
        let session = new_session_id();
        // The listener binds before any namespace exists; dropping it on a
        // later error stops and joins it.
        #[allow(unused_mut)]
        let mut running = remote::Remote::default();
        #[cfg(feature = "remote")]
        let (remote_addr, remote_placed) = match remote {
            None => (None, None),
            Some((server, limits, _)) => {
                let (runtime, placed) = remote::Runtime::start(
                    &ledger,
                    server,
                    limits,
                    session,
                    derived.cpus.clone(),
                    observed,
                    // The switch's markers: one boundary per producer, from
                    // the network output's start state (MS-013 §5.6).
                    network_switch
                        .as_ref()
                        .map(|(_, enabled)| (plan.config().producers.len(), *enabled)),
                )?;
                let address = runtime.address;
                running.runtime = Some(runtime);
                running.observed = observed;
                running.loss_file = loss_file;
                (Some(address), placed)
            }
        };
        let configs: Vec<ChannelConfig> = storage.iter().map(|c| c.channel).collect();
        let mut owner = if derived.direct {
            let mut owner = CaptureOwner::new(&plan, session, 1, &configs)?;
            owner.enable_numbers((1..=derived.retention.len() as u32).collect())?;
            owner
        } else {
            let mut owner = CaptureOwner::new_tracked(
                &plan,
                session,
                1,
                &configs,
                &derived.routing,
                derived.completion,
            )?;
            owner.enable_loss_tracking()?;
            owner
        };
        if self.telemetry {
            owner.enable_telemetry()?;
        }
        // Runtime level/sampling changes (API §22.2); `derive` sized the banks.
        owner
            .enable_config_updates(&derived.routing)
            .map_err(|error| match error {
                ConfigUpdateError::Config(error) => StartError::from(error),
                // The routing is the one the registry was built from.
                _ => StartError::InvalidBudget,
            })?;
        #[cfg(feature = "remote")]
        let producer_count = plan.config().producers.len();
        let slot_bytes: Vec<usize> = plan
            .config()
            .producers
            .iter()
            .map(|p| p.small.slot_bytes)
            .collect();
        let (core, writes, reads) = owner.into_parts();
        let core = Arc::new(core);
        let origin = Instant::now();
        core.wall().check(origin);
        let mut mailboxes = Vec::with_capacity(writes.len());
        let mut writers = Vec::with_capacity(writes.len());
        for (id, ((write, name), bytes)) in
            writes.into_iter().zip(&names).zip(slot_bytes).enumerate()
        {
            let (mailbox, returned) = rtrb::RingBuffer::new(1);
            mailboxes.push(returned);
            let owned = Owned {
                core: Arc::clone(&core),
                write,
                scratch: vec![0; bytes].into_boxed_slice(),
            };
            writers.push((name.clone(), Some(Writer::new(owned, mailbox, id, origin))));
        }
        #[cfg(feature = "tracing-adapter")]
        let sink = match (tracing, writers.pop()) {
            (Some(min), Some((_, Some(writer)))) => {
                let channel =
                    u32::try_from(channels.len()).map_err(|_| StartError::InvalidBudget)?;
                Some(Arc::new(sink::SinkState::new(
                    writer, session, channel, min,
                )))
            }
            (None, Some(last)) => {
                writers.push(last);
                None
            }
            _ => None,
        };
        let held = Held {
            writers: Arc::new(crate::sync::warm_mutex(writers)),
            #[cfg(feature = "tracing-adapter")]
            sink,
        };
        let shared = Arc::new(Shared::new(
            self.outputs.file_count(),
            self.telemetry,
            derived.tuning.sync_every,
            WritePath::of(derived.direct),
            derived.sync_ahead,
        ));
        #[cfg(feature = "remote")]
        shared.placed(remote_placed);
        #[cfg(feature = "remote")]
        if let Some((_, enabled)) = &network_switch {
            let _ = shared
                .switch
                .set(switch::Switch::new(producer_count, *enabled));
        }
        #[cfg(all(test, feature = "remote"))]
        if let Some(runtime) = running.runtime.as_ref() {
            let _ = shared.listener_hub.set(runtime.hub.clone());
        }
        // One request channel per event output, served by its IO thread.
        let mut marks = Vec::with_capacity(derived.events.len());
        let mut events = Vec::new();
        for spec in &derived.events {
            marks.push(spec.map(|spec| {
                let (send, work) = mpsc::channel();
                events.push(send);
                event::Marks::new(spec, work)
            }));
        }
        let (commands, receive) = mpsc::channel();
        let drop_deadline = derived.tuning.drop_deadline;
        let overdue = budget::sync_overdue(derived.tuning.sync_every);
        let host = HostPlan {
            core,
            reads,
            mailboxes,
            plan,
            routing: derived.routing,
            control: derived.control,
            writer: derived.writer,
            retention: derived.retention,
            marks,
            channels: storage,
            outputs: self.outputs.files().map(|(d, _)| d.clone()).collect(),
            tuning: derived.tuning,
            origin,
            shared: Arc::clone(&shared),
            cpus: derived.cpus,
            remote: running,
            held: held.clone(),
            direct: derived.direct.then(|| commands.clone()),
        };
        let (directories, _detached) = match host::spawn(host, receive) {
            Ok(started) => started,
            Err(failed) => {
                // No writer was handed out yet: return every state to the
                // failed host's reaper on this management thread, then wait
                // until it stopped the listener and released the core, so
                // nothing keeps running once `start` returns.
                held.release();
                drop(held);
                if let Some(host) = failed.host {
                    let _ = host.join();
                }
                return Err(failed.error);
            }
        };
        Ok(Logger {
            commands: Some(commands),
            events,
            next_mark: AtomicU64::new(1),
            held,
            channels,
            session,
            directories,
            drop_deadline,
            shared,
            origin,
            overdue,
            #[cfg(feature = "remote")]
            remote_addr,
            #[cfg(feature = "remote")]
            network_name: network_switch.map(|(name, _)| name),
        })
    }
}

fn new_session_id() -> u128 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    nanos
        ^ (u128::from(std::process::id()) << 96)
        ^ (u128::from(NEXT.fetch_add(1, Ordering::Relaxed)) << 64)
}

/// Writers the logger holds itself: declared but not taken, and the tracing
/// connection's internal writer. Shared with the default worker, which makes
/// them apply a posted configuration revision (API §22.2, D1).
type HeldWriters = Arc<Mutex<Vec<(String, Option<Writer>)>>>;

#[derive(Clone)]
pub(crate) struct Held {
    writers: HeldWriters,
    #[cfg(feature = "tracing-adapter")]
    sink: Option<Arc<sink::SinkState>>,
}

impl Held {
    /// Apply the latest posted revision without waiting for an application
    /// thread holding a writer. A later management turn retries skipped locks.
    pub(crate) fn acknowledge(&self) {
        let writers = match self.writers.try_lock() {
            Ok(writers) => Some(writers),
            Err(std::sync::TryLockError::Poisoned(writers)) => Some(writers.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(mut writers) = writers {
            for writer in writers.iter_mut().filter_map(|(_, w)| w.as_mut()) {
                writer.refresh();
            }
        }
        #[cfg(feature = "tracing-adapter")]
        if let Some(sink) = &self.sink {
            sink.acknowledge();
        }
    }

    /// Return every held writer's state (shutdown, failed start); later
    /// tracing events are dropped and counted.
    fn release(&self) {
        self.writers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        #[cfg(feature = "tracing-adapter")]
        if let Some(sink) = &self.sink {
            drop(sink.reclaim());
        }
    }
}

/// A running logger. Management handle: create, query and shut it down on
/// ordinary threads; hand [`Writer`]s to RT threads.
pub struct Logger {
    commands: Option<Sender<Command>>,
    /// Request channel of each event output's IO thread.
    events: Vec<Sender<event::EventWork>>,
    next_mark: AtomicU64,
    held: Held,
    channels: Vec<ChannelSpec>,
    session: u128,
    directories: Vec<PathBuf>,
    drop_deadline: Duration,
    shared: Arc<Shared>,
    origin: Instant,
    overdue: Duration,
    #[cfg(feature = "remote")]
    remote_addr: Option<std::net::SocketAddr>,
    /// Name of the network output, whose switch the handle drives.
    #[cfg(feature = "remote")]
    network_name: Option<String>,
}

impl Logger {
    /// Start declaring a logger.
    pub fn builder() -> LoggerBuilder {
        LoggerBuilder::default()
    }

    /// Copyable tag for a registered topic whose record type is `T`.
    pub fn channel<T: Record + ?Sized>(&self, topic: &str) -> Result<Channel<T>, LookupError> {
        let index = self
            .channels
            .iter()
            .position(|c| c.topic == topic)
            .ok_or(LookupError::Unknown)?;
        if self.channels[index].schema != T::SCHEMA {
            return Err(LookupError::SchemaMismatch);
        }
        let id = u32::try_from(index + 1).map_err(|_| LookupError::Unknown)?;
        Ok(Channel::new(self.session, id))
    }

    /// Take a declared writer. Each writer can be taken once.
    pub fn take_writer(&self, name: &str) -> Result<Writer, LookupError> {
        let mut writers = self
            .held
            .writers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (_, slot) = writers
            .iter_mut()
            .find(|(n, _)| n == name)
            .ok_or(LookupError::Unknown)?;
        slot.take().ok_or(LookupError::AlreadyTaken)
    }

    /// Session namespace directory of every file output, in declaration order.
    pub fn directories(&self) -> &[PathBuf] {
        &self.directories
    }

    /// Whether the default worker has failed; new records are then rejected.
    pub fn worker_failed(&self) -> bool {
        self.shared.worker_failed.load(Ordering::Acquire)
    }

    /// Current worker, output, placement and telemetry status. General path:
    /// it allocates the per-output list and may briefly lock the sample.
    pub fn health(&self) -> Health {
        let now = u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX);
        #[allow(unused_mut)]
        let mut health = self.shared.health(now, self.overdue);
        #[cfg(feature = "tracing-adapter")]
        {
            health.tracing_dropped = self.held.sink.as_ref().map(|s| s.dropped());
        }
        health
    }

    /// Bound listener address of [`LoggerBuilder::remote`] or
    /// [`LoggerBuilder::network_output`]; `None` without either.
    #[cfg(feature = "remote")]
    pub fn remote_addr(&self) -> Option<std::net::SocketAddr> {
        self.remote_addr
    }

    /// Switch the network output `name` on or off while running (API §25.4,
    /// ADR-019). Subscribe first, then switch on: `boundary` receives, per
    /// producer, the lowest `accepted_seq` the change applies to. It is a
    /// buffer the caller owns: empty when not
    /// wanted, otherwise [`OutputState::producers`] long (index =
    /// `producer_id`) — any other length is
    /// [`SwitchError::BoundaryLength`] before anything happens. On `Ok`,
    /// `boundary[p]` is the next sequence the dispatcher takes from producer
    /// `p` when the change took effect: a lower bound, the first record
    /// actually copied after switching on can be later. On `Err` it is left
    /// as it was.
    ///
    /// The cutoff is the moment the dispatcher copies a record: from the
    /// turn the change takes effect, records it takes are copied or not.
    /// While off, the dispatcher checks the observer's switch flag (owned by
    /// the dispatching thread) per observed record, counts it
    /// `switched_off` in [`NetworkHealth`] and copies no payload. A failed
    /// network output stays failed: switching it on copies nothing.
    ///
    /// General path: the call blocks until the default worker settles the
    /// command, at most `deadline` plus 100 ms. Do not call it from an RT
    /// thread. While waiting the call holds no lock and allocates nothing,
    /// and it rechecks the command every 1 ms. A thread sleep can last
    /// longer than asked, and the thread can be preempted, so the call can
    /// return later than `deadline` plus 100 ms; such calls are counted in
    /// [`OutputState::late_returns`] and [`OutputState::max_late`]. The
    /// deadline is absolute, so late wake-ups within one call do not add
    /// up. Whether the change takes effect is decided once, by a
    /// compare-and-swap between the worker's commit and this call's cancel
    /// at the deadline: `Timeout` means it never takes effect, a committed
    /// command takes effect exactly once. The worker checks the deadline
    /// right before its commit; a worker preempted between that check and
    /// the commit can still commit after the deadline if this call has not
    /// cancelled yet (it then reports `Committed`, `Ok`, or `HostFailed` if
    /// the worker ends before publishing). A lock on the command queue got
    /// only after the deadline admits nothing (`Timeout`). The value
    /// returned is the command's state when the call last looked: a call
    /// woken after its grace can find the command already applied and
    /// return `Ok` instead of [`SwitchError::Committed`]; an error reports
    /// the state last read, and a `Committed` command can move on after the
    /// call returned — [`switch_status`](Self::switch_status) gives its
    /// final result. Asking for the
    /// state already in effect returns a receipt with `changed: false` and
    /// the current epoch.
    ///
    /// ```no_run
    /// # use dot_logger::logger::{Logger, SwitchError};
    /// # use std::time::Duration;
    /// # fn toggle(logger: &Logger) -> Result<(), SwitchError> {
    /// // Once, before switching: the buffer the receipts' boundary goes into.
    /// let producers = logger.output_state("net").map_or(0, |s| s.producers);
    /// let mut boundary = vec![0; producers];
    /// let receipt =
    ///     logger.set_output_enabled("net", true, Duration::from_millis(200), &mut boundary)?;
    /// assert!(logger.output_state("net").is_some_and(|s| s.epoch >= receipt.epoch));
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`SwitchError::NotFound`] when `name` is not the network output;
    /// the others as documented on [`SwitchError`]. `Closing`, `Busy`,
    /// `Timeout` and `WorkerFailed` guarantee the command had no effect.
    #[cfg(feature = "remote")]
    pub fn set_output_enabled(
        &self,
        name: &str,
        enabled: bool,
        deadline: Duration,
        boundary: &mut [u64],
    ) -> Result<SwitchReceipt, SwitchError> {
        self.switch_named(name)
            .ok_or(SwitchError::NotFound)?
            .set_into(enabled, deadline, boundary)
    }

    /// Published switch state of the network output `name`; `None` when
    /// `name` is not the network output (file outputs and the `remote()` tap
    /// have no switch). General path.
    #[cfg(feature = "remote")]
    pub fn output_state(&self, name: &str) -> Option<OutputState> {
        let switch = self.switch_named(name)?;
        let (epoch, enabled) = switch.state();
        let (late_returns, max_late) = switch.lateness();
        let subscribers = self.shared.network.get().map_or(0, |n| {
            usize::try_from(n.hub.active_subscriptions()).unwrap_or(usize::MAX)
        });
        Some(OutputState {
            epoch,
            enabled,
            subscribers,
            producers: switch.producers(),
            late_returns,
            max_late,
        })
    }

    /// Current result of a command [`set_output_enabled`](Self::set_output_enabled)
    /// returned as [`SwitchError::Committed`] or [`SwitchError::HostFailed`].
    /// The eight most recently settled commands are kept; an older one is
    /// [`SwitchStatus::Unknown`] — then an `epoch` from
    /// [`output_state`](Self::output_state)`(name)` at least the command's
    /// epoch means it was published. The boundary of an `Applied` command
    /// goes into `boundary`, with the same length rule as
    /// [`set_output_enabled`](Self::set_output_enabled); nothing is
    /// allocated. `id` must come from this logger: an ID from another
    /// logger can name a different command here. A logger without a network
    /// output has no commands: every ID is `Unknown` and `boundary` is not
    /// checked.
    ///
    /// # Errors
    ///
    /// [`SwitchError::BoundaryLength`] when `boundary` is neither empty nor
    /// [`OutputState::producers`] long.
    #[cfg(feature = "remote")]
    pub fn switch_status(
        &self,
        id: CommandId,
        boundary: &mut [u64],
    ) -> Result<SwitchStatus, SwitchError> {
        self.shared
            .switch
            .get()
            .map_or(Ok(SwitchStatus::Unknown), |s| s.status_into(id, boundary))
    }

    #[cfg(feature = "remote")]
    fn switch_named(&self, name: &str) -> Option<&switch::Switch> {
        if self.network_name.as_deref() != Some(name) {
            return None;
        }
        self.shared.switch.get()
    }

    /// The tracing/`log` sink declared with [`LoggerBuilder::tracing`].
    /// Clones share one internal writer; shutdown reclaims it.
    #[cfg(feature = "tracing-adapter")]
    pub fn tracing(&self) -> Result<TracingSink, LookupError> {
        self.held
            .sink
            .as_ref()
            .map(|state| TracingSink {
                state: Arc::clone(state),
            })
            .ok_or(LookupError::Unknown)
    }

    /// Protect the records around now on every output declared with
    /// [`Retention::events`] (API §22.3). General path: it allocates, sends
    /// one request to each event output's IO thread and waits for the
    /// answers at most `4 × sync_every + 1 s` (the periodic sync's overdue
    /// bound); a failed mark waits once more as long for its rollback. RT
    /// threads do not call this; they notify a thread that does.
    ///
    /// The event time is read here, so the window is
    /// `[at_ns - pre, at_ns + post]` of [`EventMark::at_ns`] on the clock of
    /// [`Writer::now_ns`], also for records that arrive at the file later.
    /// Files holding records in it are not deleted until
    /// `at_ns + post + hold` (expired at least once per `sync_every` after
    /// that) or [`release_event`](Self::release_event).
    ///
    /// # Errors
    ///
    /// [`EventError::NotConfigured`] without an event output;
    /// [`EventError::Quota`] when an output already holds `max_events`
    /// windows or would exceed its `protected_bytes`;
    /// [`EventError::Closing`] when the worker has stopped;
    /// [`EventError::Failed`] on a file fault or no answer in time. After
    /// any error the outputs that did protect the window release it again,
    /// so no output keeps a window the caller has no mark for.
    pub fn mark_event(&self) -> Result<EventMark, EventError> {
        if self.events.is_empty() {
            return Err(EventError::NotConfigured);
        }
        let at = u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let id = self.next_mark.fetch_add(1, Ordering::Relaxed);
        let result = self.ask(|reply| event::EventWork::Mark { id, at, reply });
        match result {
            Ok(()) => Ok(EventMark::new(self.session, id, at, self.events.len())),
            Err(error) => {
                // Requests are served in order, so this also releases a
                // late protection of an output that did not answer in time.
                let _ = self.ask_all(|reply| event::EventWork::Release { id, reply });
                Err(error)
            }
        }
    }

    /// Release `mark` on every event output before its hold ends, so the
    /// ring may delete its files again. General path with the same bounded
    /// wait as [`mark_event`](Self::mark_event). A mark that already expired
    /// or was released is `Ok`.
    ///
    /// # Errors
    ///
    /// [`EventError::NotConfigured`] without an event output;
    /// [`EventError::Failed`] for a mark of another logger or no answer in
    /// time; [`EventError::Closing`] when the worker has stopped.
    pub fn release_event(&self, mark: EventMark) -> Result<(), EventError> {
        if self.events.is_empty() {
            return Err(EventError::NotConfigured);
        }
        if mark.session() != self.session {
            return Err(EventError::Failed);
        }
        let id = mark.id();
        self.ask(|reply| event::EventWork::Release { id, reply })
    }

    /// Send one request to every event output and wait for all answers
    /// until the overdue bound; the most severe failure wins.
    fn ask(&self, request: impl Fn(event::Reply) -> event::EventWork) -> Result<(), EventError> {
        if self.worker_failed() {
            return Err(EventError::Closing);
        }
        self.ask_all(request)
    }

    /// Cleanup must reach every live output even after another worker failed.
    fn ask_all(
        &self,
        request: impl Fn(event::Reply) -> event::EventWork,
    ) -> Result<(), EventError> {
        let (reply, answers) = mpsc::channel();
        let mut sent = 0;
        let mut result = Ok(());
        for output in &self.events {
            match output.send(request(reply.clone())) {
                Ok(()) => sent += 1,
                Err(_) => result = worse(result, EventError::Closing),
            }
        }
        drop(reply);
        let deadline = budget::later(Instant::now(), self.overdue);
        for _ in 0..sent {
            let wait = deadline.saturating_duration_since(Instant::now());
            match answers.recv_timeout(wait) {
                Ok(Ok(())) => {}
                Ok(Err(error)) => result = worse(result, error),
                Err(RecvTimeoutError::Timeout) => return worse(result, EventError::Failed),
                // An IO thread ended with the request unanswered.
                Err(RecvTimeoutError::Disconnected) => return worse(result, EventError::Closing),
            }
        }
        result
    }

    /// Change a channel's minimum level and sampling while running (API
    /// §22.2) and return its posted configuration revision. Writers apply it
    /// at their next call boundary; this does not wait for file rotation or sync. Records sent at a less severe level are then
    /// [`Logged::Skipped`]; of the Normal records at or above it, the first
    /// and every `sample_every`-th are kept (1 keeps all), while Important
    /// records are never sampled out. Every stored record carries the
    /// revision it was admitted under, so records before and after a change
    /// stay distinguishable.
    ///
    /// General path: the default worker posts the change and this call waits
    /// for its answer. Each writer applies a posted change at its next
    /// [`Writer::try_log`] or [`Writer::refresh`]; writers still held by the
    /// logger (not taken, the tracing writer) and writers already dropped are
    /// handled by the logger. A change can only be posted once every writer
    /// applied the previous one and the records admitted before it were
    /// written; the worker retries until `Budget::drop_deadline` passes and
    /// then reports [`ConfigError::Busy`]. Asking for the policy already in
    /// effect posts nothing and returns its revision. The first revision is 1.
    ///
    /// ```no_run
    /// # use dot_logger::logger::{Logger, Writer, Level};
    /// # fn adjust(logger: &Logger, writer: &mut Writer) -> Result<(), Box<dyn std::error::Error>> {
    /// let channel = logger.channel::<[u8]>("robot/pose")?;
    /// let _posted = logger.set_channel(channel, Level::Warn, 3)?;
    /// writer.refresh(); // Optional when this writer logs regularly.
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`ConfigError::Invalid`] for `sample_every == 0` or a channel of
    /// another logger; [`ConfigError::Busy`], [`ConfigError::Closing`] and
    /// [`ConfigError::Failed`] as documented on [`ConfigError`].
    pub fn set_channel<T: ?Sized>(
        &self,
        channel: Channel<T>,
        minimum: Level,
        sample_every: u32,
    ) -> Result<u64, ConfigError> {
        let known =
            usize::try_from(channel.id).is_ok_and(|id| (1..=self.channels.len()).contains(&id));
        if channel.session != self.session || !known || sample_every == 0 {
            return Err(ConfigError::Invalid);
        }
        let commands = self.commands.as_ref().ok_or(ConfigError::Closing)?;
        // D1: writers the logger holds apply the latest revision first, so
        // only taken writers can hold the change back.
        self.held.acknowledge();
        let (reply, answer) = mpsc::channel();
        commands
            .send(Command::Configure {
                channel: crate::control::config_update::ChannelPatch {
                    channel_id: channel.id,
                    minimum_level: minimum,
                    sample_every,
                },
                deadline: budget::later(Instant::now(), self.drop_deadline),
                reply,
            })
            .map_err(|_| ConfigError::Failed)?;
        // The worker answers by the deadline; the grace covers its turn.
        match answer.recv_timeout(self.drop_deadline.saturating_add(REPORT_GRACE)) {
            Ok(result) => result,
            Err(_) => Err(ConfigError::Failed),
        }
    }

    /// Close admission, drain, synchronize and publish every file, then report.
    /// After `deadline` the current state is returned as `Incomplete`.
    pub fn shutdown(mut self, deadline: Duration) -> Result<Shutdown, ShutdownError> {
        self.request_shutdown(deadline)
    }

    fn request_shutdown(&mut self, deadline: Duration) -> Result<Shutdown, ShutdownError> {
        // Untaken writers return their state before the report counts them.
        self.held.release();
        let commands = self.commands.take().ok_or(ShutdownError::WorkerFailed)?;
        let (reply, progress) = mpsc::channel();
        commands
            .send(Command::Shutdown {
                deadline: budget::later(Instant::now(), deadline),
                reply,
            })
            .map_err(|_| ShutdownError::WorkerFailed)?;
        #[cfg(test)]
        let progress = ObservedReceiver {
            channel: progress,
            probe: Arc::clone(&self.shared.report_receive),
        };
        PendingShutdown { progress }.wait(deadline.saturating_add(REPORT_GRACE))
    }
}

impl Drop for Logger {
    fn drop(&mut self) {
        if self.commands.is_some() {
            // Bounded shutdown; the report cannot be returned from Drop.
            if let Ok(Shutdown::Incomplete { pending, .. }) =
                self.request_shutdown(self.drop_deadline)
            {
                drop(pending);
            }
        }
    }
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("session", &format_args!("{:032x}", self.session))
            .field("directories", &self.directories)
            .finish_non_exhaustive()
    }
}

/// Combine per-output answers: Failed over Closing over Quota.
fn worse(result: Result<(), EventError>, error: EventError) -> Result<(), EventError> {
    let rank = |e: &EventError| match e {
        EventError::Failed => 3,
        EventError::Closing => 2,
        EventError::Quota => 1,
        EventError::NotConfigured => 0,
    };
    match result {
        Err(current) if rank(&current) >= rank(&error) => Err(current),
        _ => Err(error),
    }
}

/// Profile warnings for a plan (API §19.8). Writers with their own quota are
/// outside the preset's declared load.
fn warnings(
    sizing: &Sizing,
    budget_bytes: usize,
    quotas: &[Option<WriterQuota>],
) -> Vec<PlanWarning> {
    let Some(machine) = sizing.machine() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(available) = machine.available_memory {
        if budget_bytes as u64 > available {
            out.push(PlanWarning::Memory {
                budget_bytes,
                available_bytes: available,
            });
        }
    }
    let writers = quotas.iter().filter(|q| q.is_none()).count() as u64;
    let offered = sizing.offered_bytes_per_second().saturating_mul(writers);
    if offered > machine.load_limit {
        out.push(PlanWarning::Load {
            offered_bytes_per_second: offered,
            limit_bytes_per_second: machine.load_limit,
        });
    }
    out
}
