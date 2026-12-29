//! Default worker of a logger with files only, written straight from the
//! ingress rings (ADR-020): no copy, no output queue, no completion ledger.
//!
//! The writing thread empties the rings into the files, synchronizes them and
//! counts what became of each record. Each file has its own [`Output`]: one that
//! fails keeps nothing from the others. The host thread only manages: commands,
//! the shutdown deadline, telemetry. It sleeps until one of those is due, so a
//! disk that does not answer delays none of them. The two share the session's
//! [`Numbers`], [`Handoff`] and the flags of [`Shared`].

use super::*;
use crate::capture::{CaptureConsumer, CapturedRecord, ReadError, Room, Taken};
use crate::completion::CompletionTotals;
use crate::control::ShutdownPhase;
use crate::loss::{Bank, Cause};
use crate::progress::{Counts, Ended, Progress as Numbers};
use crate::routing::RoutingConfig;
use crate::storage::{Barrier, Fate, MAX_PENDING_FILES};
use crate::telemetry::Observation;
use std::sync::atomic::AtomicBool;

/// How often a host that waits for the writing thread looks whether it ended
/// without saying so.
const LOOK: Duration = Duration::from_millis(10);

/// Payload bytes that end a batch. The originals of a batch return together,
/// after all of it, and a synchronization or an event request waits for it.
const BATCH_BYTES: usize = 1 << 20;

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
    /// Copies beyond one each of the records that will not end any more.
    unended: AtomicU64,
}
impl Handoff {
    fn new() -> Self {
        Self {
            all_in: AtomicBool::new(false),
            drained: AtomicU64::new(CELL_PENDING),
            syncing: AtomicBool::new(false),
            sync_failed: AtomicBool::new(false),
            unended: AtomicU64::new(0),
        }
    }
}

/// Bytes both threads keep per writer and channel beside the core.
pub(in crate::logger) fn heap_bytes(
    writers: usize,
    channels: usize,
    largest: usize,
    outputs: usize,
) -> Option<usize> {
    // Each thread has its counts; the last report, and the copies of it that
    // the shutdown's two answers hold, have their ranges.
    let each = size_of::<CaptureConsumer<'_>>()
        + size_of::<(usize, Taken)>()
        + size_of::<Ended>()
        + 2 * size_of::<Counts>()
        + 3 * size_of::<ProducerRange>()
        + 2 * size_of::<usize>()
        + size_of::<u64>();
    let counts = channels
        .checked_mul(FILES * size_of::<u16>())?
        .checked_mul(outputs)?;
    // A single output is on the host's stack and takes every channel.
    let several = if outputs > 1 {
        size_of::<Output<'_>>()
            .checked_add(channels)?
            .checked_mul(outputs)?
    } else {
        0
    };
    writers
        .checked_mul(each.checked_add(counts)?)?
        .checked_add(several)?
        .checked_add(largest)
}

/// What the writing thread keeps beside that for `writers` when one of them has
/// a raw pool.
pub(in crate::logger) fn raw_bytes(writers: usize) -> Option<usize> {
    writers.checked_mul(size_of::<RawSeen>())
}

/// Files whose records may not be durable: the open one and those handed over.
const FILES: usize = MAX_PENDING_FILES + 1;

/// Records per writer and channel in each file that is not durable yet. Each
/// closed file is published for itself: a fault loses the records of that file
/// and of the open one, not those of its neighbours.
struct Unsynced {
    /// `FILES` tables of `writers * channels`; a file has the table of its
    /// sequence modulo `FILES`. A file holds at most `max_records`, 16,384.
    counts: Box<[u16]>,
    pairs: usize,
    channels: usize,
    /// The files with a table in use: `first..next`.
    first: u64,
    next: u64,
    /// The output's place among the targets of the loss counters.
    output: usize,
}
impl Unsynced {
    fn new(writers: usize, channels: usize, output: usize) -> Self {
        let pairs = writers * channels;
        Self {
            counts: vec![0; FILES * pairs].into(),
            pairs,
            channels,
            first: 0,
            next: 0,
            output,
        }
    }
    fn table(&mut self, file: u64) -> &mut [u16] {
        let at = (file % FILES as u64) as usize * self.pairs;
        &mut self.counts[at..at + self.pairs]
    }
    /// `file` is open. At most `FILES - 1` before it are undecided: the log
    /// hands no more over.
    fn follow(&mut self, file: u64, fate: impl Fn(u64) -> Fate, bank: &Bank) {
        self.decide(fate, bank);
        if self.first == self.next {
            self.first = file;
        }
        self.next = file + 1;
    }
    fn add(&mut self, file: u64, writer: usize, channel: usize) {
        let pair = writer * self.channels + channel;
        let count = &mut self.table(file)[pair];
        *count = count.saturating_add(1);
    }
    /// Take back the last record of this pair: it did not end, or not in a file.
    fn sub(&mut self, writer: usize, channel: usize) {
        let pair = writer * self.channels + channel;
        for file in (self.first..self.next).rev() {
            let count = &mut self.table(file)[pair];
            if *count > 0 {
                *count -= 1;
                return;
            }
        }
    }
    /// Everything written so far is durable.
    fn clear(&mut self) {
        for file in self.first..self.next {
            self.table(file).fill(0);
        }
    }
    /// Drop the records of durable files and count those of lost ones.
    fn decide(&mut self, fate: impl Fn(u64) -> Fate, bank: &Bank) {
        for file in self.first..self.next {
            let fate = fate(file);
            if fate == Fate::Open {
                continue;
            }
            let (channels, output) = (self.channels, self.output);
            for (pair, count) in self.table(file).iter_mut().enumerate() {
                let count = u64::from(std::mem::take(count));
                if count > 0 && fate == Fate::Lost {
                    bank.outputs(pair / channels, pair % channels, output, Cause::Sync, count);
                }
            }
            // The open file stays the last one until another follows.
            if file == self.first && file + 1 < self.next {
                self.first += 1;
            }
        }
    }
}

/// The records of a batch that failed at one output: of those it was to take,
/// all after the first `kept`.
struct Rejected {
    cause: Cause,
    kept: usize,
    /// Those up to here had been appended.
    appended: usize,
    /// Those up to here are counted.
    counted: usize,
    /// They ended (`Numbers::settle`), so they are to be counted.
    settled: bool,
}

/// Originals of one writer that wait in its ring.
struct RawSeen {
    hold: RawHold,
    /// The records at the head of the ring that `hold` counts.
    seen: usize,
}

/// Which outputs take the records of each channel.
struct Routes {
    /// Per channel and output; empty when a single output takes them all.
    table: Box<[bool]>,
    outputs: usize,
}
impl Routes {
    fn new(routing: &RoutingConfig, channels: &[StorageChannel], outputs: usize) -> Self {
        let mut table = Vec::new();
        if outputs > 1 {
            table.reserve_exact(channels.len() * outputs);
            for channel in channels {
                let id = channel.channel.channel_id;
                let route = routing.routes.iter().find(|r| r.channel_id == id);
                let to = |target: u32| route.is_some_and(|r| r.targets.contains(&target));
                table.extend((1..=outputs as u32).map(to));
            }
        }
        Self {
            table: table.into(),
            outputs,
        }
    }
    fn to(&self, channel: usize, output: usize) -> bool {
        self.table.is_empty() || self.table[channel * self.outputs + output]
    }
    /// How many copies the records of `channel` have.
    fn copies(&self, channel: usize) -> usize {
        (0..self.outputs).filter(|o| self.to(channel, *o)).count()
    }
    /// How many batches' records may wait together: where every channel goes to
    /// one of several outputs, each of them gets a batch of its own.
    fn spread(&self) -> usize {
        let widest = self.table.chunks(self.outputs);
        let widest = widest.map(|to| to.iter().filter(|to| **to).count()).max();
        (self.outputs / widest.unwrap_or(1).max(1)).max(1)
    }
}

/// One file output and what the writing thread keeps for it.
struct Output<'a> {
    log: &'a mut Log,
    status: &'a OutputStatus,
    /// Event windows of an output declared with `Retention::events`.
    marks: Option<Marks>,
    unsynced: Unsynced,
    segment: u64,
    barrier: Option<Barrier>,
    /// The running synchronization covered it just now.
    covered: bool,
    /// The batch: its place in the log, how many of its records are for this
    /// output, how many of those the log took, and why it took no more.
    start: u64,
    offered: usize,
    appended: usize,
    fault: Option<RetentionError>,
    rejected: Option<Rejected>,
}
impl<'a> Output<'a> {
    fn new(
        index: usize,
        log: &'a mut Log,
        status: &'a OutputStatus,
        marks: Option<Marks>,
        writers: usize,
        channels: usize,
        bank: &Bank,
    ) -> Option<Self> {
        let segment = log.active_boundary()?.0;
        let mut unsynced = Unsynced::new(writers, channels, index);
        unsynced.follow(segment, |_| Fate::Open, bank);
        Some(Self {
            log,
            status,
            marks,
            unsynced,
            segment,
            barrier: None,
            covered: false,
            start: 0,
            offered: 0,
            appended: 0,
            fault: None,
            rejected: None,
        })
    }

    fn begin_batch(&mut self) {
        self.start = self.log.begin_batch();
        (self.offered, self.appended, self.fault) = (0, 0, None);
    }

    /// Append one record of the batch, unless an earlier one failed.
    fn append(
        &mut self,
        record: CapturedRecord,
        payload: &[u8],
        now: u64,
        (writer, channel): (usize, usize),
        bank: &Bank,
    ) {
        self.offered += 1;
        if self.fault.is_some() {
            return;
        }
        match self.log.append_next(record, payload, now) {
            Ok(report) => {
                if report.segment != self.segment {
                    self.segment = report.segment;
                    let log = &*self.log;
                    self.unsynced.follow(self.segment, |f| log.fate(f), bank);
                }
                self.unsynced.add(self.segment, writer, channel);
                self.appended += 1;
            }
            Err(error) => self.fault = Some(error),
        }
    }

    /// Hand the batch to the file. Returns how many of its records the files
    /// hold, and why the rest, if any, failed.
    fn flush(&mut self) -> (usize, Option<FailureReason>) {
        let reason = self.fault.as_ref().map(failure);
        if reason != Some(FailureReason::IoFailure) {
            match self.log.flush() {
                Ok(()) => return (self.appended, reason),
                Err(error) => {
                    // Files closed by this batch keep their records.
                    let kept = self.log.published_since(self.start).min(self.appended);
                    let first = reason.unwrap_or_else(|| failure(&error));
                    return (kept, Some(tail_reason(first, Some(&error))));
                }
            }
        }
        let kept = self.log.published_since(self.start).min(self.appended);
        (kept, reason)
    }

    /// The file or its disk failed: this output is over, admission is not.
    fn fail(&self, flags: &Shared) {
        flags.io_failed.store(true, Ordering::Release);
        self.status.fail();
    }

    /// See what became of the files handed over, and of the rest after a fault.
    fn published(&mut self, flags: &Shared, bank: &Bank) {
        // Each failure ends a call; the files behind it have their own results.
        while self.log.poll_published().is_err() {
            self.fail(flags);
        }
        let log = &*self.log;
        self.unsynced.decide(|file| log.fate(file), bank);
    }
}

struct Writing<'a> {
    core: &'a CaptureCore,
    numbers: &'a Numbers,
    bank: &'a Bank,
    outputs: &'a mut [Output<'a>],
    routes: Routes,
    /// Batches whose records may wait together ([`Routes::spread`]).
    spread: usize,
    flags: &'a Shared,
    handoff: &'a Handoff,
    host: Sender<Command>,
    tuning: Tuning,
    origin: Instant,
    rings: Vec<CaptureConsumer<'a>>,
    /// Small records of one ring that make a batch due by themselves: half of
    /// its slots, so a small writer does not fill it before the batch is written.
    half: Box<[usize]>,
    /// The originals among the first records of each ring; none without a pool.
    raw: Box<[RawSeen]>,
    /// When the expiry of event windows was last looked at.
    expired: Instant,
    /// The ring the next batch begins with.
    first: usize,
    /// Records the next batches may still take from each ring.
    left: Box<[usize]>,
    batch: Vec<(usize, Taken)>,
    ended: Box<[Ended]>,
    joined: Vec<u8>,
    /// Since when some record is known to wait.
    held_since: Option<Instant>,
    counts: Box<[Counts]>,
    /// A synchronization is running, and no output has failed it so far.
    syncing: bool,
    sync_ok: bool,
    /// What the running synchronization covers of each writer.
    through: Box<[u64]>,
    last_sync: Instant,
    wall_checked: Instant,
}

impl<'a> Writing<'a> {
    fn new(
        core: &'a CaptureCore,
        rings: Vec<CaptureConsumer<'a>>,
        outputs: &'a mut [Output<'a>],
        routes: Routes,
        handoff: &'a Handoff,
        host: Sender<Command>,
        config: &'a Config<'_>,
    ) -> Option<Self> {
        let quotas = &config.plan.config().producers;
        let writers = rings.len();
        let largest = quotas.iter().map(|p| p.small.slot_bytes).max()?;
        let spread = routes.spread();
        let most = config.tuning.batch_records.saturating_mul(spread);
        let half = |p: &crate::config::ProducerQuota| (p.small.slots / 2).clamp(1, most);
        Some(Self {
            core,
            numbers: core.numbers()?,
            bank: core.loss_bank()?,
            outputs,
            routes,
            spread,
            flags: config.flags,
            handoff,
            host,
            tuning: config.tuning,
            origin: config.origin,
            rings,
            half: quotas.iter().map(half).collect(),
            raw: raw_seen(quotas),
            expired: Instant::now(),
            first: 0,
            left: vec![0; writers].into(),
            batch: Vec::with_capacity(writers),
            ended: vec![Ended::default(); writers].into(),
            joined: Vec::with_capacity(largest),
            held_since: None,
            counts: vec![Counts::default(); writers].into(),
            syncing: false,
            sync_ok: true,
            through: vec![0; writers].into(),
            last_sync: Instant::now(),
            wall_checked: config.origin,
        })
    }

    fn now(&self) -> u64 {
        ns(self.origin, Instant::now())
    }

    /// Records that make a batch due, whoever logged them, and end it.
    fn most(&self) -> usize {
        self.tuning.batch_records.saturating_mul(self.spread)
    }

    /// Work until the shutdown finished the files, whose publication time it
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
            self.expire_events();
            if self.handoff.all_in.load(Ordering::Acquire) {
                return self.end();
            }
            let closing = self.flags.closing.load(Ordering::Acquire);
            let since = now.saturating_duration_since(self.last_sync);
            let sync = !closing && !self.syncing && since >= self.tuning.sync_every;
            // A synchronization that is due covers what waits now, not also
            // what follows while an ordinary batch is written before it.
            let wrote = sync || self.due(now, closing);
            if sync {
                self.last_sync = now;
                self.drain()?;
                self.begin_sync();
            } else if wrote {
                self.write()?;
                #[cfg(test)]
                self.flags.pause_at(5);
            }
            self.published();
            let synced = self.syncing && self.poll_sync();
            let served = self.serve_events();
            if !wrote && !synced && !served {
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
        if closing || self.syncing {
            return wait;
        }
        idle_sleep(wait, self.tuning.sync_every, [self.last_sync], now)
    }

    /// Whether to write a batch now, of what the rings hold at this moment.
    fn due(&mut self, now: Instant, at_once: bool) -> bool {
        let batch = self.most();
        let mut all = 0usize;
        let mut full = false;
        for (writer, ring) in self.rings.iter_mut().enumerate() {
            let waiting = ring.pending_len();
            all = all.saturating_add(waiting);
            let mut small = waiting;
            if let Some(raw) = self.raw.get_mut(writer) {
                raw.hold.held += ring.raw_waiting(raw.seen, waiting);
                raw.seen = waiting;
                full |= raw.hold.held >= raw.hold.limit;
                small -= raw.hold.held;
            }
            full |= small >= self.half[writer];
            self.left[writer] = waiting.min(batch);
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

    /// Release the event windows whose hold is over. Before a batch: it may have
    /// to delete a file that only they protect.
    fn expire_events(&mut self) {
        if self.outputs.iter().all(|output| output.marks.is_none()) {
            return;
        }
        let now = Instant::now();
        if now.saturating_duration_since(self.expired) < self.tuning.sync_every {
            return;
        }
        self.expired = now;
        for output in self.outputs.iter_mut() {
            let Some(marks) = &mut output.marks else {
                continue;
            };
            if let Err(error) = marks.expire(output.log, ns(self.origin, now)) {
                if failure(&error) == FailureReason::IoFailure {
                    output.fail(self.flags);
                }
            }
        }
    }

    /// Answer the event requests that wait. Returns whether there was one.
    fn serve_events(&mut self) -> bool {
        let origin = self.origin;
        let mut any = false;
        for output in self.outputs.iter_mut() {
            let Some(marks) = &mut output.marks else {
                continue;
            };
            let mut broken = false;
            let clock = || ns(origin, Instant::now());
            any |= marks.serve(output.log, clock, |error| {
                broken |= failure(error) == FailureReason::IoFailure;
            });
            if broken {
                output.fail(self.flags);
            }
        }
        any
    }

    /// Write one batch: at most `batch_records` of the `left` records for any
    /// output, of all rings together, until they have [`BATCH_BYTES`], and of
    /// one writer's originals no more than make a batch due. Each batch begins with the next
    /// ring, so one that is always full does not keep the others waiting. A
    /// record leaves its ring only after it ended at every output.
    fn write(&mut self) -> Result<(), ReadError> {
        #[cfg(feature = "profiling")]
        let _span = {
            use crate::profiling::{Section, record, span};
            // A synchronization writes what it finds without a wait.
            let held = self.held_since.map_or(Duration::ZERO, |t| t.elapsed());
            record(
                Section::BatchHold,
                u64::try_from(held.as_nanos()).unwrap_or(u64::MAX),
            );
            span(Section::BatchWrite)
        };
        self.expire_events();
        let now = self.now();
        self.outputs.iter_mut().for_each(Output::begin_batch);
        // The records' copies beyond one each, and whether an output has enough.
        let (mut extra, mut ends) = (0u64, false);
        self.batch.clear();
        let writers = self.rings.len();
        let (mut records, mut bytes) = (self.most(), BATCH_BYTES);
        for offset in 0..writers {
            let writer = (self.first + offset) % writers;
            if records == 0 || bytes == 0 {
                break;
            }
            if self.left[writer] == 0 {
                continue;
            }
            let raw = self.raw.get(writer).map_or(0, |raw| raw.hold.limit);
            let mut room = Room {
                records: self.left[writer].min(records),
                bytes,
                raw,
            };
            let limit = self.tuning.batch_records;
            let Self {
                core,
                bank,
                outputs,
                routes,
                ..
            } = self;
            let taken =
                self.rings[writer].read_batch(&mut room, &mut self.joined, |record, payload| {
                    // Admission takes registered channels only.
                    let channel = core.channel_index(record.metadata.channel_id).unwrap_or(0);
                    let mut copies = 0u64;
                    for (index, output) in outputs.iter_mut().enumerate() {
                        if routes.to(channel, index) {
                            output.append(record, payload, now, (writer, channel), bank);
                            copies += 1;
                            ends |= output.offered >= limit;
                        }
                    }
                    extra += copies.saturating_sub(1);
                    !ends
                })?;
            records -= taken.records;
            bytes = room.bytes;
            self.left[writer] -= taken.records;
            if let Some(seen) = self.raw.get_mut(writer) {
                seen.taken(taken.records, raw - room.raw);
            }
            self.batch.push((writer, taken));
            if ends || self.outputs.iter().all(|output| output.fault.is_some()) {
                break;
            }
        }
        self.first = (self.first + 1) % writers;
        self.ended.fill(Ended::default());
        for &(writer, taken) in &self.batch {
            self.ended[writer].records = taken.records as u64;
        }
        for index in 0..self.outputs.len() {
            let output = &mut self.outputs[index];
            if output.offered == 0 {
                continue;
            }
            if let (kept, Some(reason)) = output.flush() {
                self.reject(index, kept, reason);
            }
        }
        #[cfg(feature = "profiling")]
        {
            use crate::profiling::{Counter, add};
            for output in self.outputs.iter().filter(|o| o.offered > 0) {
                add(Counter::FileBatches, 1);
                add(Counter::FileBatchRecords, output.offered as u64);
            }
        }
        #[cfg(test)]
        self.flags.pause_at(1);
        self.numbers.settle(&self.ended, extra);
        for rejected in self.outputs.iter_mut().filter_map(|o| o.rejected.as_mut()) {
            rejected.settled = true;
        }
        #[cfg(test)]
        self.flags.pause_at(2);
        self.count_rejected();
        for &(writer, taken) in &self.batch {
            self.rings[writer].release_batch(taken)?;
        }
        self.held_since = None;
        Ok(())
    }

    /// Show `each` the batch's records for output `index`, which are still in
    /// their rings: the place among them, the writer and the channel.
    fn each_offered(&mut self, index: usize, mut each: impl FnMut(&mut Output<'a>, [usize; 3])) {
        let mut at = 0;
        for &(writer, taken) in &self.batch {
            self.rings[writer].each_waiting(taken.records, |record| {
                let channel = self.core.channel_index(record.metadata.channel_id);
                let channel = channel.unwrap_or(0);
                if self.routes.to(channel, index) {
                    each(&mut self.outputs[index], [at, writer, channel]);
                    at += 1;
                }
            });
        }
    }

    /// Of the batch's records for output `index` those after the first `kept`
    /// failed. They are counted by cause once they ended: a panic before that
    /// leaves them unconfirmed.
    fn reject(&mut self, index: usize, kept: usize, reason: FailureReason) {
        let output = &mut self.outputs[index];
        let cause = if reason == FailureReason::IoFailure {
            output.fail(self.flags);
            Cause::Io
        } else {
            Cause::Adapter
        };
        output.rejected = Some(Rejected {
            cause,
            kept,
            appended: output.appended,
            counted: 0,
            settled: false,
        });
        let mut ended = std::mem::take(&mut self.ended);
        self.each_offered(index, |_, [at, writer, _]| {
            ended[writer].failed += u64::from(at >= kept);
        });
        self.ended = ended;
    }

    /// Count the failed records of the batch, which are still in their rings,
    /// from where an interrupted call stopped.
    fn count_rejected(&mut self) {
        let bank = self.bank;
        for index in 0..self.outputs.len() {
            if !(self.outputs[index].rejected.as_ref()).is_some_and(|r| r.settled) {
                continue;
            }
            self.each_offered(index, |output, [at, writer, channel]| {
                let Some(rejected) = &mut output.rejected else {
                    return;
                };
                if at >= rejected.kept.max(rejected.counted) {
                    rejected.counted = at + 1;
                    bank.output(writer, channel, index, rejected.cause);
                    output.status.records_failed(1);
                    if at < rejected.appended {
                        output.unsynced.sub(writer, channel);
                    }
                }
            });
            self.outputs[index].rejected = None;
        }
    }

    fn published(&mut self) {
        for output in self.outputs.iter_mut() {
            output.published(self.flags, self.bank);
        }
    }

    /// Write every record the rings hold now, however many follow.
    fn drain(&mut self) -> Result<(), ReadError> {
        for (ring, left) in self.rings.iter_mut().zip(&mut self.left) {
            *left = ring.pending_len();
        }
        while self.left.iter().any(|left| *left > 0) {
            self.write()?;
        }
        Ok(())
    }

    /// Begin to synchronize what is written.
    fn begin_sync(&mut self) {
        let now = self.now();
        for output in self.outputs.iter_mut() {
            // Capacity leaves the cumulative counters for the next observation.
            if let Err(error) = output.log.checkpoint(now) {
                if !matches!(error, RetentionError::Capacity | RetentionError::EventQuota) {
                    output.fail(self.flags);
                }
            }
            output.barrier = Some(output.log.barrier());
        }
        for (through, ring) in self.through.iter_mut().zip(&self.rings) {
            *through = ring.last_released();
        }
        (self.syncing, self.sync_ok) = (true, true);
    }

    /// Carry the running synchronization on. Returns whether it is over; if not
    /// a file is still being published, and it is to be called again. A record
    /// counts as synchronized once every output is.
    fn poll_sync(&mut self) -> bool {
        for output in self.outputs.iter_mut() {
            let Some(barrier) = output.barrier.as_mut() else {
                continue;
            };
            match output.log.synchronize(barrier) {
                Ok(()) => {
                    if output.log.is_synchronized() {
                        // Also what was written since it began.
                        output.unsynced.clear();
                    }
                    output.covered = true;
                }
                Err(StorageError::Busy) => continue,
                Err(_) => {
                    output.fail(self.flags);
                    self.handoff.sync_failed.store(true, Ordering::Release);
                    self.sync_ok = false;
                    output.published(self.flags, self.bank);
                }
            }
            output.barrier = None;
        }
        let over = self.outputs.iter().all(|output| output.barrier.is_none());
        if over && std::mem::take(&mut self.syncing) && self.sync_ok {
            if self.outputs.iter().all(|o| o.log.is_synchronized()) {
                for (through, ring) in self.through.iter_mut().zip(&self.rings) {
                    *through = ring.last_released();
                }
            }
            self.numbers.synchronized(&self.through);
        }
        let now = self.now();
        for output in self.outputs.iter_mut() {
            if std::mem::take(&mut output.covered) {
                output.status.synced(now);
            }
        }
        over
    }

    /// The shutdown: the last records, the last synchronization and, once the
    /// host reported on those, the end of the files.
    fn end(&mut self) -> Result<Option<Instant>, ReadError> {
        self.drain()?;
        self.begin_sync();
        self.handoff.syncing.store(true, Ordering::Release);
        while !self.poll_sync() {
            std::thread::sleep(self.tuning.idle_wait);
        }
        self.handoff.syncing.store(false, Ordering::Release);
        // After a fault files may still be on their way.
        for output in self.outputs.iter_mut() {
            if output.log.wait_published().is_err() {
                output.fail(self.flags);
            }
        }
        self.published();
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
        let now = self.now();
        for output in self.outputs.iter_mut() {
            #[cfg(test)]
            let injected = {
                let target = output.unsynced.output as u64 + 1;
                self.flags.fail_finish.load(Ordering::Acquire) == target
            };
            #[cfg(not(test))]
            let injected = false;
            if output.log.finish(now).is_err() || injected {
                output.fail(self.flags);
            }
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
        for output in self.outputs.iter_mut() {
            // Event requests are answered `Closing` from here on.
            output.marks = None;
            // Nobody may wait for a file whose deletion was interrupted.
            output.log.store_mut().abandon_deletion();
        }
        // Admission calls never wait: those running end soon, and what they
        // accepted is in the rings then.
        while self.numbers.active_calls() > 0 {
            std::thread::sleep(self.tuning.idle_wait);
        }
        let counted = catch_unwind(AssertUnwindSafe(|| {
            self.count_rejected();
            self.numbers.read(&mut self.counts);
            let mut unended = 0;
            for (writer, (ring, count)) in self.rings.iter_mut().zip(&self.counts).enumerate() {
                ring.each_waiting(usize::MAX, |record| {
                    let sequence = record.receipt.accepted_seq;
                    if sequence <= count.written.settled {
                        return;
                    }
                    let channel = self.core.channel_index(record.metadata.channel_id);
                    let channel = channel.unwrap_or(0);
                    unended += self.routes.copies(channel).saturating_sub(1) as u64;
                    for (index, output) in self.outputs.iter_mut().enumerate() {
                        if !self.routes.to(channel, index) {
                            continue;
                        }
                        self.bank.output(writer, channel, index, Cause::Unconfirmed);
                        if sequence <= output.log.appended_through(writer) {
                            output.unsynced.sub(writer, channel);
                        }
                    }
                });
            }
            self.handoff.unended.store(unended, Ordering::Release);
        }));
        debug_assert!(counted.is_ok());
        // Every record is settled for the host's report, which waits for no
        // disk. The files handed over still decide what is a `Sync` loss.
        self.tell_drained();
        let decided = catch_unwind(AssertUnwindSafe(|| {
            for output in self.outputs.iter_mut() {
                let _ = output.log.wait_published();
                let log = &*output.log;
                // This thread synchronizes nothing more.
                let fate = |file| match log.fate(file) {
                    Fate::Durable => Fate::Durable,
                    Fate::Open | Fate::Lost => Fate::Lost,
                };
                output.unsynced.decide(fate, self.bank);
            }
        }));
        debug_assert!(decided.is_ok());
    }
}

impl RawSeen {
    /// A batch took the first `records` of the ring, `raw` of them originals.
    fn taken(&mut self, records: usize, raw: usize) {
        if records < self.seen {
            self.seen -= records;
            self.hold.held -= raw;
        } else {
            self.seen = 0;
            self.hold.held = 0;
        }
    }
}

/// One [`RawSeen`] per writer, or none when no writer has a raw pool.
fn raw_seen(quotas: &[crate::config::ProducerQuota]) -> Box<[RawSeen]> {
    let holds = raw_holds(quotas, 1).into_vec().into_iter();
    holds.map(|hold| RawSeen { hold, seen: 0 }).collect()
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
    counts: std::cell::RefCell<Box<[Counts]>>,
}
impl Books<'_> {
    /// The totals, and the ranges no synchronization covered, at one moment.
    /// `closed`: no further record will end. Nor will one once the writing
    /// thread told that it is through, which it does after a panic too.
    fn read(&self, closed: bool, mut range: impl FnMut(ProducerRange)) -> CompletionTotals {
        let over = closed || self.handoff.drained.load(Ordering::Acquire) != CELL_PENDING;
        let mut counts = self.counts.borrow_mut();
        // Copies beyond one a record: of those that ended, and of the others
        // once it is known that they never will.
        let extra = self.numbers.read(&mut counts);
        let mut totals = CompletionTotals::default();
        let mut settled = 0;
        for (id, count) in (0u32..).zip(counts.iter()) {
            totals.records += count.accepted;
            settled += count.written.settled;
            totals.failed += count.written.failed;
            totals.pending += count.pending();
            count.unconfirmed(id).into_iter().for_each(&mut range);
        }
        totals.complete = settled + extra - totals.failed;
        totals.assigned = totals.records + extra;
        if over {
            let unended = self.handoff.unended.load(Ordering::Acquire);
            totals.unknown = std::mem::take(&mut totals.pending) + unended;
            totals.assigned += unended;
        }
        totals
    }
    /// What the last [`report`](Self::report), which is no success, names: its
    /// `unsynced` ranges. If there are none and an output `failed`, the records
    /// are synchronized in a file that could not be published: then all, as on
    /// the ledger's path.
    fn unconfirmed(&self, unsynced: Vec<ProducerRange>, failed: bool) -> Vec<ProducerRange> {
        if !failed || !unsynced.is_empty() {
            return unsynced;
        }
        // Those `report` read: calls still running may add records since.
        let counts = self.counts.borrow();
        let ranges = (0u32..)
            .zip(counts.iter())
            .map(|(producer_id, count)| ProducerRange {
                producer_id,
                first: 1,
                last: count.accepted,
            });
        ranges.filter(|range| range.last > 0).collect()
    }
    /// The core's part of a report, `closed` once every record ended, and its
    /// unconfirmed ranges.
    /// `raw_loaned`: the originals the applications hold.
    fn report(
        &self,
        closed: bool,
        deadline_elapsed: bool,
        raw_loaned: usize,
    ) -> (ShutdownReport, Vec<ProducerRange>) {
        let mut ranges = Vec::with_capacity(self.counts.borrow().len());
        let totals = self.read(closed, |range| ranges.push(range));
        let report = ShutdownReport {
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
            raw_loaned,
            raw_in_use: 0,
            raw_queued: 0,
            raw_return_pending: 0,
            producer_calls: self.numbers.active_calls(),
            sync_in_flight: usize::from(self.handoff.syncing.load(Ordering::Acquire)),
            sync_failed: self.handoff.sync_failed.load(Ordering::Acquire),
        };
        (report, ranges)
    }
}

/// What the outputs were declared with.
pub(super) struct Declared<'a> {
    pub(super) routing: &'a RoutingConfig,
    pub(super) marks: Vec<Option<Marks>>,
}

/// The host thread's work for such a logger: `run` of the other write path.
pub(super) fn run(
    core: &CaptureCore,
    reads: &mut [ReadState],
    mailboxes: &mut [rtrb::Consumer<Owned>],
    Declared { routing, marks }: Declared<'_>,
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
    let count = config.outputs.len();
    let budget = WriterBudget::unrouted(
        core.session_id(),
        core.revision(),
        producers,
        count,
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
        |target| {
            Ok(match target {
                1 => budget.clone(),
                _ => budget.also_for(target),
            })
        },
        config,
        deletions.as_ref().map(|(files, _)| files),
    )?;
    let rings = reads
        .iter_mut()
        .enumerate()
        .map(|(id, read)| core.consumer(id, read))
        .collect();
    let handoff = Handoff::new();
    let cells = [AtomicU64::new(CELL_PENDING)];
    let result = (|| {
        let bank = core.loss_bank().ok_or(StartError::InvalidBudget)?;
        let mut parts = logs.iter_mut().zip(&config.flags.outputs).zip(marks);
        let mut output = |index: usize| {
            let ((log, status), marks) = parts.next().ok_or(StartError::InvalidOutputs)?;
            let channels = config.channels.len();
            Output::new(index, log, status, marks, producers, channels, bank)
                .ok_or(StartError::InvalidBudget)
        };
        let (mut single, mut several);
        let outputs: &mut [Output<'_>] = if count == 1 {
            single = [output(0)?];
            &mut single
        } else {
            several = Vec::with_capacity(count);
            for index in 0..count {
                several.push(output(index)?);
            }
            &mut several
        };
        let routes = Routes::new(routing, config.channels, count);
        let mut writing = Writing::new(core, rings, outputs, routes, &handoff, wake, config)
            .ok_or(StartError::InvalidBudget)?;
        let books = Books {
            numbers: writing.numbers,
            handoff: &handoff,
            counts: vec![Counts::default(); producers].into_boxed_slice().into(),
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
                    let failed = |w: &mut Writing<'_>| {
                        w.outputs.iter_mut().for_each(|o| o.marks = None);
                        w.outputs.iter().any(|o| o.status.is_failed())
                    };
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
            let (core_report, unsynced) = books.report(true, drained_at >= ordered.deadline, 0);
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
                    let ranges = |failed| books.unconfirmed(unsynced.clone(), failed);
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

/// Serve the logger until its records ended in a shutdown and no original is
/// lent any more. Returns the shutdown's state and when that was.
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
    // The records ended while the application still held an original.
    let mut lent = false;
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
                    let totals = Observation::Observed(books.read(false, |_| ()));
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
            // No call can take one after its admission closed and `all_in`.
            let loaned = core.raw_loaned();
            if loaned == 0 && drained != CELL_PENDING && !lent {
                let at = Duration::from_nanos(drained - CELL_AT);
                return (state, config.origin + at);
            }
            if loaned == 0 && (gone || drained != CELL_PENDING) {
                return (state, now);
            }
            lent |= drained != CELL_PENDING;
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
                    let (core_report, unsynced) = books.report(false, true, loaned);
                    let ranges = |failed| books.unconfirmed(unsynced, failed);
                    let report = facade_report(core_report, ranges, mailboxes, config, files, None);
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
    use crate::logger::{Budget, EventWindow, Retention, WriterQuota};
    use crate::pool::RawRecordOutcome;

    const SLOT: usize = 8192;
    /// Payloads above `SLOT` are originals.
    const RAW: usize = 100_000;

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
            vec![RAW, 5, RAW - 1, SLOT, SLOT + 1, 0, RAW],
            large(3),
            vec![SLOT + 1; 8],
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
        derived_for(direct, Retention::ring(256 << 20))
    }

    fn derived_for(direct: bool, retention: Retention) -> budget::Derived {
        let mut d = budget::derive(
            &Budget::new()
                .memory_bytes(64 << 20)
                .sync_every(Duration::from_secs(60))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, SLOT).with_raw(16, RAW)),
            &[None],
            &channels(),
            &vec![crate::logger::output::Selection::files(vec![1]); 2],
            &[retention],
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
            if size > SLOT {
                let importance = metadata.importance.unwrap();
                let mut loan = producer.try_acquire(size, importance).unwrap();
                loan.payload_mut().copy_from_slice(&payload);
                let outcome = producer.try_record_raw(metadata, loan).unwrap();
                assert!(matches!(outcome, RawRecordOutcome::Accepted(_)));
                continue;
            }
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
            let flags = Shared::new(
                1,
                false,
                Duration::from_secs(1),
                crate::logger::WritePath::Dispatched,
            );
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

    /// A writing thread's state without the thread: the test takes its steps.
    fn with_writing(
        temp: &Temp,
        deletions: Option<&Deletions>,
        loss_reports: bool,
        test: impl FnOnce(&mut Writing<'_>, &mut Producer<'_>, &CaptureCore),
    ) {
        with_writing_of(temp, derived(true), deletions, loss_reports, test);
    }

    fn with_writing_of(
        temp: &Temp,
        d: budget::Derived,
        deletions: Option<&Deletions>,
        loss_reports: bool,
        test: impl FnOnce(&mut Writing<'_>, &mut Producer<'_>, &CaptureCore),
    ) {
        let plan = SessionBuilder::new(d.session.clone())
            .validate(&d.platform)
            .unwrap();
        let configs: Vec<_> = channels().iter().map(|c| c.channel).collect();
        let mut owner = CaptureOwner::new(&plan, 42, 1, &configs).unwrap();
        owner.enable_numbers(vec![1]).unwrap();
        owner.enable_config_updates(&d.routing).unwrap();
        let (core, mut writes, mut reads) = owner.into_parts();
        let mut producer = core.producer(0, &mut writes[0]);
        let bytes = core.output_bytes();
        let loss = core.loss_bank().filter(|_| loss_reports).cloned();
        let budget = WriterBudget::unrouted(42, 1, 1, 1, bytes, loss).unwrap();
        let flags = Shared::new(
            1,
            false,
            Duration::from_secs(1),
            crate::logger::WritePath::Dispatched,
        );
        let probe: Probe = Box::new(|| Ok(u64::MAX));
        let store = FileStore::new(&temp.0, &budget, probe).unwrap();
        let mut store = OutputStore::new(store, &d.retention[0], deletions);
        store.disk = Some((Arc::clone(&flags.disk), 1));
        let mut log =
            SegmentLog::new(budget, d.writer, channels(), d.retention[0], store, 0).unwrap();
        let handoff = Handoff::new();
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
        let (_requests, work) = mpsc::channel();
        let marks = d.events[0].map(|spec| Marks::new(spec, work));
        let bank = core.loss_bank().unwrap();
        let output = Output::new(0, &mut log, &flags.outputs[0], marks, 1, 2, bank);
        let mut outputs = [output.unwrap()];
        let routes = Routes::new(&d.routing, &channels(), 1);
        let mut writing =
            Writing::new(&core, rings, &mut outputs, routes, &handoff, host, &config).unwrap();
        test(&mut writing, &mut producer, &core);
    }

    fn read_counts(core: &CaptureCore) -> Counts {
        let mut counts = [Counts::default()];
        core.numbers().unwrap().read(&mut counts);
        counts[0]
    }

    fn straight_from_the_ring(temp: &Temp) {
        // Loss reports carry the time of day: neither file has any.
        with_writing(temp, None, false, |writing, producer, core| {
            let mut count = 0;
            for (at, sizes) in batches().iter().enumerate() {
                reconfigure(at, core.config_updates().unwrap(), producer);
                submit(producer, sizes, &mut count);
                writing.drain().unwrap();
                assert_eq!(writing.rings[0].pending_len(), 0);
            }
            let counts = read_counts(core);
            assert_eq!((counts.complete(), counts.pending()), (count, 0));
            let now = writing.now();
            writing.outputs[0].log.finish(now).unwrap();
        });
    }

    /// The budget names what both threads hold, a shutdown's three lists of
    /// ranges included.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn the_budget_covers_what_the_threads_hold() {
        let temp = Temp::new();
        with_writing(&temp, None, false, |w, _, core| {
            let writing = w.rings.capacity() * size_of::<CaptureConsumer<'_>>()
                + size_of_val(&*w.half)
                + size_of_val(&*w.left)
                + size_of_val(&*w.raw)
                + w.batch.capacity() * size_of::<(usize, Taken)>()
                + size_of_val(&*w.ended)
                + w.joined.capacity()
                + size_of_val(&*w.counts)
                + size_of_val(&*w.outputs[0].unsynced.counts)
                + size_of_val(&*w.through);
            let books = Books {
                numbers: w.numbers,
                handoff: w.handoff,
                counts: vec![Counts::default(); core.producers()]
                    .into_boxed_slice()
                    .into(),
            };
            let (_, ranges) = books.report(false, false, 0);
            let host = size_of_val(&**books.counts.borrow())
                + 3 * ranges.capacity() * size_of::<ProducerRange>();
            let raw = raw_bytes(1).unwrap();
            assert_eq!(heap_bytes(1, 2, SLOT, 1), Some(writing + host - raw));
        });
    }

    /// Several outputs cost their tables, their states and the routes. A channel
    /// without a selection goes to each of them, and batches of channels that go
    /// to one output each may wait together.
    #[test]
    fn several_outputs_have_routes_and_books_of_their_own() {
        let routing = |targets: [&[u32]; 2]| RoutingConfig {
            routes: [2, 1]
                .map(|channel_id| crate::routing::Route {
                    channel_id,
                    targets: targets[channel_id as usize - 1].to_vec(),
                    observe: None,
                })
                .into(),
            ..derived(true).routing
        };
        let routes = |targets, outputs| Routes::new(&routing(targets), &channels(), outputs);
        let one = routes([&[1], &[1]], 1);
        assert_eq!((one.table.len(), one.copies(1), one.spread()), (0, 1, 1));
        let split = routes([&[1], &[2]], 2);
        assert_eq!(split.table[..], [true, false, false, true]);
        assert_eq!((split.copies(0), split.spread()), (1, 2));
        let both = routes([&[1, 2], &[2]], 2);
        assert_eq!(both.table[..], [true, true, false, true]);
        assert_eq!((both.copies(0), both.copies(1), both.spread()), (2, 1, 1));
        assert_eq!(routes([&[1, 3], &[2]], 4).spread(), 2);
        let books = Unsynced::new(3, 2, 1);
        let of = |outputs| heap_bytes(3, 2, SLOT, outputs).unwrap();
        let state = size_of::<Output<'_>>() + size_of_val(&*books.counts);
        assert_eq!(
            of(2) - of(1),
            state + size_of::<Output<'_>>() + size_of_val(&*both.table)
        );
    }

    /// A window whose hold is over does not keep a file from the batch that has
    /// to delete it: the expiry is looked at first, whoever writes the batch.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn expired_protection_is_released_before_a_batch_rotates() {
        let temp = Temp::new();
        let window = EventWindow::new(Duration::from_secs(60), Duration::ZERO)
            .hold(Duration::from_millis(50))
            .limits(1, 128 << 20);
        let mut d = derived_for(true, Retention::ring(256 << 20).events(window));
        d.writer.max_records = 1;
        d.retention[0].max_segments = 2;
        let (deletions, _work) = Deletions::new();
        with_writing_of(
            &temp,
            d,
            Some(&deletions),
            true,
            |writing, producer, core| {
                let mut count = 0;
                submit(producer, &[8, 8], &mut count);
                writing.drain().unwrap();
                let now = writing.now();
                let output = &mut writing.outputs[0];
                let marks = output.marks.as_mut().unwrap();
                marks.mark(output.log, 1, now, now).unwrap();
                std::thread::sleep(Duration::from_millis(60));
                writing.tuning.sync_every = Duration::ZERO;
                submit(producer, &[8], &mut count);
                writing.drain().unwrap();
                assert_eq!(read_counts(core).written.failed, 0);
                let closed = writing.outputs[0].log.segments().iter().map(|s| s.sequence);
                assert_eq!(closed.collect::<Vec<_>>(), [1]);
            },
        );
    }

    /// One batch takes half of a writer's originals, and no more bytes than
    /// `BATCH_BYTES` and the record that crosses it. What it leaves is counted.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_batch_ends_with_its_originals_or_its_bytes() {
        let temp = Temp::new();
        with_writing(&temp, None, true, |writing, producer, core| {
            let mut count = 0;
            let ended = |core| read_counts(core).complete();
            let sizes = [[RAW; 13].as_slice(), &[8; 5]].concat();
            submit(producer, &sizes, &mut count);
            // Half of the 16 slots is 8.
            for (ends, held, seen) in [(8, 5, 10), (18, 0, 0)] {
                assert!(writing.due(Instant::now(), true));
                writing.write().unwrap();
                assert_eq!(ended(core), ends);
                assert_eq!(
                    (writing.raw[0].hold.held, writing.raw[0].seen),
                    (held, seen)
                );
            }
            assert_eq!(core.raw_loaned(), 0);
            submit(producer, &[RAW; 16], &mut count);
            writing.drain().unwrap();
            // Small records of one ring, limited by their bytes.
            writing.tuning.batch_records = 1000;
            writing.raw[0].hold.limit = 16;
            submit(producer, &[RAW; 16], &mut count);
            let before = ended(core);
            assert!(writing.due(Instant::now(), false));
            writing.write().unwrap();
            assert_eq!(ended(core) - before, BATCH_BYTES.div_ceil(RAW) as u64);
            writing.drain().unwrap();
            assert_eq!(read_counts(core).pending(), 0);
        });
    }

    /// Output losses by cause: `Io`, `Sync`, `Unconfirmed`.
    fn losses(core: &CaptureCore) -> [u64; 3] {
        let counters = core.loss_tracking().unwrap();
        [Cause::Io, Cause::Sync, Cause::Unconfirmed].map(|cause| {
            (0..counters.len())
                .filter_map(|i| counters.get(i))
                .filter(|row| row.target.is_some() && row.cause == cause)
                .map(|row| row.count)
                .sum()
        })
    }

    /// The second closed file cannot be published; the ones around it were. Its
    /// records are lost, and those of the open file: whoever sees the results
    /// first, this thread's look, a synchronization or the wait at the end, and
    /// whether the other thread published the files or this one does.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_failed_publication_loses_that_file_and_the_open_one() {
        for (seen_by, helped) in ["look", "synchronization", "wait"]
            .into_iter()
            .flat_map(|by| [(by, false), (by, true)])
        {
            let temp = Temp::new();
            let (deletions, work) = Deletions::new();
            let hooks = Arc::default();
            with_writing(&temp, Some(&deletions), true, |writing, producer, core| {
                let mut directories = Vec::new();
                collect_directories(&temp.0, &mut directories);
                let directory = directories.pop().unwrap();
                std::fs::write(directory.join("1.mcap"), []).unwrap();
                let mut count = 0;
                for _ in 0..7 {
                    submit(producer, &[8; 50], &mut count);
                    writing.drain().unwrap();
                }
                if helped {
                    std::thread::scope(|scope| {
                        let files = deletions.clone();
                        let helper = DeletionThread::spawn(scope, files, work, Arc::clone(&hooks));
                        let mut helper = helper.unwrap();
                        while !helper.poll_stopped() {
                            std::thread::yield_now();
                        }
                    });
                } else {
                    // Nobody publishes behind this thread: it does it when asked.
                    drop(work);
                }
                match seen_by {
                    "look" => {}
                    "synchronization" => {
                        writing.begin_sync();
                        while !writing.poll_sync() {}
                    }
                    _ => {
                        let _ = writing.outputs[0].log.wait_published();
                    }
                }
                writing.published();
                let published = std::fs::read_dir(&directory).unwrap().filter(|entry| {
                    let entry = entry.as_ref().unwrap();
                    let named = entry.path().extension().is_some_and(|x| x == "mcap");
                    named && entry.metadata().unwrap().len() > 0
                });
                let durable = 100 * published.count() as u64;
                // Where files are published at once, the batch that closed the
                // second one found the failure, and the rest is `Io`.
                let kept = read_counts(core).complete();
                assert!(kept > durable, "{seen_by} {helped}");
                assert!(durable == 200 || !cfg!(target_os = "linux"), "{durable}");
                let expected = [350 - kept, kept - durable, 0];
                assert_eq!(losses(core), expected, "{seen_by} {helped}");
            });
        }
    }

    fn collect_directories(at: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.push(path.clone());
                collect_directories(&path, out);
            }
        }
    }

    /// A panic around the moment a batch ends whose tail failed: each record is
    /// counted once, by its cause if it ended and as unconfirmed if not.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_panic_in_a_batch_with_failed_records_counts_each_once() {
        // Before the batch's records count as ended, and right after.
        for (place, ended) in [(3, false), (4, true)] {
            let temp = Temp::new();
            with_writing(&temp, None, true, |writing, producer, core| {
                let mut count = 0;
                submit(producer, &[8; 60], &mut count);
                writing.drain().unwrap();
                // The next batch fills the first file, which is published; the
                // second one fails.
                writing.flags.disk.sound_files.store(1, Ordering::Release);
                writing
                    .flags
                    .disk
                    .fail_writes
                    .store(true, Ordering::Release);
                submit(producer, &[8; 64], &mut count);
                writing.flags.pause.store(place, Ordering::Release);
                let panicked = catch_unwind(AssertUnwindSafe(|| writing.drain()));
                assert!(panicked.is_err());
                writing.abandon();
                let counts = read_counts(core);
                assert_eq!(counts.accepted, 124);
                if ended {
                    assert_eq!((counts.complete(), counts.pending()), (100, 0));
                    assert_eq!(losses(core), [24, 0, 0]);
                    let status = writing.flags.health(0, Duration::MAX);
                    assert_eq!(status.outputs[0].failed_records, 24);
                } else {
                    assert_eq!((counts.complete(), counts.pending()), (60, 64));
                    assert_eq!(losses(core), [0, 0, 64]);
                }
            });
        }
    }

    /// A record that did not end is taken from the newest file that has one of
    /// its writer and channel: a batch can end one file and begin the next.
    #[test]
    fn unsynchronized_records_are_kept_by_file() {
        let bank = Bank::new(1, 2, vec![1, 2], vec![1]);
        let lost = |bank: &Bank| -> u64 {
            let row = |i| crate::loss::Counters { bank }.get(i).unwrap();
            (0..bank.len()).map(row).map(|row| row.count).sum()
        };
        let mut unsynced = Unsynced::new(2, 2, 0);
        let open = |_| Fate::Open;
        unsynced.follow(7, open, &bank);
        unsynced.add(7, 1, 0);
        unsynced.add(7, 1, 0);
        unsynced.add(7, 0, 1);
        unsynced.follow(8, open, &bank);
        unsynced.add(8, 1, 0);
        // The last two of that pair: one in each file.
        unsynced.sub(1, 0);
        unsynced.sub(1, 0);
        unsynced.follow(9, open, &bank);
        for _ in 0..4 {
            unsynced.add(9, 0, 0);
        }
        // The file in the middle is decided before the first one.
        let middle = |file| if file == 8 { Fate::Lost } else { Fate::Open };
        unsynced.decide(middle, &bank);
        assert_eq!(lost(&bank), 0, "both of its records were taken back");
        let first = |file| if file == 7 { Fate::Lost } else { Fate::Open };
        unsynced.decide(first, &bank);
        assert_eq!(lost(&bank), 2);
        unsynced.decide(|_| Fate::Lost, &bank);
        assert_eq!(lost(&bank), 6);
        // Every table is used again, and empty when it is.
        for file in 10..10 + 2 * FILES as u64 {
            let before = |f: u64| {
                if f + 4 < file {
                    Fate::Durable
                } else {
                    Fate::Open
                }
            };
            unsynced.follow(file, before, &bank);
            unsynced.add(file, 1, 1);
        }
        unsynced.clear();
        unsynced.decide(|_| Fate::Lost, &bank);
        assert_eq!(lost(&bank), 6);
    }

    /// RV-601: a call that was running at the deadline has its record accepted
    /// while the report is made. The report's failed output names the records
    /// of its totals, not that one.
    #[test]
    fn a_record_accepted_meanwhile_is_in_no_part_of_the_report() {
        let numbers = Numbers::new(2);
        let handoff = Handoff::new();
        let books = Books {
            numbers: &numbers,
            handoff: &handoff,
            counts: vec![Counts::default(); 2].into_boxed_slice().into(),
        };
        numbers.accept(0, 3);
        let three = Ended {
            records: 3,
            failed: 0,
        };
        numbers.settle(&[three, Ended::default()], 0);
        numbers.synchronized(&[3, 0]);
        let (report, unsynced) = books.report(false, true, 0);
        numbers.accept(0, 4);
        numbers.accept(1, 1);
        assert_eq!((report.totals.records, unsynced.len()), (3, 0));
        let named = books.unconfirmed(unsynced, true);
        let first = ProducerRange {
            producer_id: 0,
            first: 1,
            last: 3,
        };
        assert_eq!(named, [first]);
    }

    /// The totals and the ranges of one report come from one moment, whatever
    /// the other threads do meanwhile.
    #[test]
    fn a_report_shows_one_moment() {
        const RECORDS: u64 = if cfg!(miri) { 200 } else { 200_000 };
        let numbers = Numbers::new(1);
        let handoff = Handoff::new();
        let books = Books {
            numbers: &numbers,
            handoff: &handoff,
            counts: vec![Counts::default()].into_boxed_slice().into(),
        };
        std::thread::scope(|threads| {
            let writing = threads.spawn(|| {
                for n in 1..=RECORDS {
                    numbers.accept(0, n);
                    let ended = Ended {
                        records: 1,
                        failed: 0,
                    };
                    numbers.settle(&[ended], 0);
                    numbers.synchronized(&[n]);
                }
            });
            while !writing.is_finished() {
                let (report, ranges) = books.report(false, false, 0);
                let r = report.required;
                assert_eq!(r.records, r.complete + r.pending);
                match ranges[..] {
                    [] => assert_eq!(r.pending, 0),
                    [range] => {
                        assert_eq!(range.last, r.records);
                        assert!(range.last - range.first + 1 >= r.pending);
                    }
                    _ => unreachable!(),
                }
            }
        });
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
