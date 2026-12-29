//! General-path worker status (API §18.5). Values the worker has not
//! observed stay `None`/`Unavailable`; nothing unmeasured is reported as zero.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use crate::telemetry::{Observation, Sample, Unavailable};

/// Overall state, most severe first.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum HealthState {
    /// Every output is writing and synchronizing on schedule.
    Running,
    /// Recording continues but some records were lost or durability is late.
    Degraded(Degradation),
    /// Required recording cannot succeed any more; shut down and inspect.
    Failed(Failure),
}

/// Why a running logger is degraded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Degradation {
    /// An output rejected records without an IO fault (for example a full
    /// continuous retention). `OutputHealth::failed_records` counts them.
    RecordsFailed,
    /// An output has not completed a periodic sync for longer than
    /// `4 × sync_every + 1 s`. Records since its last sync are not durable yet.
    SyncOverdue,
    /// The network output lost records on its own: its thread failed (only
    /// that output stopped) or its loss file could not be written.
    /// `Health::network` has the counts. File outputs are unaffected.
    OutputLosing,
}

/// What a record a [`Writer`](super::Writer) accepted can survive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Durability {
    /// File outputs synchronize every `sync_every`; a record is durable after
    /// the next sync.
    File {
        /// The periodic sync interval.
        sync_every: Duration,
    },
    /// No file output: records live only in memory and on the network.
    None,
}

/// How records get from the writers to the files, decided once at the start.
/// What is stored and how losses are counted do not depend on it; the CPU time
/// per record and the memory do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum WritePath {
    /// The file thread writes records straight from the writers' queues. Taken
    /// by a logger with file outputs only: no network output, no `remote()`,
    /// and with several files no more than the default one of
    /// [`Budget::io_threads`]. Takes less CPU time than `Dispatched`, and less
    /// memory unless there are very many channels and few slots
    /// ([`PlanWarning::DirectMemory`]).
    ///
    /// [`Budget::io_threads`]: super::Budget::io_threads
    /// [`PlanWarning::DirectMemory`]: super::PlanWarning::DirectMemory
    Direct,
    /// A dispatcher copies records to the queue of each output.
    Dispatched,
}
impl WritePath {
    pub(crate) fn of(direct: bool) -> Self {
        if direct {
            Self::Direct
        } else {
            Self::Dispatched
        }
    }
}

/// Why required recording stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Failure {
    /// A worker thread panicked or stopped; admission is closed (`Closing`).
    WorkerFailed,
    /// An output's write, sync or publication failed and that output stopped.
    /// Every later record fails on it because every output is required.
    IoPoisoned,
}

/// One file output, in `file_output` declaration order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct OutputHealth {
    /// Time since this output's last successful periodic or final sync;
    /// `None` until the first one succeeds.
    pub since_sync: Option<Duration>,
    /// Records that reached this output but were reported Failed.
    pub failed_records: u64,
    /// The output stopped after an IO fault.
    pub failed: bool,
}

/// Point-in-time status from [`Logger::health`](super::Logger::health).
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Health {
    /// Overall state.
    pub state: HealthState,
    /// Per-output detail.
    pub outputs: Vec<OutputHealth>,
    /// Worker CPU placement: `None` when no CPU list was requested,
    /// `Some(false)` when an `Optional` placement could not be applied.
    pub affinity: Option<bool>,
    /// Latest one-second capture sample; `None` unless enabled with
    /// `LoggerBuilder::telemetry`. Older than two seconds is `Stale`.
    pub telemetry: Option<Observation<Sample>>,
    /// Tracing/`log` events dropped by the tracing connection; `None` unless
    /// declared with `LoggerBuilder::tracing`.
    pub tracing_dropped: Option<u64>,
    /// File outputs' durability, or `None` for a network-only logger.
    pub durability: Durability,
    /// How records get from the writers to the file.
    pub write_path: WritePath,
    /// Whether open files are synchronized ahead: `None` when not asked for with
    /// `Budget::sync_ahead` (a `ring` output does it on Linux all the same),
    /// `Some(false)` when it was but is not possible here.
    pub sync_ahead: Option<bool>,
    /// The network output's loss accounting; `None` without
    /// `LoggerBuilder::network_output` (including `remote()` alone).
    #[cfg(feature = "remote")]
    pub network: Option<super::NetworkHealth>,
    /// The legacy `remote()` tap's copy accounting so far (never
    /// `finalized`); `None` without a tap. Read without a lock, like
    /// [`network`](Self::network): the writers never wait for this call.
    #[cfg(feature = "remote")]
    pub tap: Option<super::TapReport>,
}

/// Where `Health.network` reads its counters (no lock of the writers).
#[cfg(feature = "remote")]
pub(crate) struct NetworkSource {
    pub(crate) stats: crate::routing::ObserverStats,
    pub(crate) hub: crate::adapters::remote::RemoteHub,
}

/// Affinity result codes in [`Shared::affinity`].
pub(crate) const AFFINITY_NONE: u8 = 0;
pub(crate) const AFFINITY_APPLIED: u8 = 1;
pub(crate) const AFFINITY_FAILED: u8 = 2;

const NEVER: u64 = u64::MAX;

/// Status one IO thread publishes for one output.
pub(crate) struct OutputStatus {
    synced_ns: AtomicU64,
    failed_records: AtomicU64,
    failed: AtomicBool,
}

impl OutputStatus {
    fn new() -> Self {
        Self {
            synced_ns: AtomicU64::new(NEVER),
            failed_records: AtomicU64::new(0),
            failed: AtomicBool::new(false),
        }
    }
    pub(crate) fn synced(&self, at_ns: u64) {
        self.synced_ns.store(at_ns, Ordering::Release);
    }
    pub(crate) fn records_failed(&self, count: usize) {
        if count > 0 {
            self.failed_records
                .fetch_add(count as u64, Ordering::AcqRel);
        }
    }
    pub(crate) fn fail(&self) {
        self.failed.store(true, Ordering::Release);
    }
    /// This output had an IO fault (its IO thread's cell then fails).
    pub(crate) fn is_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

/// State shared by the host, IO threads and the `Logger` handle.
pub(crate) struct Shared {
    pub(crate) worker_failed: AtomicBool,
    pub(crate) io_failed: AtomicBool,
    /// Shutdown began: IO threads stop holding batches for more records.
    pub(crate) closing: AtomicBool,
    pub(crate) stop: AtomicBool,
    pub(crate) finish: AtomicBool,
    pub(crate) outputs: Box<[OutputStatus]>,
    pub(crate) affinity: AtomicU8,
    /// Latest telemetry sample; present only when telemetry is enabled.
    pub(crate) telemetry: Option<Mutex<Option<Sample>>>,
    /// The network output's counter sources, set when its thread starts.
    #[cfg(feature = "remote")]
    pub(crate) network: std::sync::OnceLock<NetworkSource>,
    /// Test-only: the listener's hub (`remote()` tap or network output).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) listener_hub: std::sync::OnceLock<crate::adapters::remote::RemoteHub>,
    /// The network output thread failed; only that output stopped.
    pub(crate) network_failed: AtomicBool,
    /// The network output's transmit switch (API §25.4).
    #[cfg(feature = "remote")]
    pub(crate) switch: std::sync::OnceLock<super::switch::Switch>,
    /// The loss file's counters, set when its writer starts.
    #[cfg(feature = "remote")]
    pub(crate) loss: std::sync::OnceLock<std::sync::Arc<super::loss_file::Stats>>,
    /// The legacy tap's copy totals, set when the host starts.
    #[cfg(feature = "remote")]
    pub(crate) tap: std::sync::OnceLock<std::sync::Arc<crate::adapters::remote::ledger::TapTally>>,
    /// Last consistent tap read (see [`tap_report`](Self::tap_report)).
    #[cfg(feature = "remote")]
    tap_last: Mutex<crate::adapters::remote::ledger::TapCounts>,
    /// Last consistent L1 snapshot a `Health` reader saw.
    #[cfg(feature = "remote")]
    network_last: Mutex<crate::routing::ObserverCounts>,
    /// File outputs' sync interval.
    sync_every: Duration,
    write_path: WritePath,
    sync_ahead: Option<bool>,
    /// Test-only fault injection: 1 panics the host, 2 panics an IO thread,
    /// 3 panics its cleanup, 4 fails its start.
    #[cfg(test)]
    pub(crate) inject: AtomicU8,
    /// Test-only holds (MS-013 §5.9 deterministic hooks): an IO thread
    /// before writing its cell, an IO thread after it, the host after core
    /// Closed.
    #[cfg(test)]
    pub(crate) hold_io_finish: AtomicBool,
    /// Bit `i` holds IO thread `i` before its cell.
    #[cfg(test)]
    pub(crate) hold_io_cell: AtomicU64,
    /// Test-only: IO threads (bit per thread) that end without writing
    /// their cell, leaving it to the host's backup CAS (RV-301).
    #[cfg(test)]
    pub(crate) skip_io_cell: AtomicU64,
    /// Target ID whose final `finish` is made to fail (0: none).
    #[cfg(test)]
    pub(crate) fail_finish: AtomicU64,
    #[cfg(test)]
    pub(crate) hold_io_exit: AtomicBool,
    #[cfg(test)]
    pub(crate) hold_host: AtomicBool,
    /// Test-only holds of the disk thread.
    #[cfg(test)]
    pub(crate) disk_thread: std::sync::Arc<super::disk::TestHooks>,
    /// Test-only holds and faults at the output files.
    #[cfg(test)]
    pub(crate) disk: std::sync::Arc<super::disk::DiskHooks>,
    /// Test-only: the network thread does not end after its work.
    #[cfg(all(test, feature = "remote"))]
    pub(crate) hold_network_exit: std::sync::Arc<AtomicBool>,
    /// Test-only holds of the loss file writer.
    #[cfg(all(test, feature = "remote"))]
    pub(crate) loss_hooks: std::sync::Arc<super::loss_file::TestHooks>,
    /// Test-only: the network thread panics at its next ring item.
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_fault: std::sync::Arc<AtomicBool>,
    /// Test-only: the host's wakes of the network thread (K11, RV-368).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_wakes: AtomicU64,
    /// Test-only: the network thread's fallback wait is effectively
    /// endless while set, so only a host wake can deliver an item (TASK-056
    /// S2: proves the wake by what happened, not by how fast).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_no_fallback: std::sync::Arc<AtomicBool>,
    /// Test-only: set while the network thread is in (or about to enter) its
    /// idle park after it found the ring empty, cleared when it returns
    /// (REV-100 RV-405: a test logs only once the thread is parked).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_parked: std::sync::Arc<AtomicBool>,
    /// Test-only shutdown deadline (TASK-052 S2-T): the host moves its
    /// deadline, and the core's, to `min(deadline, this)` on each turn, so a
    /// test decides when the deadline comes instead of racing the clock.
    #[cfg(test)]
    pub(crate) expire_at: Mutex<Option<std::time::Instant>>,
    /// Test-only: the host sends no deadline report while set.
    #[cfg(test)]
    pub(crate) hold_report: AtomicBool,
    /// Test-only readiness bits per IO thread: reached its cell point
    /// (`finish` returned, or ending without a cell), wrote its cell, and
    /// the host's backup CAS failed its cell.
    #[cfg(test)]
    pub(crate) io_reached: AtomicU64,
    #[cfg(test)]
    pub(crate) io_published: AtomicU64,
    #[cfg(test)]
    pub(crate) io_backup: AtomicU64,
    /// Test-only: the host saw the core Closed.
    #[cfg(test)]
    pub(crate) core_closed: AtomicBool,
    /// Test-only: the network thread finished its work and is at its exit
    /// (where `hold_network_exit` holds it).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_at_exit: std::sync::Arc<AtomicBool>,
    /// Test-only: the network thread emptied the ring after the stop
    /// request and waits for ACKs (the shutdown drain, REV-095 RV-379).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_draining: std::sync::Arc<AtomicBool>,
    /// Test-only: the host's attempts to seal the network hub, and whether
    /// it is sealed (REV-094 RV-376).
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_seal_tries: AtomicU64,
    #[cfg(all(test, feature = "remote"))]
    pub(crate) network_sealed: AtomicBool,
    /// Test-only: where the direct path's writing thread waits in its next
    /// batch: 1 before its records count as ended, 2 before they leave the
    /// ring. `paused` is the place it is at. 3 and 4 panic at 1 and 2. 5 is
    /// after a batch that no synchronization asked for.
    #[cfg(test)]
    pub(crate) pause: AtomicU8,
    #[cfg(test)]
    pub(crate) paused: AtomicU8,
    /// Test-only: the host is stopped at `hold_host` (REV-094 RV-375).
    #[cfg(test)]
    pub(crate) host_held: AtomicBool,
    /// Test-only: the receiver injected at the report receive (REV-094
    /// RV-374).
    #[cfg(test)]
    pub(crate) report_receive: std::sync::Arc<super::ReceiveProbe>,
}

impl Shared {
    pub(crate) fn new(
        outputs: usize,
        telemetry: bool,
        sync_every: Duration,
        write_path: WritePath,
        sync_ahead: Option<bool>,
    ) -> Self {
        Self {
            worker_failed: AtomicBool::new(false),
            io_failed: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            finish: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            outputs: (0..outputs).map(|_| OutputStatus::new()).collect(),
            affinity: AtomicU8::new(AFFINITY_NONE),
            telemetry: telemetry.then(|| crate::sync::warm_mutex(None)),
            #[cfg(feature = "remote")]
            network: std::sync::OnceLock::new(),
            #[cfg(all(test, feature = "remote"))]
            listener_hub: std::sync::OnceLock::new(),
            network_failed: AtomicBool::new(false),
            #[cfg(feature = "remote")]
            switch: std::sync::OnceLock::new(),
            #[cfg(feature = "remote")]
            loss: std::sync::OnceLock::new(),
            #[cfg(feature = "remote")]
            tap: std::sync::OnceLock::new(),
            #[cfg(feature = "remote")]
            tap_last: crate::sync::warm_mutex(Default::default()),
            #[cfg(feature = "remote")]
            network_last: crate::sync::warm_mutex(Default::default()),
            sync_every,
            write_path,
            sync_ahead,
            #[cfg(test)]
            inject: AtomicU8::new(0),
            #[cfg(test)]
            hold_io_finish: AtomicBool::new(false),
            #[cfg(test)]
            hold_io_cell: AtomicU64::new(0),
            #[cfg(test)]
            skip_io_cell: AtomicU64::new(0),
            #[cfg(test)]
            fail_finish: AtomicU64::new(0),
            #[cfg(test)]
            hold_io_exit: AtomicBool::new(false),
            #[cfg(test)]
            hold_host: AtomicBool::new(false),
            #[cfg(test)]
            disk_thread: std::sync::Arc::default(),
            #[cfg(test)]
            disk: std::sync::Arc::default(),
            #[cfg(all(test, feature = "remote"))]
            hold_network_exit: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(all(test, feature = "remote"))]
            loss_hooks: std::sync::Arc::default(),
            #[cfg(all(test, feature = "remote"))]
            network_fault: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(all(test, feature = "remote"))]
            network_wakes: AtomicU64::new(0),
            #[cfg(all(test, feature = "remote"))]
            network_no_fallback: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(all(test, feature = "remote"))]
            network_parked: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(test)]
            expire_at: Mutex::new(None),
            #[cfg(test)]
            hold_report: AtomicBool::new(false),
            #[cfg(test)]
            io_reached: AtomicU64::new(0),
            #[cfg(test)]
            io_published: AtomicU64::new(0),
            #[cfg(test)]
            io_backup: AtomicU64::new(0),
            #[cfg(test)]
            core_closed: AtomicBool::new(false),
            #[cfg(all(test, feature = "remote"))]
            network_at_exit: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(all(test, feature = "remote"))]
            network_draining: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(all(test, feature = "remote"))]
            network_seal_tries: AtomicU64::new(0),
            #[cfg(all(test, feature = "remote"))]
            network_sealed: AtomicBool::new(false),
            #[cfg(test)]
            pause: AtomicU8::new(0),
            #[cfg(test)]
            paused: AtomicU8::new(0),
            #[cfg(test)]
            host_held: AtomicBool::new(false),
            #[cfg(test)]
            report_receive: std::sync::Arc::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn pause_at(&self, place: u8) {
        if self.pause.load(Ordering::Acquire) == 2 + place {
            panic!("injected panic in a batch");
        }
        while self.pause.load(Ordering::Acquire) == place {
            self.paused.store(place, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
        self.paused.store(0, Ordering::Release);
    }

    /// Record a worker placement result observed outside the host (remote thread).
    #[cfg(feature = "remote")]
    pub(crate) fn placed(&self, placed: Option<bool>) {
        match placed {
            Some(true) => {
                let _ = self.affinity.compare_exchange(
                    AFFINITY_NONE,
                    AFFINITY_APPLIED,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
            }
            Some(false) => self.affinity.store(AFFINITY_FAILED, Ordering::Release),
            None => {}
        }
    }

    /// Keep the loss file's counters for `Health`.
    #[cfg(feature = "remote")]
    pub(crate) fn loss_file(&self, stats: std::sync::Arc<super::loss_file::Stats>) {
        let _ = self.loss.set(stats);
    }

    /// The output itself or its loss file is losing (`OutputLosing`).
    fn output_losing(&self) -> bool {
        #[cfg(feature = "remote")]
        if self
            .loss
            .get()
            .is_some_and(|l| l.failed.load(Ordering::Acquire))
        {
            return true;
        }
        self.network_failed.load(Ordering::Acquire)
    }

    /// Keep the network output's L1 counters and hub for `Health`.
    #[cfg(feature = "remote")]
    pub(crate) fn network(
        &self,
        stats: crate::routing::ObserverStats,
        hub: crate::adapters::remote::RemoteHub,
    ) {
        let _ = self.network.set(NetworkSource { stats, hub });
    }

    /// Evaluate at session-monotonic `now_ns`; `overdue` is the sync lateness bound.
    pub(crate) fn health(&self, now_ns: u64, overdue: Duration) -> Health {
        let overdue = u64::try_from(overdue.as_nanos()).unwrap_or(u64::MAX);
        let mut late = false;
        let outputs: Vec<OutputHealth> = self
            .outputs
            .iter()
            .map(|o| {
                let synced = o.synced_ns.load(Ordering::Acquire);
                // Before the first sync, lateness counts from session start.
                let since = now_ns.saturating_sub(if synced == NEVER { 0 } else { synced });
                late |= since > overdue;
                OutputHealth {
                    since_sync: (synced != NEVER).then(|| Duration::from_nanos(since)),
                    failed_records: o.failed_records.load(Ordering::Acquire),
                    failed: o.failed.load(Ordering::Acquire),
                }
            })
            .collect();
        let state = if self.worker_failed.load(Ordering::Acquire) {
            HealthState::Failed(Failure::WorkerFailed)
        } else if outputs.iter().any(|o| o.failed) {
            HealthState::Failed(Failure::IoPoisoned)
        } else if outputs.iter().any(|o| o.failed_records > 0) {
            HealthState::Degraded(Degradation::RecordsFailed)
        } else if self.output_losing() {
            HealthState::Degraded(Degradation::OutputLosing)
        } else if late {
            HealthState::Degraded(Degradation::SyncOverdue)
        } else {
            HealthState::Running
        };
        let telemetry = self.telemetry.as_ref().map(|latest| {
            let Ok(latest) = latest.lock() else {
                return Observation::Unavailable(Unavailable::HistoryUnavailable);
            };
            match *latest {
                Some(s) if now_ns.saturating_sub(s.at_ns) > 2_000_000_000 => Observation::Stale(s),
                Some(s) => Observation::Observed(s),
                None => Observation::Unavailable(Unavailable::IncompleteWindow),
            }
        });
        Health {
            state,
            outputs,
            affinity: match self.affinity.load(Ordering::Acquire) {
                AFFINITY_APPLIED => Some(true),
                AFFINITY_FAILED => Some(false),
                _ => None,
            },
            telemetry,
            tracing_dropped: None,
            durability: if self.outputs.is_empty() {
                Durability::None
            } else {
                Durability::File {
                    sync_every: self.sync_every,
                }
            },
            write_path: self.write_path,
            sync_ahead: self.sync_ahead,
            #[cfg(feature = "remote")]
            network: self.network_health(),
            #[cfg(feature = "remote")]
            tap: self.tap_report(false),
        }
    }

    /// The legacy tap's copy accounting; `None` without a tap. `settled`:
    /// every IO thread published, so once the hub ended its streams the
    /// counts are final.
    #[cfg(feature = "remote")]
    pub(crate) fn tap_report(&self, settled: bool) -> Option<super::TapReport> {
        // A read the writer kept overlapping keeps the last consistent one.
        let c = {
            let mut last = self.tap_last.lock().ok()?;
            if let Some(now) = self.tap.get()?.snapshot() {
                *last = now;
            }
            *last
        };
        Some(super::TapReport {
            offered: c.offered,
            acked: c.acked,
            gap: c.gap,
            cut: c.cut,
            unacked: c.unacked,
            finalized: settled && c.ended,
        })
    }

    /// L2/L3 first, then L1, so the ring's `copied` covers what L2 counted.
    #[cfg(feature = "remote")]
    pub(crate) fn network_health(&self) -> Option<super::NetworkHealth> {
        let source = self.network.get()?;
        let hub = source.hub.counts();
        let observed = source.stats.snapshot();
        let last = match (&observed, self.network_last.lock()) {
            (Some(now), Ok(mut last)) => {
                *last = *now;
                *now
            }
            (None, Ok(last)) => *last,
            (_, Err(_)) => Default::default(),
        };
        let mut health = super::network::health(
            hub,
            observed,
            last,
            self.network_failed.load(Ordering::Acquire),
        );
        if let Some(loss) = self.loss.get() {
            health.loss_file_coarsened = Some(loss.coarsened.load(Ordering::Relaxed));
            health.loss_file_dropped = Some(loss.dropped.load(Ordering::Relaxed));
        }
        Some(health)
    }
}
