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
//! cause (subscription 0: several), and counted `coarsened`; when the queue
//! has no room for a second, its intervals are `dropped`. A write error
//! stops writing (`failed`, `Degraded(OutputLosing)`); later intervals are
//! counted `dropped`.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::routing::{ObserverCounts, Volume};

/// Sampling period of the loss counters: the time resolution.
pub(crate) const SAMPLE: Duration = Duration::from_millis(10);
/// Intervals buffered per second before merging.
pub(crate) const PER_SECOND: usize = 1024;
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
    #[cfg(feature = "remote")]
    pub(crate) fn new(
        l1: &ObserverCounts,
        hub: &crate::adapters::remote::ledger::Snapshot,
    ) -> Self {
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
        Self {
            shared: [
                l1.ring_full,
                l1.copy_budget_dropped,
                l1.output_failed,
                hub.ring.no_subscriber,
                hub.ring.abandoned,
            ],
            totals: l3(&hub.totals),
            subscriptions: hub
                .subscriptions
                .iter()
                .map(|(id, _, c)| (*id, l3(c)))
                .collect(),
        }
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
    last: Option<(Instant, Sample)>,
    /// Intervals still growing, keyed by (cause, subscription).
    open: Vec<Interval>,
    /// Closed intervals of the current second.
    second: Vec<Interval>,
    second_start: Option<Instant>,
    queue: rtrb::Producer<Interval>,
    stats: Arc<Stats>,
}

/// Bytes one loss file reserves in the control partition (MS-013 §5.10):
/// the second's buffer, the queue, the open intervals and two samples.
pub(crate) fn control_bytes(subscriptions: usize) -> Option<usize> {
    let keys = CAUSES.len().checked_mul(subscriptions.checked_add(9)?)?;
    let intervals = PER_SECOND
        .checked_mul(QUEUE_SECONDS.checked_add(1)?)?
        .checked_add(keys)?;
    let sample = size_of::<Sample>().checked_add(
        subscriptions
            .checked_add(8)?
            .checked_mul(size_of::<(u64, [Volume; L3])>())?,
    )?;
    intervals
        .checked_mul(size_of::<Interval>())?
        .checked_add(sample.checked_mul(2)?)?
        .checked_add(size_of::<Stats>() + size_of::<Sampler>())
}

impl Sampler {
    pub(crate) fn new(
        origin: Instant,
        subscriptions: usize,
        queue: rtrb::Producer<Interval>,
        stats: Arc<Stats>,
    ) -> Self {
        Self {
            origin,
            last: None,
            open: Vec::with_capacity(CAUSES.len() * (subscriptions + 9)),
            second: Vec::with_capacity(PER_SECOND),
            second_start: None,
            queue,
            stats,
        }
    }

    /// Whether a sample is due at `now`.
    pub(crate) fn due(&self, now: Instant) -> bool {
        self.last
            .as_ref()
            .is_none_or(|(at, _)| now.saturating_duration_since(*at) >= SAMPLE)
    }

    fn ns(&self, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.origin).as_nanos()).unwrap_or(u64::MAX)
    }

    /// Take one sample at `now`. `last` flushes everything (final sample).
    pub(crate) fn sample(&mut self, now: Instant, sample: Sample, last: bool) {
        let Some((before, previous)) = self.last.take() else {
            self.last = Some((now, sample));
            self.second_start = Some(now);
            return;
        };
        let (from, to) = (self.ns(before), self.ns(now));
        let mut grown: Vec<(u8, u64, Volume)> = Vec::new();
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
        for (cause, subscription, delta) in grown {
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
        self.last = Some((now, sample));
        let second = self
            .second_start
            .is_some_and(|s| now.saturating_duration_since(s) >= Duration::from_secs(1));
        if second || last {
            // An interval still growing is cut at the second's end and
            // continues in the next one.
            for o in std::mem::take(&mut self.open) {
                self.close(o);
            }
            self.flush();
            self.second_start = Some(now);
        }
    }

    fn close(&mut self, interval: Interval) {
        if self.second.len() < PER_SECOND {
            self.second.push(interval);
            return;
        }
        self.stats.coarsened.fetch_add(1, Ordering::Relaxed);
        let target = self
            .second
            .iter()
            .rposition(|o| o.cause == interval.cause && o.subscription == interval.subscription)
            .or_else(|| self.second.iter().rposition(|o| o.cause == interval.cause));
        match target {
            Some(i) => {
                let o = &mut self.second[i];
                if o.subscription != interval.subscription {
                    o.subscription = 0;
                }
                o.start_ns = o.start_ns.min(interval.start_ns);
                o.end_ns = o.end_ns.max(interval.end_ns);
                o.loss = plus(o.loss, interval.loss);
            }
            None => {
                self.stats.dropped.fetch_add(1, Ordering::Relaxed);
            }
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

/// The writer thread's state.
pub(crate) struct Writer {
    path: PathBuf,
    max_bytes: u64,
    origin_unix_ns: u64,
    session: u128,
    file: Option<BufWriter<File>>,
    written: u64,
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
        let mut writer = Self {
            path,
            max_bytes,
            origin_unix_ns: now.saturating_sub(since),
            session,
            file: None,
            written: 0,
        };
        if writer.path.exists() {
            std::fs::rename(&writer.path, rotated(&writer.path))?;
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
        let mut file = BufWriter::new(file);
        let header = format!(
            "{{\"format\":\"{FORMAT}\",\"session\":\"{:032x}\",\"origin_unix_ns\":{}}}\n",
            self.session, self.origin_unix_ns
        );
        file.write_all(header.as_bytes())?;
        file.flush()?;
        self.written = header.len() as u64;
        self.file = Some(file);
        Ok(())
    }

    /// Write one interval; rotate first when it would pass `max_bytes`.
    pub(crate) fn write(&mut self, interval: &Interval) -> std::io::Result<()> {
        let unix = |ns: u64| self.origin_unix_ns.saturating_add(ns);
        let line = format!(
            "{{\"start_unix_ns\":{},\"end_unix_ns\":{},\"cause\":\"{}\",\"subscription\":{},\"records\":{},\"bytes\":{}}}\n",
            unix(interval.start_ns),
            unix(interval.end_ns),
            CAUSES[usize::from(interval.cause)],
            interval.subscription,
            interval.loss.records,
            interval.loss.bytes
        );
        if self.written + line.len() as u64 > self.max_bytes {
            if let Some(mut file) = self.file.take() {
                file.flush()?;
            }
            std::fs::rename(&self.path, rotated(&self.path))?;
            self.start_file()?;
        }
        let file = self.file.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        file.write_all(line.as_bytes())?;
        self.written += line.len() as u64;
        Ok(())
    }

    pub(crate) fn flush(&mut self) -> std::io::Result<()> {
        match self.file.as_mut() {
            Some(file) => file.flush(),
            None => Ok(()),
        }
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
                stats.failed.store(true, Ordering::Release);
                stats.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
        if wrote && writer.flush().is_err() {
            stats.failed.store(true, Ordering::Release);
        }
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
        let out = drain(&mut rx);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(
            (out[0].cause, out[0].subscription, out[0].loss),
            (5, 0, v(2))
        );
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
        assert_eq!(out.len(), PER_SECOND);
        assert_eq!(stats.coarsened.load(Ordering::Relaxed), extra as u64);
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
        let dir = std::env::temp_dir().join(format!(
            "dot-logger-lossfile-{}-{}",
            std::process::id(),
            line!()
        ));
        std::fs::create_dir_all(&dir).unwrap();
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
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
