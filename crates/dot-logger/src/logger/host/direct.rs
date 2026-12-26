//! Default worker of a logger with one file, written straight from the ingress
//! rings (ADR-020): no copy, no output queue, no completion ledger.
//!
//! The writing thread empties the rings into the file, synchronizes it and
//! counts what became of each record. The host thread only manages: commands,
//! the shutdown deadline, telemetry. It sleeps until one of those is due, so a
//! disk that does not answer delays none of them. The two share the session's
//! [`Numbers`], [`Handoff`] and the flags of [`Shared`].

use super::*;
use crate::capture::{CaptureConsumer, ReadError, Taken};
use crate::completion::CompletionTotals;
use crate::control::ShutdownPhase;
use crate::loss::{Bank, Cause};
use crate::progress::{Counts, Ended, Progress as Numbers};
use crate::storage::Barrier;
use crate::telemetry::Observation;
use std::sync::atomic::AtomicBool;

/// The only file's target ID.
const TARGET: u32 = 1;
/// How often a host that waits for the writing thread looks whether it ended
/// without saying so.
const LOOK: Duration = Duration::from_millis(10);

/// What the two threads tell each other during a shutdown.
struct Handoff {
    /// Host: admission is closed and no call is left that could add a record.
    all_in: AtomicBool,
    /// Writing thread: every record ended and the last synchronization is over,
    /// as a publication cell (`CELL_PENDING` until then).
    drained: AtomicU64,
    /// The last synchronization is running.
    syncing: AtomicBool,
    /// A synchronization failed, or none can succeed any more.
    sync_failed: AtomicBool,
}

/// Bytes both threads keep per writer and channel beside the core.
pub(in crate::logger) fn heap_bytes(
    writers: usize,
    channels: usize,
    largest: usize,
) -> Option<usize> {
    let each = size_of::<CaptureConsumer<'_>>()
        + size_of::<(usize, Taken)>()
        + size_of::<Ended>()
        + size_of::<Counts>()
        + 2 * size_of::<usize>()
        + size_of::<u64>();
    let counts = channels.checked_mul(2 * size_of::<u32>())?;
    writers
        .checked_mul(each.checked_add(counts)?)?
        .checked_add(largest)
}

/// Records per writer and channel that are in a file and not durable yet. A
/// file holds at most `max_records` (16,384) and few wait to be published.
struct Unsynced {
    counts: Box<[u32]>,
    channels: usize,
    any: bool,
}
impl Unsynced {
    fn new(writers: usize, channels: usize) -> Self {
        Self {
            counts: vec![0; writers * channels].into(),
            channels,
            any: false,
        }
    }
    fn add(&mut self, writer: usize, channel: usize) {
        let count = &mut self.counts[writer * self.channels + channel];
        *count = count.saturating_add(1);
        self.any = true;
    }
    /// Take back a record that did not get into the file after all.
    fn sub(&mut self, writer: usize, channel: usize) {
        let count = &mut self.counts[writer * self.channels + channel];
        *count = count.saturating_sub(1);
    }
    fn clear(&mut self) {
        if std::mem::take(&mut self.any) {
            self.counts.fill(0);
        }
    }
    fn move_into(&mut self, other: &mut Self) {
        if !self.any {
            return;
        }
        for (to, from) in other.counts.iter_mut().zip(&self.counts) {
            *to = to.saturating_add(*from);
        }
        other.any = true;
        self.clear();
    }
    /// None of them will become durable for certain.
    fn lose(&mut self, bank: &Bank) {
        if self.any {
            for (at, &count) in self.counts.iter().enumerate().filter(|(_, n)| **n > 0) {
                let (writer, channel) = (at / self.channels, at % self.channels);
                bank.outputs(writer, channel, 0, Cause::Sync, u64::from(count));
            }
        }
        self.clear();
    }
}

struct Writing<'a> {
    core: &'a CaptureCore,
    numbers: &'a Numbers,
    bank: &'a Bank,
    status: &'a OutputStatus,
    flags: &'a Shared,
    handoff: &'a Handoff,
    host: Sender<Command>,
    tuning: Tuning,
    origin: Instant,
    log: &'a mut Log,
    rings: Vec<CaptureConsumer<'a>>,
    /// Records of one ring that make a batch due by themselves: half of it, so
    /// a small writer does not fill its ring before the batch is written.
    half: Box<[usize]>,
    /// The ring the next batch begins with.
    first: usize,
    /// Records the next batches may still take from each ring.
    left: Box<[usize]>,
    batch: Vec<(usize, Taken)>,
    ended: Box<[Ended]>,
    joined: Vec<u8>,
    /// Since when some record is known to wait.
    held_since: Option<Instant>,
    /// Records in the open file, and in closed files that are being published.
    open: Unsynced,
    closed: Unsynced,
    segment: u64,
    barrier: Option<Barrier>,
    /// What the running synchronization covers of each writer.
    through: Box<[u64]>,
    last_sync: Instant,
    wall_checked: Instant,
}

impl<'a> Writing<'a> {
    fn new(
        core: &'a CaptureCore,
        rings: Vec<CaptureConsumer<'a>>,
        log: &'a mut Log,
        handoff: &'a Handoff,
        host: Sender<Command>,
        config: &'a Config<'_>,
    ) -> Option<Self> {
        let quotas = &config.plan.config().producers;
        let writers = rings.len();
        let channels = config.channels.len();
        let largest = quotas.iter().map(|p| p.small.slot_bytes).max()?;
        let half = |p: &crate::config::ProducerQuota| {
            (p.small.slots / 2).clamp(1, config.tuning.batch_records)
        };
        Some(Self {
            core,
            numbers: core.numbers()?,
            bank: core.loss_bank()?,
            status: config.flags.outputs.first()?,
            flags: config.flags,
            handoff,
            host,
            tuning: config.tuning,
            origin: config.origin,
            segment: log.active_boundary()?.0,
            log,
            rings,
            half: quotas.iter().map(half).collect(),
            first: 0,
            left: vec![0; writers].into(),
            batch: Vec::with_capacity(writers),
            ended: vec![Ended::default(); writers].into(),
            joined: Vec::with_capacity(largest),
            held_since: None,
            open: Unsynced::new(writers, channels),
            closed: Unsynced::new(writers, channels),
            barrier: None,
            through: vec![0; writers].into(),
            last_sync: Instant::now(),
            wall_checked: config.origin,
        })
    }

    fn now(&self) -> u64 {
        ns(self.origin, Instant::now())
    }

    /// The file or its disk failed: this output is over, admission is not.
    fn fail(&self) {
        self.flags.io_failed.store(true, Ordering::Release);
        self.status.fail();
    }

    /// Work until the shutdown finished the file, whose publication time it
    /// returns, or until the host is gone.
    fn run(&mut self) -> Result<Option<Instant>, ReadError> {
        loop {
            let now = Instant::now();
            #[cfg(test)]
            if self.flags.inject.load(Ordering::Acquire) == 2 {
                panic!("injected IO panic");
            }
            if self.flags.stop.load(Ordering::Acquire) {
                return Ok(None);
            }
            if now.saturating_duration_since(self.wall_checked) >= WALL_CHECK_PERIOD {
                self.core.wall().check(self.origin);
                self.wall_checked = now;
            }
            if self.handoff.all_in.load(Ordering::Acquire) {
                return self.end();
            }
            let closing = self.flags.closing.load(Ordering::Acquire);
            let wrote = self.due(now, closing);
            if wrote {
                self.write()?;
            }
            self.published();
            let running = self.barrier.is_some();
            let since = now.saturating_duration_since(self.last_sync);
            if !running && !closing && since >= self.tuning.sync_every {
                self.last_sync = now;
                self.begin_sync()?;
            }
            let synced = self.barrier.is_some() && self.poll_sync();
            if !wrote && !synced {
                std::thread::park_timeout(self.idle(closing));
            }
        }
    }

    /// How long nothing is to be done, unless the host unparks this thread.
    fn idle(&self, closing: bool) -> Duration {
        let now = Instant::now();
        let idle = idle_sleep(
            self.tuning.idle_wait,
            self.tuning.batch_wait,
            self.held_since,
            now,
        );
        let wait = idle_sleep(idle, WALL_CHECK_PERIOD, [self.wall_checked], now);
        if closing || self.barrier.is_some() {
            return wait;
        }
        idle_sleep(wait, self.tuning.sync_every, [self.last_sync], now)
    }

    /// Whether to write a batch now, which then takes up to `batch_records` of
    /// what each ring holds: no ring waits for another one's records.
    fn due(&mut self, now: Instant, at_once: bool) -> bool {
        let batch = self.tuning.batch_records;
        let mut all = 0usize;
        let mut full = false;
        for ((ring, left), half) in self.rings.iter_mut().zip(&mut self.left).zip(&self.half) {
            let waiting = ring.pending_len();
            all = all.saturating_add(waiting);
            full |= waiting >= *half;
            *left = waiting.min(batch);
        }
        if all == 0 {
            self.held_since = None;
            return false;
        }
        let since = *self.held_since.get_or_insert(now);
        at_once
            || full
            || all >= batch
            || now.saturating_duration_since(since) >= self.tuning.batch_wait
    }

    /// Write one batch: at most `batch_records` of the `left` records of each
    /// ring. A record leaves its ring only after it ended.
    fn write(&mut self) -> Result<(), ReadError> {
        #[cfg(feature = "profiling")]
        let _span = crate::profiling::span(crate::profiling::Section::BatchWrite);
        let now = self.now();
        let start = self.log.begin_batch();
        let (mut appended, mut total) = (0usize, 0usize);
        let mut fault = None;
        self.batch.clear();
        let writers = self.rings.len();
        for offset in 0..writers {
            let writer = (self.first + offset) % writers;
            let take = self.left[writer].min(self.tuning.batch_records);
            if take == 0 {
                continue;
            }
            self.left[writer] -= take;
            let Self {
                core,
                log,
                open,
                closed,
                segment,
                ..
            } = self;
            let taken =
                self.rings[writer].read_batch(take, &mut self.joined, |record, payload| {
                    if fault.is_some() {
                        return;
                    }
                    match log.append_next(record, payload, now) {
                        Ok(report) => {
                            if report.segment != *segment {
                                *segment = report.segment;
                                open.move_into(closed);
                            }
                            // The log took it: the channel is registered.
                            let channel = core.channel_index(record.metadata.channel_id);
                            open.add(writer, channel.unwrap_or(0));
                            appended += 1;
                        }
                        Err(error) => fault = Some(error),
                    }
                })?;
            total += taken.records;
            self.batch.push((writer, taken));
            if fault.is_some() {
                break;
            }
        }
        self.first = (self.first + 1) % writers;
        let (kept, reason) = self.flush(start, appended, total, fault);
        self.ended.fill(Ended::default());
        for &(writer, taken) in &self.batch {
            self.ended[writer].records = taken.records as u64;
        }
        if let Some(reason) = reason {
            self.reject(kept, appended, total, reason);
        }
        #[cfg(feature = "profiling")]
        {
            use crate::profiling::{Counter, add};
            add(Counter::FileBatches, 1);
            add(Counter::FileBatchRecords, total as u64);
        }
        #[cfg(test)]
        self.flags.pause_at(1);
        self.numbers.settle(&self.ended);
        #[cfg(test)]
        self.flags.pause_at(2);
        for &(writer, taken) in &self.batch {
            self.rings[writer].release_batch(taken)?;
        }
        self.held_since = None;
        Ok(())
    }

    /// Hand the batch to the file. Returns how many of its records the files
    /// hold, and why the rest, if any, failed.
    fn flush(
        &mut self,
        start: u64,
        appended: usize,
        total: usize,
        fault: Option<RetentionError>,
    ) -> (usize, Option<FailureReason>) {
        let reason = fault.as_ref().map(failure);
        if reason != Some(FailureReason::IoFailure) {
            match self.log.flush() {
                Ok(()) => {
                    let kept = if reason.is_some() { appended } else { total };
                    return (kept, reason);
                }
                Err(error) => {
                    // Files closed by this batch keep their records.
                    let kept = self.log.published_since(start).min(appended);
                    let first = reason.unwrap_or_else(|| failure(&error));
                    return (kept, Some(tail_reason(first, Some(&error))));
                }
            }
        }
        (self.log.published_since(start).min(appended), reason)
    }

    /// The batch's records after the first `kept` failed.
    fn reject(&mut self, kept: usize, appended: usize, total: usize, reason: FailureReason) {
        let cause = if reason == FailureReason::IoFailure {
            self.fail();
            Cause::Io
        } else {
            Cause::Adapter
        };
        self.status.records_failed(total - kept);
        let mut at = 0;
        for &(writer, taken) in &self.batch {
            let mut left = taken.records;
            self.rings[writer].each_waiting(|record| {
                if left == 0 {
                    return;
                }
                left -= 1;
                if at >= kept {
                    let channel = self.core.channel_index(record.metadata.channel_id);
                    let channel = channel.unwrap_or(0);
                    self.bank.output(writer, channel, 0, cause);
                    self.ended[writer].failed += 1;
                    if at < appended {
                        self.open.sub(writer, channel);
                    }
                }
                at += 1;
            });
        }
    }

    /// See what became of closed files, and of the open one after a fault.
    fn published(&mut self) {
        // Also when no file followed: opening the next one can fail.
        if self.log.has_closed(self.segment) {
            self.open.move_into(&mut self.closed);
        }
        if self.log.poll_published().is_err() {
            self.fail();
            self.closed.lose(self.bank);
        } else if !self.log.hands_over() {
            self.closed.clear();
        }
        if self.open.any && self.log.is_poisoned() {
            self.open.lose(self.bank);
        }
    }

    /// Write every record the rings hold now, however many follow, and begin to
    /// synchronize them.
    fn begin_sync(&mut self) -> Result<(), ReadError> {
        for (ring, left) in self.rings.iter_mut().zip(&mut self.left) {
            *left = ring.pending_len();
        }
        while self.left.iter().any(|left| *left > 0) {
            self.write()?;
        }
        // Capacity leaves the cumulative counters for the next observation.
        if let Err(error) = self.log.checkpoint(self.now()) {
            if !matches!(error, RetentionError::Capacity | RetentionError::EventQuota) {
                self.fail();
            }
        }
        for (through, ring) in self.through.iter_mut().zip(&self.rings) {
            *through = ring.last_released();
        }
        self.barrier = Some(self.log.barrier());
        Ok(())
    }

    /// Carry the running synchronization on. Returns whether it is over; if not
    /// a file is still being published, and it is to be called again.
    fn poll_sync(&mut self) -> bool {
        let Some(barrier) = self.barrier.as_mut() else {
            return true;
        };
        match self.log.synchronize(barrier) {
            Ok(()) => {
                if self.log.is_synchronized() {
                    // Also what was written since it began.
                    self.open.clear();
                    self.closed.clear();
                    for (through, ring) in self.through.iter_mut().zip(&self.rings) {
                        *through = ring.last_released();
                    }
                }
                self.numbers.synchronized(&self.through);
                self.status.synced(self.now());
            }
            Err(StorageError::Busy) => return false,
            Err(_) => {
                self.fail();
                self.handoff.sync_failed.store(true, Ordering::Release);
                self.published();
            }
        }
        self.barrier = None;
        true
    }

    /// The shutdown: the last records, the last synchronization and, once the
    /// host reported on those, the end of the file.
    fn end(&mut self) -> Result<Option<Instant>, ReadError> {
        self.handoff.syncing.store(true, Ordering::Release);
        self.begin_sync()?;
        while !self.poll_sync() {
            std::thread::sleep(self.tuning.idle_wait);
        }
        if self.closed.any {
            // Handed over before a fault: they may still get published.
            let _ = self.log.wait_published();
            self.published();
        }
        self.handoff.syncing.store(false, Ordering::Release);
        self.tell_drained();
        loop {
            // `stop` before `finish`: the host stores them the other way round.
            let stopping = self.flags.stop.load(Ordering::Acquire);
            if self.flags.finish.load(Ordering::Acquire) {
                break;
            }
            if stopping {
                return Ok(None);
            }
            std::thread::park_timeout(LOOK);
        }
        #[cfg(test)]
        while self.flags.hold_io_finish.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        #[cfg(test)]
        let injected = self.flags.fail_finish.load(Ordering::Acquire) == u64::from(TARGET);
        #[cfg(not(test))]
        let injected = false;
        if self.log.finish(self.now()).is_err() || injected {
            self.fail();
        }
        Ok(Some(Instant::now()))
    }

    fn tell_drained(&self) {
        let at = published(self.origin, Instant::now());
        self.handoff.drained.store(at, Ordering::Release);
        self.wake_host();
    }

    fn wake_host(&self) {
        // A host that is gone needs no waking.
        let _ = self.host.send(Command::Woken);
    }

    /// After a panic or a broken ring: nothing is written any more. Close
    /// admission, then count every record that did not end, once.
    fn abandon(&mut self) {
        self.flags.worker_failed.store(true, Ordering::Release);
        self.flags.io_failed.store(true, Ordering::Release);
        self.handoff.sync_failed.store(true, Ordering::Release);
        self.core.control().close();
        self.wake_host();
        // Nobody may wait for a file whose deletion was interrupted.
        self.log.store_mut().abandon_deletion();
        // Admission calls never wait: those running end soon, and what they
        // accepted is in the rings then.
        while self.numbers.active_calls() > 0 {
            std::thread::sleep(self.tuning.idle_wait);
        }
        let counted = catch_unwind(AssertUnwindSafe(|| {
            let mut counts = vec![Counts::default(); self.rings.len()];
            self.numbers.read(&mut counts);
            self.closed.move_into(&mut self.open);
            for (writer, (ring, count)) in self.rings.iter_mut().zip(&counts).enumerate() {
                let appended = self.log.appended_through(writer);
                ring.each_waiting(|record| {
                    let sequence = record.receipt.accepted_seq;
                    if sequence <= count.written.settled {
                        return;
                    }
                    let channel = self.core.channel_index(record.metadata.channel_id);
                    let channel = channel.unwrap_or(0);
                    self.bank.output(writer, channel, 0, Cause::Unconfirmed);
                    if sequence <= appended {
                        self.open.sub(writer, channel);
                    }
                });
            }
            self.open.lose(self.bank);
        }));
        debug_assert!(counted.is_ok());
        self.tell_drained();
    }
}

/// The writing thread's work. Its result is [`io_main`]'s.
fn write_main(writing: &mut Writing<'_>) -> Option<Instant> {
    match catch_unwind(AssertUnwindSafe(|| writing.run())) {
        Ok(Ok(at)) => at,
        Ok(Err(_)) | Err(_) => {
            writing.abandon();
            None
        }
    }
}

struct Ordered {
    reply: Option<Sender<Progress>>,
    deadline: Instant,
    incomplete_sent: bool,
}

/// What the host reads its reports from.
struct Books<'a> {
    numbers: &'a Numbers,
    handoff: &'a Handoff,
    producers: usize,
}
impl Books<'_> {
    fn counts(&self) -> Vec<Counts> {
        let mut counts = vec![Counts::default(); self.producers];
        self.numbers.read(&mut counts);
        counts
    }
    /// `over`: no further record will end.
    fn totals(&self, over: bool) -> CompletionTotals {
        let mut totals = CompletionTotals::default();
        for count in self.counts() {
            totals.records += count.accepted;
            totals.complete += count.complete();
            totals.failed += count.written.failed;
            totals.pending += count.pending();
        }
        totals.assigned = totals.records;
        if over {
            totals.unknown = std::mem::take(&mut totals.pending);
        }
        totals
    }
    /// The core's part of a report; `closed` once every record ended.
    fn report(&self, closed: bool, deadline_elapsed: bool) -> ShutdownReport {
        let totals = self.totals(closed);
        ShutdownReport {
            phase: if closed {
                ShutdownPhase::Closed
            } else {
                ShutdownPhase::Closing
            },
            deadline_elapsed,
            totals,
            required: totals,
            ingress: usize::try_from(totals.pending).unwrap_or(usize::MAX),
            queued: 0,
            pending: 0,
            in_flight: 0,
            feedback: 0,
            raw_loaned: 0,
            raw_in_use: 0,
            raw_queued: 0,
            raw_return_pending: 0,
            producer_calls: self.numbers.active_calls(),
            sync_in_flight: usize::from(self.handoff.syncing.load(Ordering::Acquire)),
            sync_failed: self.handoff.sync_failed.load(Ordering::Acquire),
        }
    }
    fn unconfirmed(&self) -> Vec<ProducerRange> {
        let counts = self.counts();
        let ranges = (0u32..).zip(counts);
        ranges.filter_map(|(id, c)| c.unconfirmed(id)).collect()
    }
}

/// The host thread's work for such a logger: `run` of the other write path.
pub(super) fn run(
    core: &CaptureCore,
    reads: &mut [ReadState],
    mailboxes: &mut [rtrb::Consumer<Owned>],
    config: &Config<'_>,
    links: Links<'_>,
    wake: Sender<Command>,
) -> Result<(), StartError> {
    let Links {
        commands,
        ready,
        remote,
        held,
    } = links;
    let flags = config.flags;
    let mut network = remote.network(None, 0, flags, config.origin)?;
    let producers = core.producers();
    let budget = WriterBudget::unrouted(
        core.session_id(),
        core.revision(),
        producers,
        TARGET,
        core.output_bytes(),
        core.loss_bank().cloned(),
    )
    .ok_or(StartError::InvalidBudget)?;
    let mut deletions = config
        .retention
        .iter()
        .any(RetentionConfig::deletes)
        .then(Deletions::new);
    let (mut logs, directories) = open_logs(
        |_| Ok(budget.clone()),
        config,
        deletions.as_ref().map(|(files, _)| files),
    )?;
    let rings = reads
        .iter_mut()
        .enumerate()
        .map(|(id, read)| core.consumer(id, read))
        .collect();
    let handoff = Handoff {
        all_in: AtomicBool::new(false),
        drained: AtomicU64::new(CELL_PENDING),
        syncing: AtomicBool::new(false),
        sync_failed: AtomicBool::new(false),
    };
    let cells = [AtomicU64::new(CELL_PENDING)];
    let result = (|| {
        let log = logs.first_mut().ok_or(StartError::InvalidOutputs)?;
        let mut writing = Writing::new(core, rings, log, &handoff, wake, config)
            .ok_or(StartError::InvalidBudget)?;
        let books = Books {
            numbers: writing.numbers,
            handoff: &handoff,
            producers,
        };
        std::thread::scope(|scope| -> Result<(), StartError> {
            let _stop = StopOnExit(flags);
            let mut deletion = match deletions.take() {
                Some((files, work)) => Some(
                    DeletionThread::spawn(
                        scope,
                        files,
                        work,
                        #[cfg(test)]
                        Arc::clone(&flags.deletion),
                    )
                    .map_err(StartError::Io)?,
                ),
                None => None,
            };
            let (pinned, placed) = mpsc::sync_channel(1);
            let cell = &cells[0];
            let writer = std::thread::Builder::new()
                .name("dot-logger-io".into())
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, move || {
                    let failed = |w: &mut Writing<'_>| w.status.is_failed();
                    file_thread(0, cell, config, pinned, &mut writing, write_main, failed);
                })
                .map_err(StartError::Io)?;
            placed.recv().map_err(|_| StartError::WorkerFailed)??;
            if let Some(ready) = ready.take() {
                let _ = ready.send(Ok(directories.clone()));
            }
            let (ordered, drained_at) =
                manage(core, mailboxes, held, commands, config, &books, &writer);
            #[cfg(test)]
            flags.core_closed.store(true, Ordering::Release);
            let core_report = books.report(true, drained_at >= ordered.deadline);
            // Only returned writers and a successful, fully drained shutdown
            // prove that nothing can still change a loss counter.
            if core_report.is_success()
                && writers_outstanding(mailboxes) == 0
                && books.numbers.active_calls() == 0
            {
                core.prove_loss_quiescent();
            }
            flags.finish.store(true, Ordering::Release);
            flags.stop.store(true, Ordering::Release);
            writer.thread().unpark();
            network.request_stop();
            publish_files(
                Ending {
                    cells: &cells,
                    handles: &mut [Some(writer)],
                    deletion: deletion.as_mut(),
                    reply: ordered.reply,
                    incomplete_sent: ordered.incomplete_sent,
                    deadline: ordered.deadline,
                },
                config,
                &mut network,
                remote,
                Default::default(),
                &|state, net| {
                    let ranges = || books.unconfirmed();
                    facade_report(core_report, ranges, mailboxes, config, state, net)
                },
            );
            Ok(())
        })
    })();
    if result.is_err() && ready.is_some() {
        // Startup failed after the namespaces were created: remove them.
        drop(logs);
        remove_created(&directories);
    }
    result
}

/// Serve the logger until its records ended in a shutdown. Returns the
/// shutdown's state and when that was.
fn manage(
    core: &CaptureCore,
    mailboxes: &mut [rtrb::Consumer<Owned>],
    held: &Held,
    commands: &Receiver<Command>,
    config: &Config<'_>,
    books: &Books<'_>,
    writer: &ScopedJoinHandle<'_, ()>,
) -> (Ordered, Instant) {
    let (flags, handoff, idle) = (config.flags, books.handoff, config.tuning.idle_wait);
    let mut ordered: Option<Ordered> = None;
    let mut configuring: Option<Configure> = None;
    let mut sampled: Option<Instant> = None;
    loop {
        let now = Instant::now();
        #[cfg(test)]
        if flags.inject.load(Ordering::Acquire) == 1 {
            panic!("injected host panic");
        }
        // The longest sleep; `None` until a command or the writing thread.
        let mut wait: Option<Duration> = None;
        let mut within = |bound: Duration| wait = Some(wait.map_or(bound, |w| w.min(bound)));
        if let (Some(telemetry), Some(latest)) = (core.telemetry(), &flags.telemetry) {
            if sampled.is_none_or(|t| now.saturating_duration_since(t) >= SAMPLE_PERIOD) {
                let totals = || {
                    let totals = Observation::Observed(books.totals(false));
                    (totals, totals)
                };
                let sample = telemetry.sample_with(ns(config.origin, now), totals);
                if let (Ok(sample), Ok(mut latest)) = (sample, latest.lock()) {
                    *latest = Some(sample);
                }
                sampled = Some(now);
            }
            let since = sampled.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
            within(SAMPLE_PERIOD.saturating_sub(since));
        }
        if let Some(request) = configuring.take() {
            let closing = ordered.is_some();
            configuring = serve_configure(request, closing, now, core, held, mailboxes, flags);
            if configuring.is_some() {
                within(idle);
            }
        }
        if let Some(mut state) = ordered.take() {
            #[cfg(test)]
            if let Some(at) = expire_for_test(flags, state.deadline) {
                state.deadline = at;
            }
            if !handoff.all_in.load(Ordering::Acquire) {
                if books.numbers.active_calls() == 0 {
                    handoff.all_in.store(true, Ordering::Release);
                    writer.thread().unpark();
                } else {
                    within(idle);
                }
            }
            // Whether the thread ended first: it tells before that.
            let gone = writer.is_finished();
            let drained = handoff.drained.load(Ordering::Acquire);
            if drained != CELL_PENDING {
                let at = Duration::from_nanos(drained - CELL_AT);
                return (state, config.origin + at);
            }
            if gone {
                return (state, now);
            }
            if now < state.deadline {
                within(state.deadline.saturating_duration_since(now));
            } else if !state.incomplete_sent {
                state.incomplete_sent = true;
                #[cfg(test)]
                let silent = flags.hold_report.load(Ordering::Acquire);
                #[cfg(not(test))]
                let silent = false;
                if let (Some(reply), false) = (&state.reply, silent) {
                    let files = Files {
                        published: false,
                        failed: false,
                        closed_at: None,
                        late: None,
                    };
                    let report = facade_report(
                        books.report(false, true),
                        || books.unconfirmed(),
                        mailboxes,
                        config,
                        files,
                        None,
                    );
                    let _ = reply.send(Progress::Incomplete(report));
                }
            }
            within(LOOK);
            ordered = Some(state);
        }
        // The hooks of a test are seen without a wake-up.
        #[cfg(test)]
        within(Duration::from_millis(5));
        let command = match wait {
            Some(wait) => commands.recv_timeout(wait),
            None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let order = match command {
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
            Ok(Command::Woken) | Err(RecvTimeoutError::Timeout) => None,
            // The handle vanished without shutdown, and the writing thread
            // ended. The channel does not block any more.
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(idle);
                let deadline = budget::later(now, config.tuning.drop_deadline);
                Some((deadline, None))
            }
        };
        if let (Some((deadline, reply)), None) = (order, &ordered) {
            core.control().close();
            // The writing thread stops waiting for full batches.
            flags.closing.store(true, Ordering::Release);
            writer.thread().unpark();
            ordered = Some(Ordered {
                reply,
                deadline,
                incomplete_sent: false,
            });
        }
    }
}

#[cfg(all(test, any(unix, windows)))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::super::super::tests::Temp;
    use super::*;
    use crate::capture::{CaptureOwner, ChannelConfig, Importance, Level, Producer};
    use crate::capture::{RecordMetadata, RecordOutcome};
    use crate::config::SessionBuilder;
    use crate::logger::{Budget, Retention, WriterQuota};

    const SLOT: usize = 8192;

    /// Payload sizes of the records of each batch; the channel is 1 or 2 in
    /// turn. They wrap around the rings, split chunks and rotate files.
    fn batches() -> Vec<Vec<usize>> {
        let large = |n: usize| (0..n).map(|i| SLOT - i).collect();
        let small = |n: usize| (0..n).map(|i| i % 97).collect();
        vec![
            small(64),
            large(40),
            small(1),
            large(64),
            small(63),
            large(3),
        ]
    }

    fn channels() -> Vec<StorageChannel> {
        let channel = |id: u32| StorageChannel {
            channel: ChannelConfig::new(id, 7, 1),
            topic: format!("blob{id}"),
            payload_encoding: "opaque".into(),
            schema: None,
        };
        vec![channel(1), channel(2)]
    }

    fn derived(direct: bool) -> budget::Derived {
        let mut d = budget::derive(
            &Budget::new()
                .memory_bytes(64 << 20)
                .sync_every(Duration::from_secs(60))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, SLOT)),
            &[None],
            &channels(),
            &vec![crate::logger::output::Selection::files(vec![1]); 2],
            &[Retention::ring(256 << 20)],
            budget::Extra {
                direct,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(d.direct, direct);
        d.writer.max_records = 100;
        d
    }

    fn log_into(temp: &Temp, budget: WriterBudget, d: &budget::Derived) -> Log {
        let probe: Probe = Box::new(|| Ok(u64::MAX));
        let store = FileStore::new(&temp.0, &budget, probe).unwrap();
        let store = OutputStore::new(store, &d.retention[0], None);
        SegmentLog::new(budget, d.writer, channels(), d.retention[0], store, 0).unwrap()
    }

    /// Submit one batch; the numbers in the payloads and times go on.
    fn submit(producer: &mut Producer<'_>, sizes: &[usize], count: &mut u64) {
        for &size in sizes {
            *count += 1;
            let metadata = RecordMetadata {
                channel_id: 1 + (*count % 2) as u32,
                schema_id: 7,
                schema_version: 1,
                mono_ns: *count * 1000,
                real_ns: 1_798_000_000_000_000_000 + *count as i64,
                source_time: None,
                level: Level::Info,
                importance: Some(if *count % 5 == 0 {
                    Importance::Important
                } else {
                    Importance::Normal
                }),
            };
            let payload: Vec<u8> = (0..size).map(|i| (i as u64 ^ *count) as u8).collect();
            let outcome = producer.try_record_small(metadata, &payload).unwrap();
            assert!(matches!(outcome, RecordOutcome::Accepted(_)));
        }
    }

    /// Change the configuration before batch `at`: files hold one revision.
    fn reconfigure(at: usize, updates: ConfigUpdates<'_>, producer: &mut Producer<'_>) {
        if at == 4 {
            let patch = ConfigPatch {
                channels: vec![ChannelPatch {
                    channel_id: 1,
                    minimum_level: Level::Debug,
                    sample_every: 1,
                }],
                ..Default::default()
            };
            assert_eq!(updates.apply_config(1, &patch).unwrap(), 2);
            assert_eq!(producer.apply_pending_config(), 2);
        }
    }

    fn files_below(directory: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files_below(&path, out);
            } else {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                out.push((name, std::fs::read(&path).unwrap()));
            }
        }
        out.sort();
    }

    fn through_the_ledger(temp: &Temp) {
        let d = derived(false);
        let plan = SessionBuilder::new(d.session.clone())
            .validate(&d.platform)
            .unwrap();
        let configs: Vec<_> = channels().iter().map(|c| c.channel).collect();
        let mut owner =
            CaptureOwner::new_tracked(&plan, 42, 1, &configs, &d.routing, d.completion.clone())
                .unwrap();
        owner.enable_config_updates(&d.routing).unwrap();
        owner.scope(|mut scope| {
            let updates = scope.config_updates().unwrap();
            let (mut producer, input) = scope.next().unwrap();
            let mut router = Router::new(&plan, vec![input], d.routing.clone()).unwrap();
            let mut log = log_into(temp, router.writer_budget(1).unwrap(), &d);
            let flags = Shared::new(1, false, Duration::from_secs(1));
            router.scope(|mut dispatch, mut outputs| {
                let mut target = IoTarget {
                    id: 1,
                    status: &flags.outputs[0],
                    tap: None,
                    consumer: outputs.remove(0),
                    log: &mut log,
                    marks: None,
                    batch: Vec::new(),
                    held_since: None,
                    raw: Box::default(),
                    raw_full: false,
                };
                let mut count = 0;
                for (at, sizes) in batches().iter().enumerate() {
                    reconfigure(at, updates, &mut producer);
                    submit(&mut producer, sizes, &mut count);
                    let now = Instant::now();
                    // A turn hands over what its schedule allows.
                    for _ in 0..4 {
                        dispatch.turn(now, &mut [None; 256]).unwrap();
                        while let Some(delivery) = target.consumer.try_next(now) {
                            target.batch.push(delivery.unwrap());
                        }
                    }
                    assert_eq!(target.batch.len(), sizes.len());
                    write_batch(&mut target, 0, &flags);
                }
                target.log.finish(0).unwrap();
            });
        });
    }

    fn straight_from_the_ring(temp: &Temp) {
        let d = derived(true);
        let plan = SessionBuilder::new(d.session.clone())
            .validate(&d.platform)
            .unwrap();
        let configs: Vec<_> = channels().iter().map(|c| c.channel).collect();
        let mut owner = CaptureOwner::new(&plan, 42, 1, &configs).unwrap();
        owner.enable_numbers(TARGET).unwrap();
        owner.enable_config_updates(&d.routing).unwrap();
        let (core, mut writes, mut reads) = owner.into_parts();
        let mut producer = core.producer(0, &mut writes[0]);
        // Loss reports carry the time of day: neither file has any.
        let bytes = core.output_bytes();
        let budget = WriterBudget::unrouted(42, 1, 1, TARGET, bytes, None).unwrap();
        let mut log = log_into(temp, budget, &d);
        let flags = Shared::new(1, false, Duration::from_secs(1));
        let handoff = Handoff {
            all_in: AtomicBool::new(false),
            drained: AtomicU64::new(CELL_PENDING),
            syncing: AtomicBool::new(false),
            sync_failed: AtomicBool::new(false),
        };
        let config = Config {
            plan: &plan,
            control: d.control,
            writer: d.writer,
            retention: &d.retention,
            channels: &channels(),
            outputs: &[],
            tuning: Tuning {
                // One batch per step, as the other path writes them here.
                batch_records: 64,
                ..d.tuning
            },
            origin: Instant::now(),
            flags: &flags,
            cpus: None,
        };
        let rings = vec![core.consumer(0, &mut reads[0])];
        let (host, _commands) = mpsc::channel();
        let mut writing = Writing::new(&core, rings, &mut log, &handoff, host, &config).unwrap();
        let mut count = 0;
        for (at, sizes) in batches().iter().enumerate() {
            reconfigure(at, core.config_updates().unwrap(), &mut producer);
            submit(&mut producer, sizes, &mut count);
            writing.left[0] = sizes.len();
            writing.write().unwrap();
            assert_eq!(writing.rings[0].pending_len(), 0);
        }
        let mut counts = [Counts::default()];
        core.numbers().unwrap().read(&mut counts);
        assert_eq!((counts[0].complete(), counts[0].pending()), (count, 0));
        let now = writing.now();
        writing.log.finish(now).unwrap();
    }

    /// The same records in the same batches make the same files, byte for byte.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn both_write_paths_make_the_same_files() {
        let (ledger, direct) = (Temp::new(), Temp::new());
        through_the_ledger(&ledger);
        straight_from_the_ring(&direct);
        let (mut expected, mut got) = (Vec::new(), Vec::new());
        files_below(&ledger.0, &mut expected);
        files_below(&direct.0, &mut got);
        let sizes = |files: &[(String, Vec<u8>)]| -> Vec<(String, usize)> {
            files.iter().map(|(n, b)| (n.clone(), b.len())).collect()
        };
        // One for the revision, more for the record limit.
        assert!(expected.len() >= 3, "{:?}", sizes(&expected));
        assert_eq!(sizes(&got), sizes(&expected));
        assert!(got == expected, "same sizes, other bytes");
    }
}
