//! Optional local loss summary of the network output (MS-013 C1, §5.4,
//! TASK-050 S5; Human decision 2026-11-30 option A: time intervals).
//!
//! The host samples the published loss counters (L1 exact on its own
//! thread, L2/L3 from the hub's sequence locks) every [`SAMPLE`]. A cause
//! whose counter grew opens or extends a time interval; one that did not
//! closes it. Each second the closed intervals (at most [`PER_SECOND`]) go
//! to a fixed queue of [`QUEUE_SECONDS`] seconds without waiting; a
//! dedicated thread writes them as JSON Lines and rotates the file at
//! `max_bytes`. Nothing here runs on the RT, dispatch or hub paths.
//!
//! When a second has more intervals than fit, the new one is merged into a
//! buffered interval of the same cause and subscription, else of the same
//! cause (subscription 0: several), and counted `coarsened`. The last
//! [`CAUSES`]`.len()` places are kept for a cause not yet in the buffer, so
//! merging never loses a count (RV-298). When the queue has no room for a
//! second, its intervals are `dropped`. A write error stops writing
//! (`failed`, `Degraded(OutputLosing)`); later intervals are counted
//! `dropped`.
//!
//! Samples are read as one publication of every counter group (RV-296); a
//! sample that met a writer every time is skipped and the next one covers
//! its growth. The first sample counts from zero at the logger's origin
//! (RV-297). The sampler and the writer allocate nothing after start: their
//! buffers are reserved in the control partition (RV-300). One exception is
//! outside them: on Windows, the standard library converts the path to
//! UTF-16 on the heap for a rotation's rename and open (freed in the call).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::routing::{ObserverCounts, Volume};

/// Sampling period of the loss counters: the time resolution.
pub(crate) const SAMPLE: Duration = Duration::from_millis(10);
/// Intervals buffered per second.
pub(crate) const PER_SECOND: usize = 1024;
/// Buffered intervals from which a new one merges into one of its cause;
/// the places above are kept, one per cause not yet buffered.
pub(crate) const MERGE_AT: usize = PER_SECOND - CAUSES.len();
/// Seconds of intervals the writer queue holds.
pub(crate) const QUEUE_SECONDS: usize = 4;
/// Smallest `max_bytes`: room for the header and a few intervals.
pub(crate) const MIN_BYTES: u64 = 1024;
/// Format name in the header line.
pub(crate) const FORMAT: &str = "dot-logger.loss.v1";

/// Loss causes, in file order (MS-013 §5.4; policy omissions excluded).
pub(crate) const CAUSES: [&str; 11] = [
    "ring_full",
    "copy_budget_dropped",
    "output_failed",
    "no_subscriber",
    "abandoned",
    "gap",
    "too_large",
    "adapter_failed",
    "not_offered",
    "cut",
    "unacked",
];
/// Causes counted per subscription (L3): indices into `CAUSES` from here.
const L3_FROM: usize = 5;
const L3: usize = CAUSES.len() - L3_FROM;
/// Bytes the writer buffers before writing to the file.
const WRITE_BUFFER: usize = 8 * 1024;
/// Longest line: the header or an interval with every number at `u64::MAX`.
const MAX_LINE: usize = 256;

/// Interval keys a sample can grow, for `subscriptions` (listed slots:
/// active plus recently ended, and subscription 0).
fn keys(subscriptions: usize) -> Option<usize> {
    CAUSES.len().checked_mul(subscriptions.checked_add(9)?)
}

/// One loss interval: nanoseconds since the logger's origin.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Interval {
    pub(crate) start_ns: u64,
    pub(crate) end_ns: u64,
    pub(crate) cause: u8,
    /// Subscription ID; 0 for L1/L2 causes and for merged subscriptions.
    pub(crate) subscription: u64,
    pub(crate) loss: Volume,
}

/// Counters shared with `Health` and the writer.
#[derive(Default)]
pub(crate) struct Stats {
    pub(crate) coarsened: AtomicU64,
    pub(crate) dropped: AtomicU64,
    pub(crate) failed: AtomicBool,
}

/// One sample of the loss counters.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sample {
    /// L1 and L2 causes (`CAUSES[..L3_FROM]`).
    pub(crate) shared: [Volume; L3_FROM],
    /// L3 totals.
    pub(crate) totals: [Volume; L3],
    /// L3 of each listed subscription.
    pub(crate) subscriptions: Vec<(u64, [Volume; L3])>,
}

impl Sample {
    /// Empty, with room for every slot of a hub of `subscriptions`.
    pub(crate) fn with_capacity(subscriptions: usize) -> Self {
        Self {
            subscriptions: Vec::with_capacity(subscriptions.saturating_add(8)),
            ..Self::default()
        }
    }

    /// Fill from the L1 counters and one hub publication, reusing storage.
    #[cfg(feature = "remote")]
    pub(crate) fn fill(
        &mut self,
        l1: &ObserverCounts,
        hub: &crate::adapters::remote::ledger::Snapshot,
    ) {
        let l3 = |c: &crate::adapters::remote::ledger::Copies| {
            [
                c.gap,
                c.too_large,
                c.adapter_failed,
                c.not_offered,
                c.cut,
                c.unacked,
            ]
        };
        self.shared = [
            l1.ring_full,
            l1.copy_budget_dropped,
            l1.output_failed,
            hub.ring.no_subscriber,
            hub.ring.abandoned,
        ];
        self.totals = l3(&hub.totals);
        self.subscriptions.clear();
        self.subscriptions
            .extend(hub.subscriptions.iter().map(|(id, _, c)| (*id, l3(c))));
    }
}

fn minus(a: Volume, b: Volume) -> Volume {
    Volume {
        records: a.records.saturating_sub(b.records),
        bytes: a.bytes.saturating_sub(b.bytes),
    }
}
fn plus(a: Volume, b: Volume) -> Volume {
    Volume {
        records: a.records.saturating_add(b.records),
        bytes: a.bytes.saturating_add(b.bytes),
    }
}

/// Host-side interval builder. All storage is allocated at start.
pub(crate) struct Sampler {
    origin: Instant,
    /// When `previous` was taken (the origin before the first sample).
    last_at: Instant,
    /// The last sample (zero at the origin) and the one being filled.
    previous: Sample,
    next: Sample,
    /// Growth per (cause, subscription) of the sample being taken.
    grown: Vec<(u8, u64, Volume)>,
    /// Intervals still growing, keyed by (cause, subscription).
    open: Vec<Interval>,
    /// Closed intervals of the current second.
    second: Vec<Interval>,
    second_start: Instant,
    queue: rtrb::Producer<Interval>,
    stats: Arc<Stats>,
}

/// Bytes one loss file reserves in the control partition (MS-013 §5.10):
/// the second's buffer, the queue, the open intervals, the growth list,
/// two samples, the hub snapshot they are read through and the writer's
/// buffer. Nothing else is allocated after start (RV-300).
pub(crate) fn control_bytes(subscriptions: usize) -> Option<usize> {
    let keys = keys(subscriptions)?;
    let intervals = PER_SECOND
        .checked_mul(QUEUE_SECONDS.checked_add(1)?)?
        .checked_add(keys)?;
    let sample = size_of::<Sample>().checked_add(
        subscriptions
            .checked_add(8)?
            .checked_mul(size_of::<(u64, [Volume; L3])>())?,
    )?;
    #[cfg(feature = "remote")]
    let snapshot = crate::adapters::remote::ledger::snapshot_bytes(subscriptions)?;
    #[cfg(not(feature = "remote"))]
    let snapshot = 0;
    intervals
        .checked_mul(size_of::<Interval>())?
        .checked_add(keys.checked_mul(size_of::<(u8, u64, Volume)>())?)?
        .checked_add(sample.checked_mul(2)?)?
        .checked_add(snapshot)?
        .checked_add(WRITE_BUFFER)?
        .checked_add(size_of::<Stats>() + size_of::<Sampler>() + size_of::<Writer>())
}

impl Sampler {
    pub(crate) fn new(
        origin: Instant,
        subscriptions: usize,
        queue: rtrb::Producer<Interval>,
        stats: Arc<Stats>,
    ) -> Self {
        let keys = keys(subscriptions).unwrap_or(0);
        Self {
            origin,
            last_at: origin,
            previous: Sample::with_capacity(subscriptions),
            next: Sample::with_capacity(subscriptions),
            grown: Vec::with_capacity(keys),
            open: Vec::with_capacity(keys),
            second: Vec::with_capacity(PER_SECOND),
            second_start: origin,
            queue,
            stats,
        }
    }

    /// Whether a sample is due at `now`.
    pub(crate) fn due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last_at) >= SAMPLE
    }

    /// The sample to fill before `take`.
    pub(crate) fn next_sample(&mut self) -> &mut Sample {
        &mut self.next
    }

    /// Take one sample at `now` from `next_sample`, as `take` does.
    #[cfg(test)]
    pub(crate) fn sample(&mut self, now: Instant, sample: Sample, last: bool) {
        self.next = sample;
        self.take(now, last);
    }

    fn ns(&self, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.origin).as_nanos()).unwrap_or(u64::MAX)
    }

    /// Take the filled `next_sample` at `now`: growth since the previous
    /// sample (zero at the origin for the first) opens or extends intervals.
    /// `last` flushes everything (final sample).
    pub(crate) fn take(&mut self, now: Instant, last: bool) {
        // A subscription no longer listed (retired) gets no growth entry:
        // its interval closes first, before this sample adds its keys, so
        // the open intervals never exceed one sample's keys (RV-305·307).
        // Its later growth is subscription 0's.
        let mut i = 0;
        while i < self.open.len() {
            let id = self.open[i].subscription;
            if id != 0 && !self.next.subscriptions.iter().any(|(s, _)| *s == id) {
                let gone = self.open.swap_remove(i);
                self.close(gone);
            } else {
                i += 1;
            }
        }
        let (from, to) = (self.ns(self.last_at), self.ns(now));
        let (sample, previous) = (&self.next, &self.previous);
        let mut grown = std::mem::take(&mut self.grown);
        grown.clear();
        for (cause, (a, b)) in sample.shared.iter().zip(&previous.shared).enumerate() {
            grown.push((cause as u8, 0, minus(*a, *b)));
        }
        for (i, (total, prior)) in sample.totals.iter().zip(&previous.totals).enumerate() {
            let cause = (L3_FROM + i) as u8;
            let mut attributed = Volume::default();
            for (id, counts) in &sample.subscriptions {
                let prior = previous
                    .subscriptions
                    .iter()
                    .find(|(p, _)| p == id)
                    .map_or(Volume::default(), |(_, c)| c[i]);
                let delta = minus(counts[i], prior);
                attributed = plus(attributed, delta);
                grown.push((cause, *id, delta));
            }
            // Growth of subscriptions no longer listed (retired): one key.
            grown.push((cause, 0, minus(minus(*total, *prior), attributed)));
        }
        for (cause, subscription, delta) in grown.drain(..) {
            let at = self
                .open
                .iter()
                .position(|o| o.cause == cause && o.subscription == subscription);
            match (delta.records > 0 || delta.bytes > 0, at) {
                (true, Some(i)) => {
                    let o = &mut self.open[i];
                    o.end_ns = to;
                    o.loss = plus(o.loss, delta);
                }
                (true, None) => self.open.push(Interval {
                    start_ns: from,
                    end_ns: to,
                    cause,
                    subscription,
                    loss: delta,
                }),
                (false, Some(i)) => {
                    let closed = self.open.swap_remove(i);
                    self.close(closed);
                }
                (false, None) => {}
            }
        }
        self.grown = grown;
        std::mem::swap(&mut self.previous, &mut self.next);
        self.last_at = now;
        let second = now.saturating_duration_since(self.second_start) >= Duration::from_secs(1);
        if second || last {
            // An interval still growing is cut at the second's end and
            // continues in the next one.
            while let Some(o) = self.open.pop() {
                self.close(o);
            }
            self.flush();
            self.second_start = now;
        }
    }

    fn close(&mut self, interval: Interval) {
        let target = if self.second.len() < MERGE_AT {
            None
        } else {
            self.second
                .iter()
                .rposition(|o| o.cause == interval.cause && o.subscription == interval.subscription)
                .or_else(|| self.second.iter().rposition(|o| o.cause == interval.cause))
        };
        match target {
            Some(i) => {
                self.stats.coarsened.fetch_add(1, Ordering::Relaxed);
                let o = &mut self.second[i];
                if o.subscription != interval.subscription {
                    o.subscription = 0;
                }
                o.start_ns = o.start_ns.min(interval.start_ns);
                o.end_ns = o.end_ns.max(interval.end_ns);
                o.loss = plus(o.loss, interval.loss);
            }
            // Below `MERGE_AT`, or the first of its cause: a kept place.
            None => self.second.push(interval),
        }
    }

    /// Hand the second's intervals to the writer, all or none.
    fn flush(&mut self) {
        if self.second.is_empty() {
            return;
        }
        if self.stats.failed.load(Ordering::Acquire) || self.queue.slots() < self.second.len() {
            self.stats
                .dropped
                .fetch_add(self.second.len() as u64, Ordering::Relaxed);
            self.second.clear();
            return;
        }
        for interval in self.second.drain(..) {
            let _ = self.queue.push(interval);
        }
    }
}

/// The writer thread's state. Lines are formatted on the stack and
/// buffered in a fixed buffer: nothing is allocated after `open`.
pub(crate) struct Writer {
    path: PathBuf,
    rotated: PathBuf,
    max_bytes: u64,
    origin_unix_ns: u64,
    session: u128,
    file: Option<File>,
    buffer: Vec<u8>,
    written: u64,
    /// Buffered lines a failed write lost (whole lines not written).
    lost: u64,
    /// Test-only: bytes the file still accepts before a write fails.
    #[cfg(test)]
    pub(crate) accept: Option<usize>,
}

/// One formatted line on the stack.
struct Line {
    bytes: [u8; MAX_LINE],
    len: usize,
}
impl Line {
    fn new(args: std::fmt::Arguments<'_>) -> std::io::Result<Self> {
        let mut bytes = [0u8; MAX_LINE];
        let mut cursor = std::io::Cursor::new(&mut bytes[..]);
        cursor.write_fmt(args)?;
        let len = usize::try_from(cursor.position()).unwrap_or(MAX_LINE);
        Ok(Self { bytes, len })
    }
    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// Rotated file name: `<path>.1`.
pub(crate) fn rotated(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

impl Writer {
    /// Open the file at start: an existing file is rotated to `.1` first.
    pub(crate) fn open(
        path: PathBuf,
        max_bytes: u64,
        origin: Instant,
        session: u128,
    ) -> std::io::Result<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
        let since = u64::try_from(origin.elapsed().as_nanos()).unwrap_or(0);
        let rotated = rotated(&path);
        let mut writer = Self {
            path,
            rotated,
            max_bytes,
            origin_unix_ns: now.saturating_sub(since),
            session,
            file: None,
            buffer: Vec::with_capacity(WRITE_BUFFER),
            written: 0,
            lost: 0,
            #[cfg(test)]
            accept: None,
        };
        if writer.path.exists() {
            std::fs::rename(&writer.path, &writer.rotated)?;
        }
        writer.start_file()?;
        Ok(writer)
    }

    fn start_file(&mut self) -> std::io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)?;
        self.file = Some(file);
        let header = Line::new(format_args!(
            "{{\"format\":\"{FORMAT}\",\"session\":\"{:032x}\",\"origin_unix_ns\":{}}}\n",
            self.session, self.origin_unix_ns
        ))?;
        self.written = 0;
        // The header is not an interval: a failed header write loses none
        // (RV-308).
        let lost = self.lost;
        let result = self.push(&header).and_then(|()| self.flush());
        self.lost = lost;
        result
    }

    /// Buffer one line; the buffer is written out first when it is full.
    fn push(&mut self, line: &Line) -> std::io::Result<()> {
        if self.buffer.len() + line.len > self.buffer.capacity() {
            self.write_out()?;
        }
        self.buffer.extend_from_slice(line.as_bytes());
        self.written += line.len as u64;
        Ok(())
    }

    /// Write the buffer out. On an error the lines not completely written
    /// are counted in `lost` (a partly written line is lost too, RV-306).
    fn write_out(&mut self) -> std::io::Result<()> {
        let mut done = 0;
        let result = loop {
            if done == self.buffer.len() {
                break Ok(());
            }
            match self.write_some(done) {
                Ok(0) => break Err(std::io::ErrorKind::WriteZero.into()),
                Ok(n) => done += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => break Err(e),
            }
        };
        if result.is_err() {
            let unwritten = &self.buffer[done..];
            self.lost += unwritten.iter().filter(|&&b| b == b'\n').count() as u64;
        }
        self.buffer.clear();
        result
    }

    fn write_some(&mut self, from: usize) -> std::io::Result<usize> {
        let file = self.file.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let bytes = &self.buffer[from..];
        #[cfg(test)]
        if let Some(accept) = self.accept.as_mut() {
            if *accept == 0 {
                return Err(std::io::ErrorKind::Other.into());
            }
            let n = file.write(&bytes[..bytes.len().min(*accept)])?;
            *accept -= n;
            return Ok(n);
        }
        file.write(bytes)
    }

    /// Lines lost by failed writes since the last call.
    pub(crate) fn take_lost(&mut self) -> u64 {
        std::mem::take(&mut self.lost)
    }

    /// Write one interval; rotate first when it would pass `max_bytes`.
    pub(crate) fn write(&mut self, interval: &Interval) -> std::io::Result<()> {
        let unix = |ns: u64| self.origin_unix_ns.saturating_add(ns);
        let line = Line::new(format_args!(
            "{{\"start_unix_ns\":{},\"end_unix_ns\":{},\"cause\":\"{}\",\"subscription\":{},\"records\":{},\"bytes\":{}}}\n",
            unix(interval.start_ns),
            unix(interval.end_ns),
            CAUSES[usize::from(interval.cause)],
            interval.subscription,
            interval.loss.records,
            interval.loss.bytes
        ))?;
        if self.written + line.len as u64 > self.max_bytes {
            self.write_out()?;
            self.file = None;
            std::fs::rename(&self.path, &self.rotated)?;
            self.start_file()?;
        }
        self.push(&line)
    }

    pub(crate) fn flush(&mut self) -> std::io::Result<()> {
        self.write_out()
    }
}

/// The writer thread body: write what arrives until asked to stop and the
/// queue is empty. A write error stops writing; later intervals are dropped.
pub(crate) fn run(
    mut writer: Writer,
    mut queue: rtrb::Consumer<Interval>,
    stop: &AtomicBool,
    stats: &Stats,
    #[cfg(test)] hooks: &TestHooks,
) {
    loop {
        #[cfg(test)]
        while hooks.hold.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let stopping = stop.load(Ordering::Acquire);
        let mut wrote = false;
        while let Ok(interval) = queue.pop() {
            wrote = true;
            if stats.failed.load(Ordering::Acquire) {
                stats.dropped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            #[cfg(test)]
            let injected = hooks.fail.load(Ordering::Acquire);
            #[cfg(not(test))]
            let injected = false;
            let result = if injected {
                Err(std::io::ErrorKind::Other.into())
            } else {
                writer.write(&interval)
            };
            if result.is_err() {
                // Counted first: who sees the failure sees the loss.
                stats.dropped.fetch_add(1, Ordering::Relaxed);
                stats.failed.store(true, Ordering::Release);
            }
            // Buffered lines a failed write took with it (RV-306).
            stats
                .dropped
                .fetch_add(writer.take_lost(), Ordering::Relaxed);
        }
        if wrote && writer.flush().is_err() {
            stats.failed.store(true, Ordering::Release);
        }
        stats
            .dropped
            .fetch_add(writer.take_lost(), Ordering::Relaxed);
        if stopping {
            return;
        }
        std::thread::park_timeout(SAMPLE.saturating_mul(10));
    }
}

/// Test-only holds of the writer thread.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestHooks {
    pub(crate) hold: AtomicBool,
    pub(crate) fail: AtomicBool,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A temporary directory removed when dropped, also when the test fails.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("dot-logger-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn v(records: u64) -> Volume {
        Volume {
            records,
            bytes: records * 10,
        }
    }
    fn sample(no_subscriber: u64, gap_of_7: u64) -> Sample {
        let mut s = Sample::default();
        s.shared[3] = v(no_subscriber);
        s.totals[0] = v(gap_of_7);
        s.subscriptions
            .push((7, [v(gap_of_7), v(0), v(0), v(0), v(0), v(0)]));
        s
    }
    fn sampler(queue: usize) -> (Sampler, rtrb::Consumer<Interval>, Arc<Stats>) {
        let (tx, rx) = rtrb::RingBuffer::new(queue);
        let stats = Arc::new(Stats::default());
        (
            Sampler::new(Instant::now(), 4, tx, Arc::clone(&stats)),
            rx,
            stats,
        )
    }
    fn drain(rx: &mut rtrb::Consumer<Interval>) -> Vec<Interval> {
        std::iter::from_fn(|| rx.pop().ok()).collect()
    }

    #[test]
    fn consecutive_growth_is_one_interval_closed_when_it_stops() {
        let (mut s, mut rx, _) = sampler(PER_SECOND * QUEUE_SECONDS);
        let t = Instant::now();
        s.sample(t, sample(0, 0), false);
        s.sample(t + SAMPLE, sample(2, 0), false);
        s.sample(t + 2 * SAMPLE, sample(5, 4), false);
        s.sample(t + 3 * SAMPLE, sample(5, 4), false);
        s.sample(t + 4 * SAMPLE, sample(5, 4), true);
        let out = drain(&mut rx);
        assert_eq!(out.len(), 2, "{out:?}");
        let ns = out.iter().find(|i| i.cause == 3).unwrap();
        assert_eq!((ns.loss, ns.subscription), (v(5), 0));
        assert_eq!(ns.end_ns - ns.start_ns, 2 * SAMPLE.as_nanos() as u64);
        let gap = out.iter().find(|i| i.cause == 5).unwrap();
        assert_eq!((gap.loss, gap.subscription), (v(4), 7));
    }

    #[test]
    fn growth_of_a_retired_subscription_is_attributed_to_subscription_0() {
        let (mut s, mut rx, _) = sampler(PER_SECOND);
        let t = Instant::now();
        s.sample(t, sample(0, 3), false);
        // Subscription 7 is gone from the list; the totals still grew by 2.
        let mut next = Sample::default();
        next.totals[0] = v(5);
        s.sample(t + SAMPLE, next, true);
        let mut out = drain(&mut rx);
        out.sort_by_key(|i| i.subscription);
        let got: Vec<_> = out
            .iter()
            .map(|i| (i.cause, i.subscription, i.loss))
            .collect();
        // The first 3 (counted from the origin) stay with subscription 7.
        assert_eq!(got, [(5, 0, v(2)), (5, 7, v(3))], "{out:?}");
    }

    /// RV-297: what was lost before the first sample counts from zero at
    /// the origin, and a first sample that is also the last is written.
    #[test]
    fn losses_before_the_first_sample_count_from_the_origin() {
        let (mut s, mut rx, _) = sampler(PER_SECOND);
        s.sample(Instant::now() + SAMPLE, sample(4, 0), true);
        let out = drain(&mut rx);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!((out[0].cause, out[0].loss, out[0].start_ns), (3, v(4), 0));
    }

    /// RV-298: a second full of one cause still takes a new cause in a kept
    /// place; later ones of it merge. No count is lost, nothing is dropped.
    #[test]
    fn a_cause_new_to_a_full_second_takes_a_kept_place() {
        let (mut s, mut rx, stats) = sampler(PER_SECOND);
        let interval = |i: u64, cause: u8| Interval {
            start_ns: i,
            end_ns: i + 1,
            cause,
            subscription: i,
            loss: v(1),
        };
        let mut sent = 0;
        // One cause closes as many intervals as a second holds.
        for i in 0..PER_SECOND as u64 {
            s.close(interval(i, 9));
            sent += 1;
        }
        // Then every cause, each several times.
        for round in 0..3 {
            for cause in 0..CAUSES.len() as u8 {
                s.close(interval(10_000 + round, cause));
                sent += 1;
            }
        }
        s.flush();
        let out = drain(&mut rx);
        assert!(out.len() <= PER_SECOND, "{}", out.len());
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 0);
        let sum: u64 = out.iter().map(|i| i.loss.records).sum();
        assert_eq!(sum, sent, "every lost record is kept");
        for cause in 0..CAUSES.len() as u8 {
            let of: u64 = out
                .iter()
                .filter(|i| i.cause == cause)
                .map(|i| i.loss.records)
                .sum();
            let expected = if cause == 9 { PER_SECOND as u64 + 3 } else { 3 };
            assert_eq!(of, expected, "cause {cause}");
        }
    }

    /// RV-305: every sample lists eight new streams (the recently ended
    /// ones turn over between samples), each with one gap. Intervals of
    /// streams no longer listed close at once: nothing is allocated after
    /// start and every gap is in the file.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn intervals_of_streams_no_longer_listed_close_without_allocating() {
        let (mut s, mut rx, stats) = sampler(PER_SECOND * QUEUE_SECONDS);
        let t = Instant::now();
        let mut out = Vec::with_capacity(PER_SECOND * QUEUE_SECONDS);
        let samples = 300u64;
        let ((), allocations) = crate::test_alloc::allocations(|| {
            for k in 0..samples {
                let next = s.next_sample();
                next.subscriptions.clear();
                for j in 0..8u64 {
                    let mut l3 = [Volume::default(); 6];
                    l3[0] = v(1);
                    next.subscriptions.push((1 + k * 8 + j, l3));
                }
                next.totals[0] = v(8 * (k + 1));
                s.take(t + SAMPLE * (k as u32 + 1), k + 1 == samples);
                while let Ok(i) = rx.pop() {
                    out.push(i);
                }
            }
        });
        assert_eq!(allocations, 0);
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 0);
        let gaps: u64 = out
            .iter()
            .filter(|i| i.cause == 5)
            .map(|i| i.loss.records)
            .sum();
        assert_eq!(gaps, 8 * samples, "every gap is written once");
    }

    /// RV-306: a write that fails part-way loses the lines it did not
    /// complete, and they are counted; the lines before stay in the file.
    #[test]
    fn a_failed_write_counts_every_buffered_line_it_lost() {
        let temp = TempDir::new("losspartial");
        let dir = &temp.0;
        let path = dir.join("loss.jsonl");
        let mut w = Writer::open(path.clone(), 1 << 20, Instant::now(), 1).unwrap();
        let header = std::fs::read(&path).unwrap().len();
        let interval = |i: u64| Interval {
            start_ns: i,
            end_ns: i + 1,
            cause: 9,
            subscription: 2,
            loss: v(1),
        };
        for i in 0..3 {
            w.write(&interval(i)).unwrap();
        }
        let line = w.buffer.len() / 3;
        // The first line and part of the second reach the file.
        w.accept = Some(line + 5);
        assert!(w.flush().is_err());
        assert_eq!(w.take_lost(), 2);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.len(), header + line + 5);
        assert_eq!(
            text.lines().filter(|l| l.ends_with('}')).count(),
            2,
            "{text}"
        );
    }

    /// RV-307: two samples list twelve different streams each, every one
    /// growing in all six subscription causes. The first sample's intervals
    /// close before the second's open, so the open intervals never exceed
    /// the reserved keys: nothing is allocated.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_full_turnover_of_streams_never_exceeds_the_reserved_keys() {
        let (mut s, mut rx, stats) = sampler(PER_SECOND * QUEUE_SECONDS);
        let t = Instant::now();
        let mut written = 0u64;
        let ((), allocations) = crate::test_alloc::allocations(|| {
            for k in 0..20u64 {
                let next = s.next_sample();
                next.subscriptions.clear();
                for j in 0..12u64 {
                    next.subscriptions.push((1 + k * 12 + j, [v(1); 6]));
                }
                next.totals = [v(12 * (k + 1)); 6];
                s.take(t + SAMPLE * (k as u32 + 1), k == 19);
                while let Ok(i) = rx.pop() {
                    written += i.loss.records;
                }
            }
        });
        assert_eq!(allocations, 0);
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 0);
        assert_eq!(written, 20 * 12 * 6, "every copy lost is written once");
    }

    /// RV-308: a rotation whose new header fails after 5 bytes loses no
    /// buffered interval; only the interval being written is dropped (by
    /// the caller).
    #[test]
    fn a_failed_header_after_rotation_counts_no_lost_interval() {
        let temp = TempDir::new("lossheader");
        let dir = &temp.0;
        let mut w = Writer::open(dir.join("loss.jsonl"), MIN_BYTES, Instant::now(), 1).unwrap();
        let iv = Interval {
            start_ns: 1,
            end_ns: 2,
            cause: 9,
            subscription: 2,
            loss: v(1),
        };
        let line = w.buffer.len();
        w.write(&iv).unwrap();
        let line = w.buffer.len() - line;
        while w.written + line as u64 <= MIN_BYTES {
            w.write(&iv).unwrap();
        }
        w.flush().unwrap();
        assert_eq!(w.take_lost(), 0);
        w.accept = Some(5);
        assert!(w.write(&iv).is_err(), "the rotation's header fails");
        assert_eq!(w.take_lost(), 0, "no buffered interval was lost");
    }

    /// RV-300: after start, sampling (growth, interval changes, the second's
    /// flush) and writing (lines and rotation) allocate nothing.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn sampling_and_writing_allocate_nothing_after_start() {
        let (mut s, mut rx, _) = sampler(PER_SECOND * QUEUE_SECONDS);
        let t = Instant::now();
        let ((), allocations) = crate::test_alloc::allocations(|| {
            for step in 0..300u64 {
                let next = s.next_sample();
                next.shared[3] = v(step / 3);
                next.totals[0] = v(step);
                next.subscriptions.clear();
                for id in 1..=12u64 {
                    let mut l3 = [Volume::default(); 6];
                    l3[(id % 6) as usize] = v(step * id / 7);
                    next.subscriptions.push((id, l3));
                }
                s.take(t + SAMPLE * (step as u32 + 1), step == 299);
                while rx.pop().is_ok() {}
            }
        });
        assert_eq!(allocations, 0, "sampler allocations");

        let temp = TempDir::new("lossalloc");
        let dir = &temp.0;
        let mut w = Writer::open(dir.join("loss.jsonl"), MIN_BYTES, Instant::now(), 1).unwrap();
        let (result, allocations) = crate::test_alloc::allocations(|| {
            (0..200).try_for_each(|i| {
                w.write(&Interval {
                    start_ns: i,
                    end_ns: u64::MAX,
                    cause: 0,
                    subscription: u64::MAX,
                    loss: Volume {
                        records: u64::MAX,
                        bytes: u64::MAX,
                    },
                })
            })?;
            w.flush()
        });
        result.unwrap();
        // Windows' standard library converts a path to UTF-16 on the heap
        // for the rename and open of a rotation (transient, freed in the
        // call; not the writer's storage, run `46882796448`). Elsewhere a
        // rotation allocates nothing either.
        if !cfg!(windows) {
            assert_eq!(allocations, 0, "writer allocations (with rotation)");
        }
        drop(w);
        // Lines without a rotation allocate nothing on every OS.
        let mut w = Writer::open(dir.join("big.jsonl"), 1 << 30, Instant::now(), 1).unwrap();
        let (result, allocations) = crate::test_alloc::allocations(|| {
            (0..200).try_for_each(|i| {
                w.write(&Interval {
                    start_ns: i,
                    end_ns: u64::MAX,
                    cause: 0,
                    subscription: u64::MAX,
                    loss: Volume {
                        records: u64::MAX,
                        bytes: u64::MAX,
                    },
                })
            })?;
            w.flush()
        });
        result.unwrap();
        assert_eq!(allocations, 0, "writer allocations (lines, no rotation)");
        assert!(
            w.written > 8 * 1024,
            "the buffer was written out at least once"
        );
        drop(w);
    }

    #[test]
    fn a_full_second_merges_by_cause_and_counts_coarsened() {
        let (mut s, mut rx, stats) = sampler(PER_SECOND * 2);
        let extra = 50;
        for i in 0..(PER_SECOND + extra) as u64 {
            s.close(Interval {
                start_ns: i,
                end_ns: i + 1,
                cause: 3 + (i % 2) as u8,
                subscription: 0,
                loss: v(1),
            });
        }
        s.flush();
        let out = drain(&mut rx);
        // Two causes: from MERGE_AT on, each merges into its own.
        assert_eq!(out.len(), MERGE_AT);
        assert_eq!(
            stats.coarsened.load(Ordering::Relaxed),
            (PER_SECOND + extra - MERGE_AT) as u64
        );
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 0);
        let sum: u64 = out.iter().map(|i| i.loss.records).sum();
        assert_eq!(
            sum,
            (PER_SECOND + extra) as u64,
            "merging keeps every lost record"
        );
        // A merged interval widens to cover both.
        let last_3 = out
            .iter()
            .filter(|i| i.cause == 3)
            .max_by_key(|i| i.end_ns)
            .unwrap();
        assert!(last_3.end_ns > last_3.start_ns + 1);
    }

    #[test]
    fn a_second_that_does_not_fit_the_queue_is_dropped_whole() {
        let (mut s, mut rx, stats) = sampler(1);
        let t = Instant::now();
        s.sample(t, sample(0, 0), false);
        s.sample(t + SAMPLE, sample(1, 1), true);
        assert!(drain(&mut rx).is_empty());
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn the_writer_rotates_at_max_bytes_and_keeps_one_previous_file() {
        let temp = TempDir::new("lossfile");
        let dir = &temp.0;
        let path = dir.join("loss.jsonl");
        std::fs::write(&path, b"old run\n").unwrap();
        let mut w = Writer::open(path.clone(), MIN_BYTES, Instant::now(), 0xab).unwrap();
        assert_eq!(std::fs::read(rotated(&path)).unwrap(), b"old run\n");
        for i in 0..20 {
            w.write(&Interval {
                start_ns: i,
                end_ns: i + 1,
                cause: 9,
                subscription: 2,
                loss: v(1),
            })
            .unwrap();
        }
        w.flush().unwrap();
        for file in [&path, &rotated(&path)] {
            let text = std::fs::read_to_string(file).unwrap();
            assert!(text.len() as u64 <= MIN_BYTES, "{}", text.len());
            assert!(
                text.starts_with("{\"format\":\"dot-logger.loss.v1\""),
                "{text}"
            );
            assert!(text.contains("\"cause\":\"cut\""));
        }
    }
}
