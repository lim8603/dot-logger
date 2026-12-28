//! Default worker: one management host thread plus file IO threads
//! (ADR-012 §4–5). Every core borrow lives on these threads' stacks; the RT
//! side only holds `Writer`s, so the existing scoped contracts are unchanged.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::thread::{JoinHandle, ScopedJoinHandle};
use std::time::{Duration, Instant};

use crate::capture::{CaptureCore, ReadState};
use crate::completion::{Boundary, CompletionError, FailureReason, ProducerRange, Update};
use crate::config::ValidatedConfig;
use crate::control::{
    ControlConfig, ControlOwner, ShutdownPlan, ShutdownPoll, ShutdownReport, SyncResult, SyncToken,
    SyncWork,
};
use crate::diagnostics::available_bytes;
use crate::platform::Requirement;
use crate::routing::{Delivery, Router, RoutingConfig, TargetConsumer};
use crate::storage::{
    FileStore, RetentionBatchError, RetentionConfig, RetentionError, SegmentLog, StorageChannel,
    StorageError, WriterBudget, WriterConfig,
};

use super::affinity::pin_current;
use super::budget::{self, STACK_BYTES, Tuning};
use super::deleter::{DeletionThread, Deletions, OutputStore};
use super::event::{EventWork, Marks};
use super::health::{AFFINITY_APPLIED, AFFINITY_FAILED, AFFINITY_NONE, OutputStatus, Shared};
use super::remote::{Remote, Tap};
use super::writer::Owned;
use super::{ConfigError, FacadeReport, Held, StartError};
use crate::control::config_update::{ChannelPatch, ConfigPatch, ConfigUpdateError, ConfigUpdates};

pub(super) mod direct;

type Probe = Box<dyn FnMut() -> std::io::Result<u64> + Send>;
type Log = SegmentLog<OutputStore<Probe>>;

/// Management command from the `Logger` handle.
pub(crate) enum Command {
    Shutdown {
        deadline: Instant,
        reply: Sender<Progress>,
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

/// Shutdown progress sent back to the waiting handle.
pub(crate) enum Progress {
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
    /// The host's own command channel, for a file written straight from the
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
                return direct::run(&core, &mut reads, &mut mailboxes, &config, links, wake);
            }
            run(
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
    deletions: Option<&Deletions>,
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
            let store = OutputStore::new(store, retention, deletions);
            #[cfg(test)]
            let store = {
                let mut store = store;
                store.disk = Some(Arc::clone(&config.flags.disk));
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

fn run(
    core: &CaptureCore,
    reads: &mut [ReadState],
    mailboxes: &mut [rtrb::Consumer<Owned>],
    routing: RoutingConfig,
    config: &Config<'_>,
    marks: Vec<Option<Marks>>,
    links: Links<'_>,
) -> Result<(), StartError> {
    let Links {
        commands,
        ready,
        remote,
        held,
    } = links;
    let consumers = reads
        .iter_mut()
        .enumerate()
        .map(|(id, read)| core.consumer(id, read))
        .collect();
    let control = ControlOwner::new(config.plan, core.control(), config.control, config.origin)?;
    let mut router = Router::new(config.plan, consumers, routing)?;
    // The network output's thread drains the copy ring into the hub.
    let largest = config
        .plan
        .config()
        .producers
        .iter()
        .map(|p| {
            p.small
                .slot_bytes
                .max(p.raw.as_ref().map_or(0, |r| r.slot_bytes))
        })
        .max()
        .unwrap_or(0)
        // A switch marker's boundary: one `u64` per producer.
        .max(config.plan.config().producers.len() * size_of::<u64>());
    let mut network =
        remote.network(router.take_observer(), largest, config.flags, config.origin)?;
    // Before the logger is ready: `Health::tap` and the reports read it.
    #[cfg(feature = "remote")]
    if let Some(tally) = remote.tap_tally() {
        let _ = config.flags.tap.set(tally);
    }
    // A failed network output is sealed once its ledger is free (RV-270).
    let mut sealing = false;
    let mut deletions = config
        .retention
        .iter()
        .any(RetentionConfig::deletes)
        .then(Deletions::new);
    let (mut logs, directories) = open_logs(
        |target| Ok(router.writer_budget(target)?),
        config,
        deletions.as_ref().map(|(files, _)| files),
    )?;
    let completion = core.completion().ok_or(StartError::InvalidBudget)?;
    let producers = core.producers();
    let telemetry = core.telemetry();
    let result = router.scope(|mut dispatcher, outputs| {
        let mut targets: Vec<IoTarget<'_, '_>> = outputs
            .into_iter()
            .zip(logs.iter_mut())
            .zip(marks)
            .enumerate()
            .map(|(index, ((consumer, log), marks))| IoTarget {
                id: index as u32 + 1,
                status: &config.flags.outputs[index],
                // Subscribers see what the first output wrote, once per record.
                tap: if index == 0 { remote.tap() } else { None },
                consumer,
                log,
                marks,
                batch: Vec::with_capacity(config.tuning.batch_records),
                held_since: None,
                raw: raw_holds(&config.plan.config().producers, config.flags.outputs.len()),
                raw_full: false,
            })
            .collect();
        let count = targets.len();
        // A network-only logger has no file target and no IO thread.
        let threads = config.tuning.io_threads.min(count);
        let per_thread = count.div_ceil(threads.max(1)).max(1);
        // One publication cell per IO thread (MS-013 §5.9 2): its last act.
        let cells: Vec<AtomicU64> = (0..targets.chunks(per_thread).count())
            .map(|_| AtomicU64::new(CELL_PENDING))
            .collect();
        std::thread::scope(|scope| -> Result<(), StartError> {
            let stop = StopOnExit(config.flags);
            // Before the IO threads: any later failure leaves this scope, which
            // stops the thread by dropping it.
            let mut deletion = match deletions.take() {
                Some((files, work)) => Some(
                    DeletionThread::spawn(
                        scope,
                        files,
                        work,
                        #[cfg(test)]
                        Arc::clone(&config.flags.deletion),
                    )
                    .map_err(StartError::Io)?,
                ),
                None => None,
            };
            let mut senders = Vec::with_capacity(threads);
            let mut handles = Vec::with_capacity(threads);
            let (pinned, placed) = mpsc::sync_channel(threads);
            for (index, (chunk, cell)) in targets.chunks_mut(per_thread).zip(&cells).enumerate() {
                let (send, receive) = mpsc::channel::<SyncWork<'_, '_>>();
                senders.push(send);
                let pinned = pinned.clone();
                let handle = std::thread::Builder::new()
                    .name("dot-logger-io".into())
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, move || {
                        file_thread(
                            index,
                            cell,
                            config,
                            pinned,
                            chunk,
                            |chunk| io_main(chunk, &receive, config),
                            |chunk| {
                                for target in chunk.iter_mut() {
                                    target.marks = None;
                                }
                                chunk.iter().any(|t| t.status.is_failed())
                            },
                        );
                    })
                    .map_err(StartError::Io)?;
                handles.push(Some(handle));
            }
            drop(pinned);
            for _ in 0..senders.len() {
                placed.recv().map_err(|_| StartError::WorkerFailed)??;
            }
            if let Some(ready) = ready.take() {
                let _ = ready.send(Ok(directories.clone()));
            }
            let send = |target: u32, work| {
                let index = (target as usize - 1) / per_thread;
                // A dead IO thread drops the work, which records Unknown.
                let _ = senders[index].send(work);
            };
            let mut host = Host {
                control: &control,
                targets: (1..=count as u32).collect(),
                ranges: vec![ProducerRange::default(); producers],
                cutoffs: vec![ProducerRange::default(); producers],
                ordinary: None,
                last_sync: Instant::now(),
                tuning: config.tuning,
            };
            let mut events = vec![None; budget::HOST_EVENTS];
            let mut shutdown: Option<ShutdownState> = None;
            let mut sampled: Option<Instant> = None;
            let mut wall_checked = config.origin;
            // Keep management waiting state bounded independently of caller count.
            let mut configuring: Option<Configure> = None;
            let closed = loop {
                let now = Instant::now();
                #[cfg(test)]
                if config.flags.inject.load(Ordering::Acquire) == 1 {
                    panic!("injected host panic");
                }
                if now.saturating_duration_since(wall_checked) >= WALL_CHECK_PERIOD {
                    core.wall().check(config.origin);
                    wall_checked = now;
                }
                if let (Some(telemetry), Some(latest)) = (telemetry, &config.flags.telemetry) {
                    if sampled.is_none_or(|t| now.saturating_duration_since(t) >= SAMPLE_PERIOD) {
                        // TimeOrder cannot occur at this period; a poisoned
                        // history leaves the last value to age into Stale.
                        if let Ok(sample) =
                            telemetry.sample(ns(config.origin, now), Some(completion))
                        {
                            if let Ok(mut latest) = latest.lock() {
                                *latest = Some(sample);
                            }
                        }
                        sampled = Some(now);
                    }
                }
                // Observe an IO failure before remote configuration can publish.
                if config.flags.worker_failed.load(Ordering::Acquire) {
                    core.control().close();
                }
                remote.serve(
                    telemetry,
                    core.config_updates(),
                    &mut || acknowledge(core, held, mailboxes),
                    ns(config.origin, now),
                );
                let published = dispatcher.observer_published();
                let turn = dispatcher.turn(now, &mut events)?;
                if let Some(fault) = turn.fault {
                    return Err(StartError::Routing(fault));
                }
                network.sample_loss(now, || dispatcher.observer_counts());
                if !sealing && network.failed() {
                    // Only that output stops: later copies are output_failed.
                    dispatcher.set_observer_failed();
                    config.flags.network_failed.store(true, Ordering::Release);
                    sealing = true;
                }
                if sealing {
                    let copied = dispatcher.observer_counts().map(|c| c.copied);
                    sealing = !network.seal(copied.unwrap_or_default());
                }
                control.poll(now)?;
                if config.flags.worker_failed.load(Ordering::Acquire) {
                    // An IO thread failed: stop admitting records it cannot write.
                    core.control().close();
                }
                host.ordinary_sync(&mut dispatcher, completion, shutdown.is_none(), now, &send)?;
                if shutdown.is_none() {
                    let command = match commands.try_recv() {
                        Ok(Command::Shutdown { deadline, reply }) => Some((deadline, Some(reply))),
                        Ok(Command::Configure {
                            channel,
                            deadline,
                            reply,
                        }) => {
                            if configuring.is_some() {
                                let _ = reply.send(Err(ConfigError::Busy));
                            } else {
                                configuring = Some(Configure {
                                    channel,
                                    deadline,
                                    reply,
                                });
                            }
                            None
                        }
                        Ok(Command::Woken) => None,
                        // The handle vanished without shutdown (leaked or panicked).
                        Err(TryRecvError::Disconnected) => {
                            Some((budget::later(now, config.tuning.drop_deadline), None))
                        }
                        Err(TryRecvError::Empty) => None,
                    };
                    if let Some((deadline, reply)) = command {
                        control.begin_shutdown(
                            ShutdownPlan { sync_files: true },
                            now,
                            deadline,
                            &mut dispatcher,
                        )?;
                        config.flags.closing.store(true, Ordering::Release);
                        shutdown = Some(ShutdownState {
                            reply,
                            token: None,
                            pending: Vec::new(),
                            incomplete_sent: false,
                            deadline,
                        });
                    }
                }
                if let Some(request) = configuring.take() {
                    let closing = shutdown.is_some();
                    let flags = config.flags;
                    configuring =
                        serve_configure(request, closing, now, core, held, mailboxes, flags);
                }
                // Transmit switch commands, between dispatch turns so the
                // boundary is exact (MS-013 §5.6).
                #[cfg(feature = "remote")]
                if let Some(switch) = config.flags.switch.get() {
                    let stopping = shutdown.is_some();
                    let closing = || {
                        stopping
                            || core.is_closing()
                            || config.flags.worker_failed.load(Ordering::Acquire)
                    };
                    let clock = || {
                        let at = Instant::now();
                        (at, ns(config.origin, at))
                    };
                    switch.serve(
                        &mut Switching(&mut dispatcher),
                        &super::switch::Now {
                            closing: &closing,
                            clock: &clock,
                        },
                    );
                }
                // Wake the network thread once per turn, only after one that
                // published a copy or a switch marker (K11): a marker with no
                // record after it must not wait for the fallback (RV-368).
                if dispatcher.observer_published() != published {
                    // Counted first: once woken, the thread can deliver the
                    // record before this one runs again.
                    #[cfg(all(test, feature = "remote"))]
                    config.flags.network_wakes.fetch_add(1, Ordering::Relaxed);
                    network.wake();
                }
                if let Some(state) = shutdown.as_mut() {
                    #[cfg(test)]
                    if let Some(at) = expire_for_test(config.flags, state.deadline) {
                        state.deadline = at;
                        control.expire_shutdown_for_test(at)?;
                    }
                    if state.token.is_none() {
                        state.token = control.shutdown_sync();
                        state.pending = host.targets.clone();
                    }
                    if let Some(token) = state.token {
                        host.hand(token, &mut state.pending, &mut dispatcher, now, &send);
                    }
                    // Counting the ledger on every draining turn starved
                    // dispatch (T5 ⑫, EV-066); count only when it can matter.
                    let due = !state.incomplete_sent;
                    match control.poll_shutdown_when_due(now, &mut dispatcher, due)? {
                        None | Some(ShutdownPoll::Closing(_)) => {}
                        Some(ShutdownPoll::Incomplete(report)) => {
                            if !state.incomplete_sent {
                                state.incomplete_sent = true;
                                #[cfg(test)]
                                if config.flags.hold_report.load(Ordering::Acquire) {
                                    continue;
                                }
                                let files = files(&cells, state.deadline, config.origin);
                                let net = network.report(config.flags, false);
                                let ranges = |_| unconfirmed(&control, producers);
                                let report =
                                    facade_report(report, ranges, mailboxes, config, files, net);
                                if let Some(reply) = &state.reply {
                                    let _ = reply.send(Progress::Incomplete(report));
                                }
                            }
                        }
                        Some(ShutdownPoll::Closed(report)) => {
                            break (
                                report,
                                state.reply.take(),
                                state.incomplete_sent,
                                state.deadline,
                            );
                        }
                    }
                }
                if turn.records == 0 && turn.events == 0 {
                    // Not past the next check of the wall clock, however long
                    // `idle_wait` is: nothing wakes the host for a record.
                    let checked = [wall_checked];
                    let idle = config.tuning.idle_wait;
                    let wait = idle_sleep(idle, WALL_CHECK_PERIOD, checked, Instant::now());
                    std::thread::sleep(wait);
                }
            };
            let (core_report, reply, incomplete_sent, deadline) = closed;
            #[cfg(test)]
            config.flags.core_closed.store(true, Ordering::Release);
            // Only returned writers and a successful fully drained shutdown
            // prove that no producer/encoder can still change loss counters.
            if core_report.is_success()
                && writers_outstanding(mailboxes) == 0
                && completion.active_calls() == 0
            {
                core.prove_loss_quiescent();
            }
            // Copying ended with the last dispatch: L1 is fixed.
            let l1 = dispatcher.observer_counts().unwrap_or_default();
            publish_files(
                Ending {
                    cells: &cells,
                    handles: &mut handles,
                    deletion: deletion.as_mut(),
                    reply,
                    incomplete_sent,
                    deadline,
                },
                config,
                &mut network,
                remote,
                l1,
                &|state, net| {
                    let ranges = |_| unconfirmed(&control, producers);
                    facade_report(core_report, ranges, mailboxes, config, state, net)
                },
            );
            drop(deletion);
            drop(stop);
            drop(senders);
            Ok(())
        })
    });
    if result.is_err() && ready.is_some() {
        // Startup failed after the namespaces were created: remove them.
        drop(logs);
        remove_created(&directories);
    }
    result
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
        Some(at) if !failed => published(config.origin, at),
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
    deletion: Option<&'e mut DeletionThread<'scope>>,
    reply: Option<Sender<Progress>>,
    incomplete_sent: bool,
    deadline: Instant,
}

/// Let the file threads publish their last files and the outputs end, and send
/// the reports: `Incomplete` at the deadline, `Closed` at the end.
fn publish_files(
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
        mut deletion,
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
        // The deletion thread ends after the last IO thread, which may
        // still hand it a file.
        let files_reclaimed = handles.iter().all(Option::is_none)
            && deletion
                .as_deref_mut()
                .is_none_or(DeletionThread::poll_stopped);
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
                let _ = reply.send(Progress::Closed(report));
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
                let _ = reply.send(Progress::Incomplete(report));
            }
        }
        std::thread::sleep(config.tuning.idle_wait);
    }
}

/// The dispatcher's copy observer as a switch command target.
#[cfg(feature = "remote")]
struct Switching<'d, 's, 'o>(&'d mut crate::routing::Dispatcher<'s, 'o>);
#[cfg(feature = "remote")]
impl super::switch::Target for Switching<'_, '_, '_> {
    fn enabled(&self) -> bool {
        self.0.observer_enabled()
    }
    fn set_enabled(&mut self, enabled: bool) {
        self.0.set_observer_enabled(enabled);
    }
    fn cursors(&self, out: &mut [u64]) {
        self.0.next_sequences(out);
    }
    fn marker_room(&self) -> bool {
        self.0.observer_marker_room()
    }
    fn mark(&mut self, epoch: u64, enabled: bool, at_ns: u64, boundary: &[u64]) {
        // Room was checked at ③ in the same host turn, and only the host
        // pushes markers, so this push lands.
        let pushed = self.0.push_observer_marker(epoch, enabled, at_ns, boundary);
        debug_assert!(pushed, "a marker without room");
    }
}

/// IO thread publication cell values (MS-013 §5.9 2): pending, failed, or
/// published at `value - CELL_AT` nanoseconds after the logger's origin.
const CELL_PENDING: u64 = 0;
const CELL_FAILED: u64 = 1;
const CELL_AT: u64 = 2;

fn published(origin: Instant, at: Instant) -> u64 {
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

struct ShutdownState {
    reply: Option<Sender<Progress>>,
    token: Option<SyncToken>,
    pending: Vec<u32>,
    incomplete_sent: bool,
    deadline: Instant,
}

struct Host<'c, 'o> {
    control: &'c ControlOwner<'o>,
    targets: Vec<u32>,
    ranges: Vec<ProducerRange>,
    cutoffs: Vec<ProducerRange>,
    ordinary: Option<(SyncToken, Vec<u32>)>,
    last_sync: Instant,
    tuning: Tuning,
}

impl<'c, 'o> Host<'c, 'o> {
    /// Hand ready barrier work to IO threads; drop targets whose command ended.
    fn hand(
        &mut self,
        token: SyncToken,
        pending: &mut Vec<u32>,
        dispatcher: &mut crate::routing::Dispatcher<'_, 'o>,
        now: Instant,
        send: &impl Fn(u32, SyncWork<'c, 'o>),
    ) {
        let control = self.control;
        let cutoffs = &mut self.cutoffs;
        pending.retain(|&target| {
            match control.next_sync(token, target, now, dispatcher, cutoffs) {
                Ok(Some(work)) => {
                    send(target, work);
                    false
                }
                Ok(None) => true,
                Err(_) => false,
            }
        });
    }

    /// Periodic ordinary barrier: request, hand out, then retire when finished.
    fn ordinary_sync(
        &mut self,
        dispatcher: &mut crate::routing::Dispatcher<'_, 'o>,
        completion: crate::completion::Completion<'o>,
        running: bool,
        now: Instant,
        send: &impl Fn(u32, SyncWork<'c, 'o>),
    ) -> Result<(), StartError> {
        if let Some((token, mut pending)) = self.ordinary.take() {
            self.hand(token, &mut pending, dispatcher, now, send);
            let snapshot = self.control.sync_snapshot(token, now)?;
            // Finished means nothing is queued, in flight or applying, so any
            // target still pending ended (Expired) and will never be handed
            // out: release the slot anyway (REV-071 RV-171).
            if snapshot.finished {
                let _ = self.control.release_sync(token);
            } else {
                self.ordinary = Some((token, pending));
            }
            return Ok(());
        }
        // No file target: nothing to synchronize (network-only, MS-013 §5.8).
        if self.targets.is_empty()
            || !running
            || now.saturating_duration_since(self.last_sync) < self.tuning.sync_every
        {
            return Ok(());
        }
        self.last_sync = now;
        let scope = completion.capture_scope(&mut self.ranges)?;
        let deadline = budget::later(now, budget::sync_overdue(self.tuning.sync_every));
        // Busy/Capacity/Closing: try again at the next period.
        if let Ok(token) = self
            .control
            .request_sync(scope, &self.targets, now, deadline)
        {
            self.ordinary = Some((token, self.targets.clone()));
        }
        Ok(())
    }
}

/// Frozen shutdown ranges, reported whenever the facade report is not a
/// success (REV-071 RV-176): an Incomplete report, a late file failure.
fn unconfirmed(control: &ControlOwner<'_>, producers: usize) -> Vec<ProducerRange> {
    let mut ranges = vec![ProducerRange::default(); producers];
    match control.shutdown_ranges(&mut ranges) {
        Ok(n) => {
            ranges.truncate(n);
            ranges
        }
        Err(_) => Vec::new(),
    }
}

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

/// One file target served by an IO thread. The consumer and log are borrowed
/// from the host, so a panicking IO thread returns them for draining.
struct IoTarget<'s, 'o> {
    id: u32,
    status: &'s OutputStatus,
    tap: Option<Tap>,
    consumer: TargetConsumer<'s, 'o>,
    log: &'s mut Log,
    /// Event windows of an output declared with `Retention::events`.
    marks: Option<Marks>,
    batch: Vec<Delivery<'o>>,
    held_since: Option<Instant>,
    raw: Box<[RawHold]>,
    /// A writer reached its [`RawHold::limit`] in this batch.
    raw_full: bool,
}

/// Serve the targets until the host finishes. Returns the time right after
/// the last segment was published, or `None` when it was not (stopped
/// without finishing, or a panic).
fn io_main(
    targets: &mut [IoTarget<'_, '_>],
    work: &Receiver<SyncWork<'_, '_>>,
    config: &Config<'_>,
) -> Option<Instant> {
    let (tuning, flags, origin) = (config.tuning, config.flags, config.origin);
    let result = catch_unwind(AssertUnwindSafe(|| {
        io_loop(targets, work, tuning, flags, origin)
    }));
    let Ok(at) = result else {
        // Held guards were released by unwinding and observe Unknown. Close
        // admission through the shared flag path and keep draining as Failed
        // so the coordinator can still reach Closed.
        flags.worker_failed.store(true, Ordering::Release);
        flags.io_failed.store(true, Ordering::Release);
        drain_failed(targets, work, tuning, flags);
        return None;
    };
    at
}

fn io_loop(
    targets: &mut [IoTarget<'_, '_>],
    work: &Receiver<SyncWork<'_, '_>>,
    tuning: Tuning,
    flags: &Shared,
    origin: Instant,
) -> Option<Instant> {
    // Each barrier carries whether its pre-sync checkpoint was written, so a
    // Busy retry does not write it again (REV-071 RV-174).
    let mut syncs: Vec<(SyncWork<'_, '_>, bool)> = Vec::new();
    let mut expired = Instant::now();
    loop {
        let now = Instant::now();
        #[cfg(test)]
        if flags.inject.load(Ordering::Acquire) == 2 {
            panic!("injected IO panic");
        }
        let mut busy = false;
        // Free expired protection before a batch needs to rotate/delete a
        // segment. Use this turn's clock so write_batch never moves it back.
        let expire = now.saturating_duration_since(expired) >= tuning.sync_every;
        if expire {
            expired = now;
            for target in targets.iter_mut() {
                expire_events(target, ns(origin, now), flags);
            }
        }
        while let Ok(next) = work.try_recv() {
            syncs.push((next, false));
            busy = true;
        }
        for target in targets.iter_mut() {
            while target.batch.len() < tuning.batch_records && !target.raw_full {
                match target.consumer.try_next(now) {
                    Some(Ok(delivery)) => {
                        target.held_since.get_or_insert(now);
                        target.hold(delivery);
                        busy = true;
                    }
                    // Dispatcher-side drop/expiry, already reported there.
                    Some(Err(_)) => busy = true,
                    None => break,
                }
            }
            let target_id = target.log_target();
            let due = !target.batch.is_empty()
                && (target.batch.len() >= tuning.batch_records
                    || target.raw_full
                    || target
                        .held_since
                        .is_some_and(|t| now.saturating_duration_since(t) >= tuning.batch_wait)
                    || syncs.iter().any(|(w, _)| w.target_id() == target_id)
                    || flags.closing.load(Ordering::Acquire)
                    || flags.stop.load(Ordering::Acquire));
            if due {
                write_batch(target, ns(origin, now), flags);
                busy = true;
            }
        }
        // Try each barrier at most once per turn. A Busy one waits for the next
        // turn without counting as progress, so it cannot spin (REV-071 RV-174).
        let mut retry = Vec::new();
        let mut index = 0;
        while index < syncs.len() {
            let target_id = syncs[index].0.target_id();
            let Some(target) = targets.iter_mut().find(|t| t.log_target() == target_id) else {
                syncs.swap_remove(index).0.complete(SyncResult::Failed);
                continue;
            };
            if !target.batch.is_empty() {
                index += 1;
                continue;
            }
            let (work, checkpointed) = syncs.swap_remove(index);
            // Observe after the drained batch and before its sync barrier.
            // Capacity leaves cumulative counters for the next observation.
            if !checkpointed {
                if let Err(error) = target.log.checkpoint(ns(origin, Instant::now())) {
                    if !matches!(error, RetentionError::Capacity | RetentionError::EventQuota) {
                        flags.io_failed.store(true, Ordering::Release);
                        target.status.fail();
                    }
                }
            }
            match target.log.sync_work(work) {
                Ok(()) => target.status.synced(ns(origin, Instant::now())),
                Err(error) => {
                    if let Some(work) = error.work {
                        if matches!(error.error, StorageError::Busy) {
                            retry.push((work, true));
                            continue;
                        } else {
                            work.complete(SyncResult::Failed);
                            // A barrier over records this output never wrote
                            // (e.g. a full retention) fails the barrier, not
                            // the file (RV-125).
                            if matches!(error.error, StorageError::Io(_) | StorageError::Poisoned) {
                                flags.io_failed.store(true, Ordering::Release);
                                target.status.fail();
                            }
                        }
                    } else {
                        // The sync itself failed; the log is now poisoned.
                        flags.io_failed.store(true, Ordering::Release);
                        target.status.fail();
                    }
                }
            }
            busy = true;
        }
        syncs.append(&mut retry);
        for target in targets.iter_mut() {
            // A file published by the other thread; its records were Written.
            if target.log.poll_published().is_err() {
                flags.io_failed.store(true, Ordering::Release);
                target.status.fail();
            }
            busy |= serve_events(target, origin, flags);
        }
        // Read `stop` before `finish`: the host stores `finish` before it
        // releases `stop`, so a seen stop implies a seen finish. Reading them
        // the other way round could see neither finish nor, a moment later,
        // stop alone, and leave the last segment active after Closed.
        let stopping = flags.stop.load(Ordering::Acquire);
        if flags.finish.load(Ordering::Acquire) {
            #[cfg(test)]
            while flags.hold_io_finish.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let now = ns(origin, Instant::now());
            for target in targets.iter_mut() {
                if !target.batch.is_empty() {
                    write_batch(target, now, flags);
                }
                #[cfg(test)]
                let injected = flags.fail_finish.load(Ordering::Acquire) == u64::from(target.id);
                #[cfg(not(test))]
                let injected = false;
                if target.log.finish(now).is_err() || injected {
                    flags.io_failed.store(true, Ordering::Release);
                    target.status.fail();
                }
            }
            // The publication time: right after the last `finish` returned.
            let at = Instant::now();
            for (work, _) in syncs.drain(..) {
                work.complete(SyncResult::Failed);
            }
            return Some(at);
        }
        if stopping {
            return None;
        }
        if !busy {
            let held = targets
                .iter()
                .filter(|t| !t.batch.is_empty())
                .filter_map(|t| t.held_since);
            let wait = idle_sleep(tuning.idle_wait, tuning.batch_wait, held, Instant::now());
            std::thread::sleep(wait);
        }
    }
}

impl<'o> IoTarget<'_, 'o> {
    /// Add one delivery to the batch and count the raw slot it keeps.
    fn hold(&mut self, delivery: Delivery<'o>) {
        if delivery.is_raw() {
            let producer = delivery.record().receipt.producer_id as usize;
            if let Some(raw) = self.raw.get_mut(producer) {
                raw.held += 1;
                self.raw_full |= raw.held >= raw.limit;
            }
        }
        self.batch.push(delivery);
    }

    fn log_target(&self) -> u32 {
        self.id
    }
}

fn expire_events(target: &mut IoTarget<'_, '_>, now: u64, flags: &Shared) {
    let Some(marks) = target.marks.as_mut() else {
        return;
    };
    if let Err(error) = marks.expire(target.log, now) {
        if failure(&error) == FailureReason::IoFailure {
            flags.io_failed.store(true, Ordering::Release);
            target.status.fail();
        }
    }
}

/// Answer every queued mark and release request of
/// one output. Each step reads the clock afresh, after the batch writes of
/// this turn, so the log's time never goes backwards. Returns whether a
/// request was served.
fn serve_events(target: &mut IoTarget<'_, '_>, origin: Instant, flags: &Shared) -> bool {
    let Some(marks) = target.marks.as_mut() else {
        return false;
    };
    let failed = |error: &RetentionError| {
        if failure(error) == FailureReason::IoFailure {
            flags.io_failed.store(true, Ordering::Release);
            target.status.fail();
        }
    };
    let mut served = false;
    while let Ok(work) = marks.work.try_recv() {
        served = true;
        match work {
            EventWork::Mark { id, at, reply } => {
                let now = ns(origin, Instant::now());
                let result = marks
                    .mark(target.log, id, at, now)
                    .map_err(|(answer, error)| {
                        if let Some(error) = error {
                            failed(&error);
                        }
                        answer
                    });
                let _ = reply.send(result);
            }
            EventWork::Release { id, reply } => {
                marks.release(target.log, id);
                let _ = reply.send(Ok(()));
            }
        }
    }
    served
}

/// Report with a bounded Busy retry; a failed report leaves the guard Unknown.
fn report(delivery: &Delivery<'_>, update: Update) {
    let _ = retry_busy(|| delivery.report(update), REPORT_PATIENCE);
}

/// How long an IO thread keeps retrying a Busy completion report.
const REPORT_PATIENCE: Duration = Duration::from_secs(1);

/// Retry `attempt` while it answers Busy, until `patience` elapsed.
pub(crate) fn retry_busy(
    mut attempt: impl FnMut() -> Result<(), CompletionError>,
    patience: Duration,
) -> Result<(), CompletionError> {
    let started = Instant::now();
    let mut tries = 0_u32;
    loop {
        match attempt() {
            Err(CompletionError::Busy) => {}
            other => return other,
        }
        if started.elapsed() >= patience {
            return Err(CompletionError::Busy);
        }
        // The holder's critical section is short unless it was preempted:
        // yield first, then sleep briefly so a starved holder can run.
        tries = tries.saturating_add(1);
        if tries < 64 {
            std::thread::yield_now();
        } else {
            std::thread::sleep(Duration::from_micros(50));
        }
    }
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

fn write_batch(target: &mut IoTarget<'_, '_>, now: u64, flags: &Shared) {
    #[cfg(feature = "profiling")]
    let _write = {
        use crate::profiling::{Counter, Section, add, record, span};
        add(Counter::FileBatches, 1);
        add(Counter::FileBatchRecords, target.batch.len() as u64);
        if let Some(since) = target.held_since {
            let held = Instant::now().saturating_duration_since(since);
            record(
                Section::BatchHold,
                u64::try_from(held.as_nanos()).unwrap_or(u64::MAX),
            );
        }
        span(Section::BatchWrite)
    };
    let refs: Vec<&Delivery<'_>> = target.batch.iter().collect();
    match target.log.write_batch(&refs, now) {
        Ok(()) => {
            if let Some(tap) = target.tap.as_mut() {
                tap.offer(&refs);
            }
        }
        Err(error) => {
            // Copy what the file holds: the written prefix, plus the appended
            // records `settle` flushed after the failure (EV-137).
            let kept = settle(target.log, &refs, error, flags, target.status);
            if let Some(tap) = target.tap.as_mut() {
                tap.offer(&refs[..kept]);
            }
        }
    }
    drop(refs);
    target.consumer.release(&mut target.batch);
    target.held_since = None;
    target.raw.iter_mut().for_each(|raw| raw.held = 0);
    target.raw_full = false;
}

/// Finish a partially failed batch without ever appending its prefix again.
/// Returns how many leading records the file holds (reported Written).
fn settle(
    log: &mut Log,
    batch: &[&Delivery<'_>],
    error: RetentionBatchError,
    flags: &Shared,
    status: &OutputStatus,
) -> usize {
    let RetentionBatchError {
        error,
        appended,
        written,
        reported,
    } = error;
    for delivery in &batch[reported..written] {
        report(delivery, Update::Confirmed(Boundary::Written));
    }
    let mut reason = failure(&error);
    let mut done = written;
    if reason == FailureReason::AdapterFailure && appended > written {
        match log.flush() {
            Ok(()) => {
                for delivery in &batch[written..appended] {
                    report(delivery, Update::Confirmed(Boundary::Written));
                }
                done = appended;
            }
            Err(flush) => reason = tail_reason(reason, Some(&flush)),
        }
    }
    if done < batch.len() {
        status.records_failed(batch.len() - done);
    }
    // Only a fault of the file itself is an IO failure; a full retention or a
    // rejected record fails records without failing the output (RV-125).
    if reason == FailureReason::IoFailure {
        flags.io_failed.store(true, Ordering::Release);
        status.fail();
    }
    for delivery in &batch[done..] {
        report(delivery, Update::Failed(reason));
    }
    done
}

/// After an IO panic: fail every remaining delivery and barrier until stopped.
fn drain_failed(
    targets: &mut [IoTarget<'_, '_>],
    work: &Receiver<SyncWork<'_, '_>>,
    tuning: Tuning,
    flags: &Shared,
) {
    // Drop queued replies before draining; their callers must see Closing
    // immediately instead of waiting for the full event response deadline.
    for target in targets.iter_mut() {
        target.marks = None;
        target.log.store_mut().abandon_deletion();
    }
    loop {
        let now = Instant::now();
        for target in targets.iter_mut() {
            target.batch.clear();
            while let Some(next) = target.consumer.try_next(now) {
                if let Ok(delivery) = next {
                    report(&delivery, Update::Failed(FailureReason::AdapterFailure));
                    target.status.records_failed(1);
                }
            }
        }
        loop {
            match work.recv_timeout(tuning.idle_wait) {
                Ok(next) => next.complete(SyncResult::Failed),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if flags.stop.load(Ordering::Acquire) || flags.finish.load(Ordering::Acquire) {
            return;
        }
    }
}

// Uses the `logger::tests` helpers, which start file outputs (REV-071 RV-189).
#[cfg(all(test, any(unix, windows)))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::capture::{CaptureOwner, ChannelConfig, Importance, Level, RecordMetadata};
    use crate::config::SessionBuilder;
    use crate::logger::{Budget, EventWindow, Retention, WriterQuota};

    /// Real routing guards and a one-record-per-segment event log, without
    /// starting worker threads. Times and the expiry sweep are deterministic.
    fn with_target(test: impl FnOnce(&mut IoTarget<'_, '_>, Tuning, &Shared)) {
        let temp = super::super::tests::Temp::new();
        let channel = ChannelConfig::new(1, 7, 1);
        let channels = vec![StorageChannel {
            channel,
            topic: "blob".into(),
            payload_encoding: "opaque".into(),
            schema: None,
        }];
        let budget = Budget::new()
            .memory_bytes(64 << 20)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64));
        let mut d = budget::derive(
            &budget,
            &[None],
            &channels,
            &[crate::logger::output::Selection::files(vec![1])],
            &[Retention::ring(32 << 20).events(
                EventWindow::new(Duration::ZERO, Duration::ZERO)
                    .hold(Duration::from_nanos(100))
                    .limits(1, 16 << 20),
            )],
            budget::Extra::default(),
        )
        .unwrap();
        d.writer.max_records = 1;
        d.retention[0].max_segments = 2;
        let plan = SessionBuilder::new(d.session)
            .validate(&d.platform)
            .unwrap();
        let mut owner =
            CaptureOwner::new_tracked(&plan, 42, 1, &[channel], &d.routing, d.completion).unwrap();
        owner.scope(|mut scope| {
            let (mut producer, input) = scope.next().unwrap();
            let mut router = Router::new(&plan, vec![input], d.routing).unwrap();
            let budget = router.writer_budget(1).unwrap();
            let probe: Probe = Box::new(|| Ok(u64::MAX));
            let store = FileStore::new(&temp.0, &budget, probe).unwrap();
            let (deletions, _work) = Deletions::new();
            let store = OutputStore::new(store, &d.retention[0], Some(&deletions));
            let mut log =
                SegmentLog::new(budget, d.writer, channels, d.retention[0], store, 0).unwrap();
            let flags = Shared::new(
                1,
                false,
                Duration::from_secs(1),
                crate::logger::WritePath::Dispatched,
            );
            router.scope(|mut dispatch, mut outputs| {
                let now = Instant::now();
                let metadata = RecordMetadata {
                    channel_id: 1,
                    schema_id: 7,
                    schema_version: 1,
                    mono_ns: 0,
                    real_ns: 0,
                    source_time: None,
                    level: Level::Info,
                    importance: Some(Importance::Normal),
                };
                for _ in 0..3 {
                    producer.try_record_small(metadata, &[1]).unwrap();
                }
                dispatch.turn(now, &mut [None; 16]).unwrap();
                let (_send, receive) = mpsc::channel();
                let mut target = IoTarget {
                    id: 1,
                    status: &flags.outputs[0],
                    tap: None,
                    consumer: outputs.remove(0),
                    log: &mut log,
                    marks: Some(Marks::new(d.events[0].unwrap(), receive)),
                    batch: Vec::new(),
                    held_since: None,
                    raw: Box::default(),
                    raw_full: false,
                };
                // Leave the third delivery queued for io_loop's first turn.
                for _ in 0..2 {
                    target
                        .batch
                        .push(target.consumer.try_next(now).unwrap().unwrap());
                }
                write_batch(&mut target, 0, &flags);
                target
                    .marks
                    .as_mut()
                    .unwrap()
                    .mark(target.log, 1, 0, 0)
                    .unwrap();
                test(&mut target, d.tuning, &flags);
            });
        });
    }

    /// REV-071 RV-171: an ordinary sync whose target expired (the record was
    /// never ready) must still release the single ordinary slot, so the next
    /// period can request a new barrier.
    #[test]
    fn expired_ordinary_sync_releases_its_slot() {
        let channel = ChannelConfig::new(1, 7, 1);
        let channels = vec![StorageChannel {
            channel,
            topic: "blob".into(),
            payload_encoding: "opaque".into(),
            schema: None,
        }];
        let budget = Budget::new()
            .memory_bytes(64 << 20)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64));
        let d = budget::derive(
            &budget,
            &[None],
            &channels,
            &[crate::logger::output::Selection::files(vec![1])],
            &[Retention::ring(32 << 20)],
            budget::Extra::default(),
        )
        .unwrap();
        let plan = SessionBuilder::new(d.session)
            .validate(&d.platform)
            .unwrap();
        let mut owner =
            CaptureOwner::new_tracked(&plan, 42, 1, &[channel], &d.routing, d.completion).unwrap();
        owner.scope(|mut scope| {
            let completion = scope.completion().unwrap();
            let start = Instant::now();
            let control = ControlOwner::new(&plan, scope.control(), d.control, start).unwrap();
            let (mut producer, input) = scope.next().unwrap();
            let mut router = Router::new(&plan, vec![input], d.routing).unwrap();
            router.scope(|mut dispatch, _outputs| {
                let metadata = RecordMetadata {
                    channel_id: 1,
                    schema_id: 7,
                    schema_version: 1,
                    mono_ns: 0,
                    real_ns: 0,
                    source_time: None,
                    level: Level::Info,
                    importance: Some(Importance::Normal),
                };
                // Routed but never written: the barrier can never become ready.
                producer.try_record_small(metadata, &[1]).unwrap();
                dispatch.turn(start, &mut [None; 16]).unwrap();
                let mut host = Host {
                    control: &control,
                    targets: vec![1],
                    ranges: vec![ProducerRange::default(); 1],
                    cutoffs: vec![ProducerRange::default(); 1],
                    ordinary: None,
                    last_sync: start,
                    tuning: d.tuning,
                };
                let send = |_: u32, _: SyncWork<'_, '_>| panic!("no barrier is ready");
                let requested = start + d.tuning.sync_every;
                host.ordinary_sync(&mut dispatch, completion, true, requested, &send)
                    .unwrap();
                assert!(host.ordinary.is_some());
                let expired = requested
                    + budget::sync_overdue(d.tuning.sync_every)
                    + Duration::from_millis(1);
                control.poll(expired).unwrap();
                host.ordinary_sync(&mut dispatch, completion, true, expired, &send)
                    .unwrap();
                assert!(
                    host.ordinary.is_none(),
                    "the expired ordinary sync kept the only ordinary slot"
                );
                host.ordinary_sync(
                    &mut dispatch,
                    completion,
                    true,
                    expired + d.tuning.sync_every,
                    &send,
                )
                .unwrap();
                assert!(host.ordinary.is_some(), "the next period could not request");
            });
        });
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn panic_drain_disconnects_queued_event_replies_before_shutdown() {
        with_target(|target, tuning, flags| {
            let (send, receive) = mpsc::channel();
            target.marks = Some(Marks::new(
                super::super::event::EventSpec {
                    post_ns: 0,
                    hold_ns: 100,
                    max_events: 1,
                },
                receive,
            ));
            let (reply, answer) = mpsc::channel();
            send.send(EventWork::Release { id: 1, reply }).unwrap();
            let (_sync, work) = mpsc::channel();
            flags.stop.store(true, Ordering::Release);
            drain_failed(std::slice::from_mut(target), &work, tuning, flags);
            assert!(
                matches!(answer.try_recv(), Err(mpsc::TryRecvError::Disconnected)),
                "panic drain retained a queued event reply"
            );
            assert!(target.marks.is_none());
        });
    }

    /// An IO thread that panicked between the two parts of a deletion still
    /// holds the file, and its log outlives it. Nobody may wait for that file.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn panic_drain_closes_the_file_of_an_interrupted_deletion() {
        use crate::storage::SegmentStore;
        with_target(|target, tuning, flags| {
            target.log.wait_published().unwrap();
            let oldest = target.log.segments()[0].sequence;
            target.log.store_mut().remove(oldest).unwrap();
            assert_eq!(target.log.store_mut().open_deletions(), 1);
            let (_sync, work) = mpsc::channel();
            flags.stop.store(true, Ordering::Release);
            drain_failed(std::slice::from_mut(target), &work, tuning, flags);
            assert_eq!(target.log.store_mut().open_deletions(), 0);
        });
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn expired_protection_is_released_before_a_batch_rotates() {
        with_target(|target, mut tuning, flags| {
            tuning.sync_every = Duration::ZERO;
            tuning.batch_records = 1;
            let (_sync, work) = mpsc::channel();
            flags.finish.store(true, Ordering::Release);
            io_loop(
                std::slice::from_mut(target),
                &work,
                tuning,
                flags,
                Instant::now().checked_sub(Duration::from_secs(1)).unwrap(),
            );
            let health = flags.health(0, Duration::from_secs(1));
            assert_eq!(
                health.outputs[0].failed_records, 0,
                "expired protection blocked rotation"
            );
            let sequences: Vec<_> = target.log.segments().iter().map(|s| s.sequence).collect();
            assert_eq!(sequences, [1, 2]);
        });
    }
}
