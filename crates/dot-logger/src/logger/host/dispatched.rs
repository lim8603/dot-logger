//! The write path of a logger with a network output, `remote()` or several file
//! threads (`WritePath::Dispatched`): the host copies every record to its outputs
//! and keeps a completion ledger, and each file thread serves its share of the
//! files. The other path is [`direct`](super::direct); what both need is in the
//! parent module.

use super::super::remote::Tap;
use super::*;
use crate::completion::{Boundary, CompletionError, Update};
use crate::control::{ControlOwner, ShutdownPlan, ShutdownPoll, SyncResult, SyncToken, SyncWork};
use crate::routing::{Delivery, TargetConsumer};
use crate::storage::RetentionBatchError;
use std::sync::mpsc::TryRecvError;

pub(super) fn run(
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
        let targets: Vec<IoTarget<'_, '_>> = outputs
            .into_iter()
            .zip(logs.iter_mut())
            .zip(marks)
            .enumerate()
            .map(|(index, ((consumer, log), marks))| IoTarget {
                id: index as u32 + 1,
                file: FileOutput {
                    log,
                    status: &config.flags.outputs[index],
                    marks,
                    #[cfg(test)]
                    index,
                },
                // Subscribers see what the first output wrote, once per record.
                tap: if index == 0 { remote.tap() } else { None },
                consumer,
                batch: Vec::with_capacity(config.tuning.batch_records),
                held_since: None,
                raw: raw_holds(&config.plan.config().producers, config.flags.outputs.len()),
                raw_full: false,
            })
            .collect();
        let count = targets.len();
        // A network-only logger has no file target and no IO thread.
        let threads = config.tuning.io_threads.min(count);
        // Round-robin, as `Budget::io_threads` says.
        let mut shares: Vec<Vec<IoTarget<'_, '_>>> = (0..threads).map(|_| Vec::new()).collect();
        for (index, target) in targets.into_iter().enumerate() {
            shares[index % threads].push(target);
        }
        // One publication cell per IO thread (MS-013 §5.9 2): its last act.
        let cells: Vec<AtomicU64> = shares
            .iter()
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
            for (index, (share, cell)) in shares.iter_mut().zip(&cells).enumerate() {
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
                            share,
                            |share| io_main(share, &receive, config),
                            |share| {
                                for target in share.iter_mut() {
                                    target.file.marks = None;
                                }
                                share.iter().any(|t| t.file.status.is_failed())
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
                let index = (target as usize - 1) % threads;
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
                        Ok(command) => command.accept(&mut configuring),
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
                        &super::super::switch::Now {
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
            confirm_losses(core, &core_report, mailboxes, completion.active_calls());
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

/// The dispatcher's copy observer as a switch command target.
#[cfg(feature = "remote")]
struct Switching<'d, 's, 'o>(&'d mut crate::routing::Dispatcher<'s, 'o>);

#[cfg(feature = "remote")]
impl super::super::switch::Target for Switching<'_, '_, '_> {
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

/// One file target served by an IO thread. The consumer and log are borrowed
/// from the host, so a panicking IO thread returns them for draining.
pub(super) struct IoTarget<'s, 'o> {
    pub(super) id: u32,
    pub(super) file: FileOutput<'s>,
    pub(super) tap: Option<Tap>,
    pub(super) consumer: TargetConsumer<'s, 'o>,
    pub(super) batch: Vec<Delivery<'o>>,
    pub(super) held_since: Option<Instant>,
    pub(super) raw: Box<[RawHold]>,
    /// A writer reached its [`RawHold::limit`] in this batch.
    pub(super) raw_full: bool,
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
        // admission through the shared flag path and keep draining so the
        // coordinator can still reach Closed.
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
                target.file.expire_events(ns(origin, now), flags);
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
                target.file.checkpoint(ns(origin, Instant::now()), flags);
            }
            match target.file.log.sync_work(work) {
                Ok(()) => target.file.status.synced(ns(origin, Instant::now())),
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
                                target.file.fail(flags);
                            }
                        }
                    } else {
                        // The sync itself failed; the log is now poisoned.
                        target.file.fail(flags);
                    }
                }
            }
            busy = true;
        }
        syncs.append(&mut retry);
        for target in targets.iter_mut() {
            // A file published by the other thread; its records were Written.
            target.file.publication_failed(flags);
            busy |= target.file.serve_events(origin, flags);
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
                target.file.finish(now, flags);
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

pub(super) fn write_batch(target: &mut IoTarget<'_, '_>, now: u64, flags: &Shared) {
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
    match target.file.log.write_batch(&refs, now) {
        Ok(()) => {
            if let Some(tap) = target.tap.as_mut() {
                tap.offer(&refs);
            }
        }
        Err(error) => {
            // Copy what the file holds: the written prefix, plus the appended
            // records `settle` flushed after the failure (EV-137).
            let kept = settle(&mut target.file, &refs, error, flags);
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
    file: &mut FileOutput<'_>,
    batch: &[&Delivery<'_>],
    error: RetentionBatchError,
    flags: &Shared,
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
        match file.log.flush() {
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
        file.status.records_failed(batch.len() - done);
    }
    // Only a fault of the file itself is an IO failure; a full retention or a
    // rejected record fails records without failing the output (RV-125).
    if reason == FailureReason::IoFailure {
        file.fail(flags);
    }
    for delivery in &batch[done..] {
        report(delivery, Update::Failed(reason));
    }
    done
}

/// After an IO panic: end every remaining delivery as Unknown, as those the
/// thread held, and fail every barrier until stopped.
fn drain_failed(
    targets: &mut [IoTarget<'_, '_>],
    work: &Receiver<SyncWork<'_, '_>>,
    tuning: Tuning,
    flags: &Shared,
) {
    // Drop queued replies before draining; their callers must see Closing
    // immediately instead of waiting for the full event response deadline.
    for target in targets.iter_mut() {
        target.file.abandon();
    }
    loop {
        let now = Instant::now();
        for target in targets.iter_mut() {
            target.batch.clear();
            while let Some(next) = target.consumer.try_next(now) {
                // Its guard reports Unknown. No output refused it.
                drop(next);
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
    use super::super::super::event::EventWork;
    use super::*;
    use crate::capture::{CaptureOwner, ChannelConfig, Importance, Level, RecordMetadata};
    use crate::config::SessionBuilder;
    use crate::logger::{Budget, EventWindow, Retention, WriterQuota};

    /// Real routing guards and a one-record-per-segment event log, without
    /// starting worker threads. Times and the expiry sweep are deterministic.
    fn with_target(test: impl FnOnce(&mut IoTarget<'_, '_>, Tuning, &Shared)) {
        let temp = super::super::super::tests::Temp::new();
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
                    file: FileOutput {
                        log: &mut log,
                        status: &flags.outputs[0],
                        marks: Some(Marks::new(d.events[0].unwrap(), receive)),
                        index: 0,
                    },
                    tap: None,
                    consumer: outputs.remove(0),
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
                    .file
                    .marks
                    .as_mut()
                    .unwrap()
                    .mark(target.file.log, 1, 0, 0)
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
            target.file.marks = Some(Marks::new(
                super::super::super::event::EventSpec {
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
            assert!(target.file.marks.is_none());
        });
    }

    /// An IO thread that panicked between the two parts of a deletion still
    /// holds the file, and its log outlives it. Nobody may wait for that file.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn panic_drain_closes_the_file_of_an_interrupted_deletion() {
        use crate::storage::SegmentStore;
        with_target(|target, tuning, flags| {
            target.file.log.wait_published().unwrap();
            let oldest = target.file.log.segments()[0].sequence;
            target.file.log.store_mut().remove(oldest).unwrap();
            assert_eq!(target.file.log.store_mut().open_deletions(), 1);
            let (_sync, work) = mpsc::channel();
            flags.stop.store(true, Ordering::Release);
            drain_failed(std::slice::from_mut(target), &work, tuning, flags);
            assert_eq!(target.file.log.store_mut().open_deletions(), 0);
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
            let sequences: Vec<_> = target
                .file
                .log
                .segments()
                .iter()
                .map(|s| s.sequence)
                .collect();
            assert_eq!(sequences, [1, 2]);
        });
    }
}
