//! Default worker: one management host thread plus file IO threads
//! (ADR-012 §4–5). Every core borrow lives on these threads' stacks; the RT
//! side only holds `Writer`s, so the existing scoped contracts are unchanged.
//!
//! # Which write path
//!
//! `budget::derive` decides once, at the start, from the outputs and
//! `Budget::io_threads`:
//!
//! - [`direct`]: one file thread writes straight from the writers' rings. For a
//!   logger with file outputs only, no `remote()`, and either one file or
//!   `io_threads` left at 1.
//! - [`dispatched`]: the host copies every record to its outputs and each file
//!   thread writes its share. For the rest: a network output must go on while a
//!   disk stalls, and file threads asked for keep the disks apart.
//!
//! The files and the causes of loss are the same. What a record costs is not, nor
//! are some counts after a failed sync or a missed deadline: the API contract, §26,
//! lists every difference that shows. What both paths do is here and in `file`.
//!
//! # Limits that are rules of thumb
//!
//! | Limit | Value | Larger | Smaller |
//! |---|---|---|---|
//! | `direct::BATCH_BYTES` | 1 MiB | Originals return later, syncs and event requests wait longer | More calls: 256 KiB wrote large records 4 % slower |
//! | `disk::AHEAD_BYTES` | 1 MiB | More left for the sync that counts | More syncs ahead |
//! | `MAX_PENDING_FILES`, `MAX_PENDING_BYTES` (storage) | 4 files, 64 MiB | More unpublished behind a slow disk | The file thread waits sooner |
//! | [`RawHold`] | Half of a writer's raw slots | A writer runs out before its batch is written | Smaller batches |
//! | `BYTES_PER_READ` (query) | 8 KiB | Reads more between records to save a call | More calls |
//!
//! Change one only with `scripts/check-slowdown.py`: a better value for one size of
//! record can be a worse one for another. The API contract, §18.4, states those of
//! the disk thread, and `MAX_PENDING_FILES` is part of the memory plan.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::{JoinHandle, ScopedJoinHandle};
use std::time::{Duration, Instant};

use crate::capture::{CaptureCore, ReadState};
use crate::completion::{FailureReason, ProducerRange};
use crate::config::ValidatedConfig;
use crate::control::{ControlConfig, ShutdownReport};
use crate::diagnostics::available_bytes;
use crate::platform::Requirement;
use crate::routing::{Router, RoutingConfig};
use crate::storage::{
    FileStore, RetentionConfig, RetentionError, SegmentLog, StorageChannel, StorageError,
    WriterBudget, WriterConfig,
};

use super::affinity::pin_current;
use super::budget::{self, STACK_BYTES, Tuning};
use super::disk::{DiskQueue, DiskThread, OutputStore};
use super::event::Marks;
use super::health::{AFFINITY_APPLIED, AFFINITY_FAILED, AFFINITY_NONE, Shared};
use super::remote::Remote;
use super::writer::Owned;
use super::{ConfigError, FacadeReport, Held, StartError};
use crate::control::config_update::{ChannelPatch, ConfigPatch, ConfigUpdateError, ConfigUpdates};

pub(super) mod direct;
pub(super) mod dispatched;
mod file;

use file::FileOutput;

type Probe = Box<dyn FnMut() -> std::io::Result<u64> + Send>;
type Log = SegmentLog<OutputStore<Probe>>;

/// Management command from the `Logger` handle.
pub(crate) enum Command {
    Shutdown {
        deadline: Instant,
        reply: Sender<ShutdownProgress>,
    },
    /// `Logger::set_channel` (API §22.2): post one channel policy, retrying
    /// while the previous change settles, until `deadline`.
    Configure {
        channel: ChannelPatch,
        deadline: Instant,
        reply: Sender<Result<u64, ConfigError>>,
    },
    /// The writing thread of [`direct`] has news in the shared state.
    Woken,
}
impl Command {
    /// A shutdown is returned: its deadline and where its reports go. One
    /// configuration change may wait in `configuring`; the next is refused.
    fn accept(
        self,
        configuring: &mut Option<Configure>,
    ) -> Option<(Instant, Option<Sender<ShutdownProgress>>)> {
        match self {
            Self::Shutdown { deadline, reply } => return Some((deadline, Some(reply))),
            Self::Configure { reply, .. } if configuring.is_some() => {
                let _ = reply.send(Err(ConfigError::Busy));
            }
            Self::Configure {
                channel,
                deadline,
                reply,
            } => {
                *configuring = Some(Configure {
                    channel,
                    deadline,
                    reply,
                });
            }
            Self::Woken => {}
        }
        None
    }
}

/// Shutdown progress sent back to the waiting handle.
pub(crate) enum ShutdownProgress {
    Incomplete(FacadeReport),
    Closed(FacadeReport),
}

/// Everything the host thread owns. Moved in once; nothing returns.
pub(crate) struct HostPlan {
    pub(crate) core: Arc<CaptureCore>,
    pub(crate) reads: Vec<ReadState>,
    pub(crate) mailboxes: Vec<rtrb::Consumer<Owned>>,
    pub(crate) plan: ValidatedConfig,
    pub(crate) routing: RoutingConfig,
    pub(crate) control: ControlConfig,
    pub(crate) writer: WriterConfig,
    pub(crate) retention: Vec<RetentionConfig>,
    /// Event state of each output, handed to the IO thread that owns it.
    pub(crate) marks: Vec<Option<Marks>>,
    pub(crate) channels: Vec<StorageChannel>,
    pub(crate) outputs: Vec<PathBuf>,
    pub(crate) tuning: Tuning,
    pub(crate) origin: Instant,
    pub(crate) shared: Arc<Shared>,
    /// Validated worker CPU list.
    pub(crate) cpus: Option<(Vec<usize>, Requirement)>,
    /// Running remote server, stopped by the host before it reports Closed.
    pub(crate) remote: Remote,
    /// Writers the `Logger` holds; acknowledged before a channel change.
    pub(crate) held: Held,
    /// The host's own command channel, for files written straight from the
    /// rings ([`direct`]); `None` for the path through the dispatcher.
    pub(crate) direct: Option<Sender<Command>>,
}

/// A host that failed to start. When `host` is present the thread is still
/// cleaning up (listener, reaper) and must be joined once the caller dropped
/// every writer it still holds (REV-051 RV-122).
pub(crate) struct SpawnFailed {
    pub(crate) error: StartError,
    pub(crate) host: Option<JoinHandle<()>>,
}

// Test-only: the next start on this thread fails at its first IO thread.
#[cfg(test)]
thread_local!(pub(super) static FAIL_IO_START: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Start the host and wait until it built every component or failed.
pub(crate) fn spawn(
    plan: HostPlan,
    commands: Receiver<Command>,
) -> Result<(Vec<PathBuf>, JoinHandle<()>), SpawnFailed> {
    #[cfg(test)]
    if FAIL_IO_START.take() {
        plan.shared.inject.store(4, Ordering::Release);
    }
    let (ready, started) = mpsc::sync_channel(1);
    let handle = std::thread::Builder::new()
        .name("dot-logger-host".into())
        .stack_size(STACK_BYTES)
        .spawn(move || host_main(plan, commands, ready))
        .map_err(|error| SpawnFailed {
            error: StartError::Io(error),
            host: None,
        })?;
    let error = match started.recv() {
        Ok(Ok(directories)) => return Ok((directories, handle)),
        Ok(Err(error)) => error,
        Err(_) => StartError::WorkerFailed,
    };
    Err(SpawnFailed {
        error,
        host: Some(handle),
    })
}

fn ns(origin: Instant, now: Instant) -> u64 {
    u64::try_from(now.saturating_duration_since(origin).as_nanos()).unwrap_or(u64::MAX)
}

/// Closes RT admission on every host exit path, including unwinding.
struct CloseOnExit<'a>(&'a CaptureCore);
impl Drop for CloseOnExit<'_> {
    fn drop(&mut self) {
        self.0.control().close();
    }
}

/// Stops IO threads on every host-loop exit path, including unwinding.
struct StopOnExit<'a>(&'a Shared);
impl Drop for StopOnExit<'_> {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Release);
    }
}

/// True once every writer finished dropping, i.e. released its mailbox
/// producer. A pushed state alone is not enough: the writer's drop glue may
/// still be running, and whichever side drops its ring end last frees the ring
/// and the state in it. Waiting for abandonment keeps this thread the last
/// dropper (REV-051 RV-120).
pub(crate) fn writers_returned<T>(mailboxes: &[rtrb::Consumer<T>]) -> bool {
    mailboxes.iter().all(rtrb::Consumer::is_abandoned)
}

/// Writers that have not finished dropping yet.
pub(crate) fn writers_outstanding<T>(mailboxes: &[rtrb::Consumer<T>]) -> usize {
    mailboxes.iter().filter(|m| !m.is_abandoned()).count()
}

/// Sleep of an idle thread: `idle_wait`, shortened only to the remaining hold
/// time of a batch that an IO thread already holds, or to the host's next check
/// of the wall clock.
pub(crate) fn idle_sleep(
    idle_wait: Duration,
    batch_wait: Duration,
    held: impl IntoIterator<Item = Instant>,
    now: Instant,
) -> Duration {
    held.into_iter()
        .map(|since| batch_wait.saturating_sub(now.saturating_duration_since(since)))
        .fold(idle_wait, Duration::min)
}

fn host_main(
    plan: HostPlan,
    commands: Receiver<Command>,
    ready: SyncSender<Result<Vec<PathBuf>, StartError>>,
) {
    let HostPlan {
        core,
        mut reads,
        mut mailboxes,
        plan,
        routing,
        control,
        writer,
        retention,
        marks,
        channels,
        outputs,
        tuning,
        origin,
        shared,
        cpus,
        mut remote,
        held,
        direct,
    } = plan;
    let mut ready = Some(ready);
    {
        let close = CloseOnExit(&core);
        let flags = &*shared;
        let config = Config {
            plan: &plan,
            control,
            writer,
            retention: &retention,
            channels: &channels,
            outputs: &outputs,
            tuning,
            origin,
            flags,
            cpus: cpus.as_ref(),
        };
        let result = catch_unwind(AssertUnwindSafe(|| {
            pin(&config)?;
            let links = Links {
                commands: &commands,
                ready: &mut ready,
                remote: &mut remote,
                held: &held,
            };
            if let Some(wake) = direct {
                return direct::run(
                    &core,
                    &mut reads,
                    &mut mailboxes,
                    direct::Declared {
                        routing: &routing,
                        marks,
                    },
                    &config,
                    links,
                    wake,
                );
            }
            dispatched::run(
                &core,
                &mut reads,
                &mut mailboxes,
                routing,
                &config,
                marks,
                links,
            )
        }));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                flags.worker_failed.store(true, Ordering::Release);
                if let Some(ready) = ready.take() {
                    let _ = ready.send(Err(error));
                }
            }
            Err(_) => flags.worker_failed.store(true, Ordering::Release),
        }
        // `run` returned or unwound: no host code touches switch commands,
        // the observe state or the epoch any more (MS-013 §5.6, RV-261).
        #[cfg(feature = "remote")]
        if let Some(switch) = flags.switch.get() {
            switch.host_exited();
        }
        if let Some(ready) = ready.take() {
            let _ = ready.send(Err(StartError::WorkerFailed));
        }
        drop(close);
    }
    // No more commands are read: a later `shutdown` fails fast as WorkerFailed
    // instead of waiting for a reply that never comes.
    drop(commands);
    // The reaper below waits for every writer; this clone must not keep any.
    drop(held);
    // Every exit path (including failure and panic) stops the listener.
    remote.stop();
    // Reaper: an outstanding Writer still points into `core` and its rings.
    // Keep this thread as their last owner until every writer finished
    // dropping, so no RT thread ever performs the final release (ADR-012 §3).
    let mut wait = tuning.idle_wait.max(Duration::from_millis(1));
    while !writers_returned(&mailboxes) {
        std::thread::sleep(wait);
        wait = wait.saturating_mul(2).min(Duration::from_millis(100));
    }
    drop(mailboxes);
    drop(reads);
    drop(core);
}

struct Config<'a> {
    plan: &'a ValidatedConfig,
    control: ControlConfig,
    writer: WriterConfig,
    retention: &'a [RetentionConfig],
    channels: &'a [StorageChannel],
    outputs: &'a [PathBuf],
    tuning: Tuning,
    origin: Instant,
    flags: &'a Shared,
    cpus: Option<&'a (Vec<usize>, Requirement)>,
}

/// The host's management connections: handle commands, the start-up report
/// and the remote server.
struct Links<'a> {
    commands: &'a Receiver<Command>,
    ready: &'a mut Option<SyncSender<Result<Vec<PathBuf>, StartError>>>,
    remote: &'a mut Remote,
    held: &'a Held,
}

/// Restrict the calling worker thread to the configured CPUs. A `Required`
/// placement that fails rejects startup; an `Optional` one is reported.
fn pin(config: &Config<'_>) -> Result<(), StartError> {
    let Some((cpus, requirement)) = config.cpus else {
        return Ok(());
    };
    match pin_current(cpus) {
        Ok(()) => {
            // Another worker may already have recorded a failure; keep it.
            let _ = config.flags.affinity.compare_exchange(
                AFFINITY_NONE,
                AFFINITY_APPLIED,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            Ok(())
        }
        Err(error) if *requirement == Requirement::Required => Err(StartError::Io(error)),
        Err(_) => {
            config
                .flags
                .affinity
                .store(AFFINITY_FAILED, Ordering::Release);
            Ok(())
        }
    }
}

/// Remove namespaces created by a failed start; never touches other paths.
fn remove_created(directories: &[PathBuf]) {
    for dir in directories {
        let _ = std::fs::remove_dir_all(dir);
        if let Some(session) = dir.parent() {
            let _ = std::fs::remove_dir(session);
        }
    }
}

fn open_logs(
    budget: impl Fn(u32) -> Result<WriterBudget, StartError>,
    config: &Config<'_>,
    disk_queue: Option<&DiskQueue>,
) -> Result<(Vec<Log>, Vec<PathBuf>), StartError> {
    let mut logs = Vec::with_capacity(config.outputs.len());
    let mut directories = Vec::with_capacity(config.outputs.len());
    let now = ns(config.origin, Instant::now());
    let result = (|| {
        for (index, (base, retention)) in config.outputs.iter().zip(config.retention).enumerate() {
            let target = u32::try_from(index + 1).map_err(|_| StartError::InvalidBudget)?;
            let budget = budget(target)?;
            let probe_path = base.clone();
            let probe: Probe = Box::new(move || available_bytes(&probe_path));
            let store = FileStore::new(base, &budget, probe).map_err(StartError::Io)?;
            directories.push(store.directory().to_path_buf());
            let store = OutputStore::new(store, retention, disk_queue);
            #[cfg(test)]
            let store = {
                let mut store = store;
                store.disk = Some((Arc::clone(&config.flags.disk), target));
                store
            };
            logs.push(SegmentLog::new(
                budget,
                config.writer,
                config.channels.to_vec(),
                *retention,
                store,
                now,
            )?);
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok((logs, directories)),
        Err(error) => {
            drop(logs);
            remove_created(&directories);
            Err(error)
        }
    }
}

/// A `set_channel` request waiting for the previous change to settle.
struct Configure {
    channel: ChannelPatch,
    deadline: Instant,
    reply: Sender<Result<u64, ConfigError>>,
}

/// Make every producer the host can reach apply the latest posted revision
/// (API §22.2, D1): writers the `Logger` holds, without waiting for a lock in
/// use, and the states of dropped writers waiting in their mailboxes.
fn acknowledge(core: &CaptureCore, held: &Held, mailboxes: &mut [rtrb::Consumer<Owned>]) {
    held.acknowledge();
    for (id, mailbox) in mailboxes.iter_mut().enumerate() {
        // Read without commit: the state stays in the mailbox for the reaper.
        if let Ok(mut chunk) = mailbox.read_chunk(1) {
            let (first, _) = chunk.as_mut_slices();
            if let Some(owned) = first.first_mut() {
                core.producer(id, &mut owned.write).apply_pending_config();
            }
        }
    }
}

/// Try to answer a `set_channel` request; returned while it has to wait.
fn serve_configure(
    request: Configure,
    closing: bool,
    now: Instant,
    core: &CaptureCore,
    held: &Held,
    mailboxes: &mut [rtrb::Consumer<Owned>],
    flags: &Shared,
) -> Option<Configure> {
    let closing = closing || core.is_closing() || flags.worker_failed.load(Ordering::Acquire);
    let result = if closing {
        Some(Err(ConfigError::Closing))
    } else if now >= request.deadline {
        Some(Err(ConfigError::Busy))
    } else {
        acknowledge(core, held, mailboxes);
        configure(core.config_updates(), &request.channel)
    };
    let Some(result) = result else {
        return Some(request);
    };
    let _ = request.reply.send(result);
    None
}

/// One attempt to post `channel` on top of the latest posted revision.
/// `None` means retry: the previous change has not settled yet.
fn configure(
    updates: Option<ConfigUpdates<'_>>,
    channel: &ChannelPatch,
) -> Option<Result<u64, ConfigError>> {
    let Some(updates) = updates else {
        return Some(Err(ConfigError::Failed));
    };
    let Ok(base) = updates.posted_revision() else {
        return Some(Err(ConfigError::Failed));
    };
    let error = match updates.channel_policy(base, channel.channel_id) {
        // Already in effect: posting it again would be an empty patch.
        Ok(current) if current == *channel => return Some(Ok(base)),
        Ok(_) => {
            let patch = ConfigPatch {
                channels: vec![*channel],
                ..ConfigPatch::default()
            };
            match updates.apply_config(base, &patch) {
                Ok(revision) => return Some(Ok(revision)),
                Err(error) => error,
            }
        }
        Err(error) => error,
    };
    match error {
        // The host is the only poster, so Conflict cannot persist; Busy
        // clears once every producer applied the change and its records drained.
        ConfigUpdateError::RevisionBusy | ConfigUpdateError::Conflict => None,
        ConfigUpdateError::InvalidPatch => Some(Err(ConfigError::Invalid)),
        ConfigUpdateError::Closing => Some(Err(ConfigError::Closing)),
        ConfigUpdateError::BufferTooSmall
        | ConfigUpdateError::Untracked
        | ConfigUpdateError::RestartRequired
        | ConfigUpdateError::RevisionExhausted
        | ConfigUpdateError::Config(_)
        | ConfigUpdateError::Unavailable => Some(Err(ConfigError::Failed)),
    }
}

/// Call the loss counters final if they are: only returned writers and a
/// successful, fully drained shutdown prove that no producer or encoder can still
/// change one.
fn confirm_losses(
    core: &CaptureCore,
    report: &ShutdownReport,
    mailboxes: &[rtrb::Consumer<Owned>],
    active_calls: usize,
) {
    if report.is_success() && writers_outstanding(mailboxes) == 0 && active_calls == 0 {
        core.prove_loss_quiescent();
    }
}

/// What a file thread does around its own `work`: report whether it got its
/// CPUs, work, `clean` up, and write its publication cell last. `clean` tells
/// whether an output failed.
fn file_thread<T: ?Sized>(
    index: usize,
    cell: &AtomicU64,
    config: &Config<'_>,
    pinned: SyncSender<Result<(), StartError>>,
    state: &mut T,
    work: impl FnOnce(&mut T) -> Option<Instant>,
    clean: impl FnOnce(&mut T) -> bool,
) {
    let placed = pin(config);
    #[cfg(test)]
    let placed = if config.flags.inject.load(Ordering::Acquire) == 4 {
        Err(StartError::WorkerFailed)
    } else {
        placed
    };
    let ok = placed.is_ok();
    let _ = pinned.send(placed);
    let at = if ok { work(state) } else { None };
    // Event requests to an ended IO thread fail at once
    // (`EventError::Closing`) instead of waiting. This cleanup runs under its
    // own unwind guard, so a panic here still ends in a `Failed` cell (RV-301).
    let cleaned = catch_unwind(AssertUnwindSafe(|| {
        let failed = clean(state);
        #[cfg(test)]
        if config.flags.inject.load(Ordering::Acquire) == 3 {
            panic!("injected IO cleanup panic");
        }
        failed
    }));
    if cleaned.is_err() {
        config.flags.worker_failed.store(true, Ordering::Release);
        config.flags.io_failed.store(true, Ordering::Release);
    }
    // The cell is written last: after it this thread can no longer change the
    // file verdict (RV-265·268).
    let failed = cleaned.unwrap_or(true);
    #[cfg(test)]
    config
        .flags
        .io_reached
        .fetch_or(1 << index, Ordering::AcqRel);
    #[cfg(test)]
    if (config.flags.skip_io_cell.load(Ordering::Acquire) >> index) & 1 == 1 {
        // Ends without its cell: the host's backup CAS.
        return;
    }
    #[cfg(test)]
    while (config.flags.hold_io_cell.load(Ordering::Acquire) >> index) & 1 == 1 {
        std::thread::sleep(Duration::from_millis(1));
    }
    #[cfg(not(test))]
    let _ = index;
    let value = match at {
        Some(at) if !failed => cell_value(config.origin, at),
        _ => CELL_FAILED,
    };
    let _ = cell.compare_exchange(CELL_PENDING, value, Ordering::AcqRel, Ordering::Acquire);
    #[cfg(test)]
    config
        .flags
        .io_published
        .fetch_or(1 << index, Ordering::AcqRel);
    #[cfg(test)]
    while config.flags.hold_io_exit.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A shutdown whose records ended and were synchronized, up to its last report.
struct Ending<'e, 'scope> {
    cells: &'e [AtomicU64],
    handles: &'e mut [Option<ScopedJoinHandle<'scope, ()>>],
    disk_thread: Option<&'e mut DiskThread<'scope>>,
    reply: Option<Sender<ShutdownProgress>>,
    incomplete_sent: bool,
    deadline: Instant,
}

/// Let the file threads publish their last files and the outputs end, and send
/// the reports: `Incomplete` at the deadline, `Closed` at the end.
fn finish_shutdown(
    ending: Ending<'_, '_>,
    config: &Config<'_>,
    network: &mut super::remote::Network,
    remote: &mut Remote,
    l1: crate::routing::ObserverCounts,
    report: &dyn Fn(Files, Option<super::remote::NetworkReportOf>) -> FacadeReport,
) {
    let Ending {
        cells,
        handles,
        mut disk_thread,
        reply,
        mut incomplete_sent,
        deadline,
    } = ending;
    #[cfg(test)]
    let mut deadline = deadline;
    // Core Closed: let IO threads publish their last segments and the
    // network thread finish its streams. The host keeps watching the
    // deadline meanwhile and never blocks on them (MS-013 §5.9).
    config.flags.finish.store(true, Ordering::Release);
    config.flags.stop.store(true, Ordering::Release);
    network.request_stop();
    let mut listener_stopping = false;
    loop {
        let now = Instant::now();
        #[cfg(test)]
        if config.flags.hold_host.load(Ordering::Acquire) {
            config.flags.host_held.store(true, Ordering::Release);
            while config.flags.hold_host.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        // IO threads: join the finished ones; a thread that ended
        // without writing its cell failed (host's backup CAS).
        for (handle, cell) in handles.iter_mut().zip(cells) {
            if handle.as_ref().is_some_and(|h| h.is_finished()) {
                if let Some(handle) = handle.take() {
                    let _ = handle.join();
                }
                let _backup = cell.compare_exchange(
                    CELL_PENDING,
                    CELL_FAILED,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                #[cfg(test)]
                if _backup.is_ok() {
                    let bit = 1
                        << cells
                            .iter()
                            .position(|c| std::ptr::eq(c, cell))
                            .unwrap_or(0);
                    config.flags.io_backup.fetch_or(bit, Ordering::AcqRel);
                }
            }
        }
        // The disk thread ends after the last IO thread, which may
        // still hand it a file.
        let files_reclaimed = handles.iter().all(Option::is_none)
            && disk_thread
                .as_deref_mut()
                .is_none_or(DiskThread::poll_stopped);
        #[cfg(test)]
        if let Some(at) = expire_for_test(config.flags, deadline) {
            deadline = at;
        }
        let past = now >= deadline;
        if past {
            // The deadline path: stop waiting for ACKs and settle.
            network.cancel();
        }
        if network.poll(l1, past) {
            // Failed while finishing (RV-299): the report says so.
            config.flags.network_failed.store(true, Ordering::Release);
        }
        #[cfg(all(test, feature = "remote"))]
        {
            let (tries, sealed) = network.seal_state_for_test();
            config
                .flags
                .network_seal_tries
                .store(tries, Ordering::Release);
            config.flags.network_sealed.store(sealed, Ordering::Release);
        }
        if network.done() && !listener_stopping {
            remote.request_stop();
            listener_stopping = true;
        }
        let listener_done = listener_stopping && remote.poll_stopped();
        let state = files(cells, deadline, config.origin);
        if state.published && files_reclaimed && network.done() && listener_done {
            let net = network.report(config.flags, true);
            let report = report(state, net);
            if let Some(reply) = reply {
                let _ = reply.send(ShutdownProgress::Closed(report));
            }
            break;
        }
        #[cfg(test)]
        if past && !incomplete_sent && config.flags.hold_report.load(Ordering::Acquire) {
            // Reports nothing, as an unresponsive host would.
            incomplete_sent = true;
        }
        if past && !incomplete_sent {
            incomplete_sent = true;
            // Copying ended: a sealed hub's counts are final here.
            let net = network.report(config.flags, true);
            let report = report(state, net);
            if let Some(reply) = &reply {
                let _ = reply.send(ShutdownProgress::Incomplete(report));
            }
        }
        std::thread::sleep(config.tuning.idle_wait);
    }
}

/// IO thread publication cell values (MS-013 §5.9 2): pending, failed, or
/// published at `value - CELL_AT` nanoseconds after the logger's origin.
const CELL_PENDING: u64 = 0;
const CELL_FAILED: u64 = 1;
const CELL_AT: u64 = 2;

fn cell_value(origin: Instant, at: Instant) -> u64 {
    ns(origin, at).saturating_add(CELL_AT)
}

/// Test-only (TASK-052 S2-T): the deadline a test set, if earlier.
#[cfg(test)]
fn expire_for_test(flags: &super::health::Shared, deadline: Instant) -> Option<Instant> {
    let at = (*flags.expire_at.lock().ok()?)?;
    (at < deadline).then_some(at)
}

/// The file side of a report, read straight from the cells.
#[derive(Clone, Copy)]
pub(crate) struct Files {
    published: bool,
    /// A cell is `Failed`: the file side failed, whatever else is pending.
    failed: bool,
    closed_at: Option<Instant>,
    late: Option<bool>,
}

/// Combine the cells: any `Failed` settles failure (late unknown), any
/// `Pending` leaves it open, all `Published` give the latest time. Without
/// a file output nothing is to be published.
fn files(cells: &[AtomicU64], deadline: Instant, origin: Instant) -> Files {
    let values: Vec<u64> = cells.iter().map(|c| c.load(Ordering::Acquire)).collect();
    let published = values.iter().all(|&v| v != CELL_PENDING);
    let failed = values.contains(&CELL_FAILED);
    if failed || !published {
        return Files {
            published,
            failed,
            closed_at: None,
            late: None,
        };
    }
    let last = values
        .iter()
        .map(|v| origin + Duration::from_nanos(v - CELL_AT))
        .max();
    Files {
        published,
        failed: false,
        closed_at: last,
        late: Some(last.is_some_and(|at| at > deadline)),
    }
}

/// Telemetry samples are retained at one-second resolution.
const SAMPLE_PERIOD: Duration = Duration::from_secs(1);
/// How long records can carry the old time after the wall clock was set or the
/// machine was suspended.
const WALL_CHECK_PERIOD: Duration = Duration::from_millis(100);

#[cfg_attr(not(feature = "remote"), allow(unused_variables))]
fn facade_report(
    core: ShutdownReport,
    unconfirmed: impl FnOnce(bool) -> Vec<ProducerRange>,
    mailboxes: &[rtrb::Consumer<Owned>],
    config: &Config<'_>,
    files: Files,
    network: Option<super::remote::NetworkReportOf>,
) -> FacadeReport {
    let mut report = FacadeReport::new(
        core,
        writers_outstanding(mailboxes),
        config.flags.worker_failed.load(Ordering::Acquire),
        // A `Failed` cell is an IO failure even when the host's backup CAS
        // wrote it (the thread ended without its cell): settled (RV-301).
        config.flags.io_failed.load(Ordering::Acquire) || files.failed,
        files.closed_at,
        files.late,
        files.published,
    );
    #[cfg(feature = "remote")]
    {
        report.network = network;
        report.tap = config.flags.tap_report(files.published);
    }
    if !report.is_success() {
        // By what this report says: a failure can be published at any time.
        report.unconfirmed = unconfirmed(report.io_failed);
    }
    report
}

/// Raw originals of one writer inside one output's batch.
#[derive(Clone, Copy)]
pub(crate) struct RawHold {
    held: usize,
    /// The batch is written once it holds this many.
    limit: usize,
}

/// One [`RawHold`] per writer, or none when no writer has a raw pool. A held
/// batch keeps the raw slots of its records, so the batches of all `outputs`
/// together keep at most half of any writer's pool while they wait.
/// The direct path counts here what waits in the rings.
fn raw_holds(producers: &[crate::config::ProducerQuota], outputs: usize) -> Box<[RawHold]> {
    if producers.iter().all(|p| p.raw.is_none()) {
        return Box::default();
    }
    producers
        .iter()
        .map(|p| RawHold {
            held: 0,
            limit: (p.raw.as_ref().map_or(0, |raw| raw.slots) / 2 / outputs.max(1)).max(1),
        })
        .collect()
}

fn failure(error: &RetentionError) -> FailureReason {
    match error {
        RetentionError::Io(_)
        | RetentionError::Poisoned
        | RetentionError::Storage(StorageError::Io(_) | StorageError::Poisoned) => {
            FailureReason::IoFailure
        }
        _ => FailureReason::AdapterFailure,
    }
}

/// Reason the unconfirmed tail of a failed batch is reported with: a prefix
/// flush that hit the file itself turns any failure into an IO failure.
pub(crate) fn tail_reason(write: FailureReason, flush: Option<&RetentionError>) -> FailureReason {
    match flush {
        Some(error) if failure(error) == FailureReason::IoFailure => FailureReason::IoFailure,
        _ => write,
    }
}
