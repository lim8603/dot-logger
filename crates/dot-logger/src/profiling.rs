//! Opt-in cost measurement of the network output path (feature `profiling`,
//! MS-013 K14): the dispatcher's copy of an observed record into the copy
//! ring ([`Section::ObserveCopy`](crate::profiling::Section::ObserveCopy)), the network thread, the hub and server,
//! and the client.
//!
//! Each [`Section`](crate::profiling::Section) accumulates how often it ran, its total and its longest
//! time; each [`Counter`](crate::profiling::Counter) counts events whose ratios explain per-record cost
//! (frames per record, ACKs per request, contended locks). Values are
//! process-wide: several loggers (and a client in the same process) add to
//! the same totals. [`reset`](crate::profiling::reset) starts a new measurement.
//!
//! **Not covered by SemVer.** Section and counter names, their boundaries and
//! this module's shape can change in any release; it exists for measurement
//! harnesses. With the feature on every section reads the monotonic clock
//! twice (tens of nanoseconds each), so state "profiling on" with any number
//! measured this way. Without the feature nothing is compiled in.

// Without the feature this module is crate-private and `reset` is absent.
#![cfg_attr(not(feature = "profiling"), allow(rustdoc::broken_intra_doc_links))]

#[cfg(feature = "profiling")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(feature = "profiling")]
use std::time::Instant;

/// A timed part of the network output path.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Section {
    /// Network thread: one ring item, from reading it out of the copy ring
    /// to its item end in the hub (all offers included).
    NetworkItem,
    /// Any thread: waiting to take the hub's accounting lock.
    HubLockWait,
    /// Any thread: holding the hub's accounting lock.
    HubLockHold,
    /// Remote thread: cutting the next chunk of a queued copy (`next`).
    ServerChunk,
    /// Remote thread: building the wire frame of a chunk.
    ServerEncode,
    /// Remote thread: settling one Ack request.
    ServerAck,
    /// Client: checking and reassembling one received frame.
    ClientFrame,
    /// Client: handing a record to the consumer and queueing its ACK.
    ClientHandoff,
    /// Dispatcher thread: copying one observed record into the copy ring,
    /// from the payload write through publishing its entry (records that
    /// pass the switch, budget and room checks; refusals are not timed).
    ObserveCopy,
    /// Raw slot, `Loaned`: from the acquire that granted it to publishing the
    /// record (or returning the unused loan). The producer fills the payload
    /// and runs the admission checks in this stage.
    RawLoaned,
    /// Raw slot, `Queued`: from publishing to the dispatcher taking the
    /// payload. This is the wait in the producer's ingress queue.
    RawQueued,
    /// Raw slot, `InUse`: from the dispatcher's take to the last holder
    /// dropping the shared payload (dispatcher, file queue, file write and the
    /// observer copy all sit inside it).
    RawInUse,
    /// Raw slot, `ReturnPending`: from the last holder's drop to the reclaim
    /// scan freeing the slot, which runs once per dispatcher turn.
    RawReturnPending,
    /// Dispatcher thread: from taking a record's payload to the end of its
    /// target submissions and its observer copy; the part of `RawInUse` the
    /// dispatcher itself accounts for.
    DispatchHold,
    /// File thread: a delivery's wait in the target queue, from the
    /// dispatcher's submit to the file thread taking it. A logger that writes
    /// its file straight from the writers' queues has no target queue.
    TargetQueue,
    /// File thread: one batch's wait, from taking its first record to the
    /// start of its write (bounded by the batching wait).
    BatchHold,
    /// File thread: writing one batch, until its records are released.
    BatchWrite,
    /// Client: from receiving a frame's record to queueing its ACK, as the
    /// consumer's hand-off sees it (one outstanding record at a time).
    ClientFrameToAck,
    /// Client: the oldest ACK of an RPC waiting in the queue until the RPC is
    /// sent.
    ClientAckQueue,
    /// Client: one ACK RPC, from spawn until its task finished.
    ClientAckRpc,
    /// Client: a finished ACK RPC waiting until the client reaps it.
    ClientAckReapLag,
    /// Client: one ACK RPC from its oldest ACK being queued until the RPC is
    /// reaped (queue + RPC + reap lag).
    ClientAckCycle,
    /// Hub: a queued copy waiting until its last chunk is handed to the
    /// stream (window time before the send).
    ServerSendWait,
    /// Hub: a sent copy waiting until its ACK settled (window time after the
    /// send: transport, client, ACK queue and RPC).
    ServerAckWait,
    /// Hub: a copy's whole stay in the subscription window, from its offer
    /// to its ACK (send wait + ACK wait). Little's law: records per window /
    /// this time bounds the lossless rate.
    ServerWindowHold,
}

/// A counted event of the network output path.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Counter {
    /// Host turns that woke the network thread.
    NetworkWakes,
    /// Times the network thread parked on an empty ring.
    NetworkParks,
    /// Hub lock acquisitions that found the lock held.
    HubLockContended,
    /// Chunks the server handed to subscription streams.
    FramesSent,
    /// Copies whose last chunk the server handed over.
    RecordsSent,
    /// Ack requests the server settled.
    AckRequests,
    /// ACK items in those requests.
    AcksReceived,
    /// Record frames the client received.
    ClientFrames,
    /// Ack requests the client sent.
    ClientAckRequests,
    /// ACK items in those requests.
    ClientAcks,
    /// `try_acquire` found no free slot in the raw pool.
    AcquireRefusedPool,
    /// `try_acquire` refused for another reason (closing, too large,
    /// generation exhausted, no raw pool).
    AcquireRefusedOther,
    /// Slots in state `Loaned`, summed over every pool refusal.
    AcquireRefusedLoaned,
    /// Slots in state `Queued`, summed over every pool refusal.
    AcquireRefusedQueued,
    /// Slots in state `InUse`, summed over every pool refusal.
    AcquireRefusedInUse,
    /// Slots in state `ReturnPending`, summed over every pool refusal.
    AcquireRefusedReturnPending,
    /// `try_record_raw` refused: the record queue had no room. It has room for
    /// every raw slot, so anything but zero is a defect.
    RawRefusedQueue,
    /// `try_record_raw` refused: the completion table had no room.
    RawRefusedCompletion,
    /// Batches the file thread wrote.
    FileBatches,
    /// Records in those batches.
    FileBatchRecords,
}

impl Section {
    /// Every section, in declaration order.
    pub const ALL: [Section; 25] = [
        Section::NetworkItem,
        Section::HubLockWait,
        Section::HubLockHold,
        Section::ServerChunk,
        Section::ServerEncode,
        Section::ServerAck,
        Section::ClientFrame,
        Section::ClientHandoff,
        Section::ObserveCopy,
        Section::RawLoaned,
        Section::RawQueued,
        Section::RawInUse,
        Section::RawReturnPending,
        Section::DispatchHold,
        Section::TargetQueue,
        Section::BatchHold,
        Section::BatchWrite,
        Section::ClientFrameToAck,
        Section::ClientAckQueue,
        Section::ClientAckRpc,
        Section::ClientAckReapLag,
        Section::ClientAckCycle,
        Section::ServerSendWait,
        Section::ServerAckWait,
        Section::ServerWindowHold,
    ];
}

impl Counter {
    /// Every counter, in declaration order.
    pub const ALL: [Counter; 20] = [
        Counter::NetworkWakes,
        Counter::NetworkParks,
        Counter::HubLockContended,
        Counter::FramesSent,
        Counter::RecordsSent,
        Counter::AckRequests,
        Counter::AcksReceived,
        Counter::ClientFrames,
        Counter::ClientAckRequests,
        Counter::ClientAcks,
        Counter::AcquireRefusedPool,
        Counter::AcquireRefusedOther,
        Counter::AcquireRefusedLoaned,
        Counter::AcquireRefusedQueued,
        Counter::AcquireRefusedInUse,
        Counter::AcquireRefusedReturnPending,
        Counter::RawRefusedQueue,
        Counter::RawRefusedCompletion,
        Counter::FileBatches,
        Counter::FileBatchRecords,
    ];
}

/// Buckets of the per-section histogram: bucket `i` holds runs of
/// `2^i ..= 2^(i+1) - 1` ns (bucket 0 also holds 0 ns), the last one
/// everything longer.
pub const BUCKETS: usize = 32;

/// The histogram bucket of a run of `ns` nanoseconds.
#[cfg(feature = "profiling")]
pub(crate) fn bucket(ns: u64) -> usize {
    (ns.max(1).ilog2() as usize).min(BUCKETS - 1)
}

/// Accumulated time of one section.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct Timing {
    /// Times the section ran.
    pub count: u64,
    /// Total nanoseconds.
    pub total_ns: u64,
    /// Longest single run, nanoseconds.
    pub max_ns: u64,
    /// Runs per log2 bucket, see [`BUCKETS`].
    pub buckets: [u64; BUCKETS],
}

impl Timing {
    /// Upper bound, in nanoseconds, of the bucket holding the `q`-quantile
    /// (`0.0 ..= 1.0`) of the runs, capped at the longest run; 0 without
    /// runs. A power-of-two resolution: the true value is at most 2x lower.
    pub fn quantile_ns(&self, q: f64) -> u64 {
        let seen: u64 = self.buckets.iter().sum();
        if seen == 0 {
            return 0;
        }
        let want = ((seen as f64 * q.clamp(0.0, 1.0)).ceil() as u64).max(1);
        let mut cumulative = 0;
        for (i, n) in self.buckets.iter().enumerate() {
            cumulative += n;
            if cumulative >= want {
                // The last bucket holds every run beyond its nominal bound,
                // so only the longest run limits it.
                let upper = if i + 1 >= BUCKETS {
                    u64::MAX
                } else {
                    (1u64 << (i + 1)) - 1
                };
                return upper.min(self.max_ns);
            }
        }
        self.max_ns
    }
}

#[cfg(feature = "profiling")]
struct Slot {
    count: AtomicU64,
    total: AtomicU64,
    max: AtomicU64,
    buckets: [AtomicU64; BUCKETS],
}

#[cfg(feature = "profiling")]
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "profiling")]
#[allow(clippy::declare_interior_mutable_const)]
const SLOT: Slot = Slot {
    count: AtomicU64::new(0),
    total: AtomicU64::new(0),
    max: AtomicU64::new(0),
    buckets: [ZERO; BUCKETS],
};

#[cfg(feature = "profiling")]
static SECTIONS: [Slot; Section::ALL.len()] = [SLOT; Section::ALL.len()];
#[cfg(feature = "profiling")]
static COUNTERS: [AtomicU64; Counter::ALL.len()] = [ZERO; Counter::ALL.len()];

/// The accumulated time of `section`.
#[cfg(feature = "profiling")]
pub fn timing(section: Section) -> Timing {
    let s = &SECTIONS[section as usize];
    Timing {
        count: s.count.load(Ordering::Relaxed),
        total_ns: s.total.load(Ordering::Relaxed),
        max_ns: s.max.load(Ordering::Relaxed),
        buckets: std::array::from_fn(|i| s.buckets[i].load(Ordering::Relaxed)),
    }
}

/// The current value of `counter`.
#[cfg(feature = "profiling")]
pub fn count(counter: Counter) -> u64 {
    COUNTERS[counter as usize].load(Ordering::Relaxed)
}

/// Zero every section and counter. Sections running meanwhile still add.
#[cfg(feature = "profiling")]
pub fn reset() {
    for s in &SECTIONS {
        s.count.store(0, Ordering::Relaxed);
        s.total.store(0, Ordering::Relaxed);
        s.max.store(0, Ordering::Relaxed);
        for b in &s.buckets {
            b.store(0, Ordering::Relaxed);
        }
    }
    for c in &COUNTERS {
        c.store(0, Ordering::Relaxed);
    }
}

/// A running section; its time is added when it drops. Without the feature
/// it is empty and reads no clock.
#[must_use = "a section is measured until the span drops"]
pub struct Span {
    #[cfg(feature = "profiling")]
    section: Section,
    #[cfg(feature = "profiling")]
    start: Instant,
}

/// Start timing `section` (for workspace crates; not a stable interface).
#[doc(hidden)]
#[inline]
#[cfg_attr(not(feature = "profiling"), allow(unused_variables))]
pub fn span(section: Section) -> Span {
    Span {
        #[cfg(feature = "profiling")]
        section,
        #[cfg(feature = "profiling")]
        start: Instant::now(),
    }
}

impl Span {
    /// Drop without adding time: the section did not happen after all.
    #[doc(hidden)]
    #[inline]
    pub fn cancel(self) {
        #[cfg(feature = "profiling")]
        std::mem::forget(self);
    }
}

/// Add `n` to `counter` (for workspace crates; not a stable interface).
#[doc(hidden)]
#[inline]
#[cfg_attr(not(feature = "profiling"), allow(unused_variables))]
pub fn add(counter: Counter, n: u64) {
    #[cfg(feature = "profiling")]
    COUNTERS[counter as usize].fetch_add(n, Ordering::Relaxed);
}

#[cfg(feature = "profiling")]
impl Drop for Span {
    fn drop(&mut self) {
        let ns = u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        record(self.section, ns);
    }
}

/// Add one run of `ns` nanoseconds to `section`, for a stage measured from
/// two stamps rather than one scope (for workspace crates; not a stable
/// interface).
#[doc(hidden)]
#[inline]
#[cfg_attr(not(feature = "profiling"), allow(unused_variables))]
pub fn record(section: Section, ns: u64) {
    #[cfg(feature = "profiling")]
    {
        let s = &SECTIONS[section as usize];
        s.count.fetch_add(1, Ordering::Relaxed);
        s.total.fetch_add(ns, Ordering::Relaxed);
        s.max.fetch_max(ns, Ordering::Relaxed);
        s.buckets[bucket(ns)].fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(feature = "profiling")]
static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Nanoseconds on one process-wide monotonic clock, for stamps that travel
/// between threads (for workspace crates; not a stable interface). Never 0:
/// stamps use 0 for "not set".
#[doc(hidden)]
#[cfg(feature = "profiling")]
pub fn now_ns() -> u64 {
    u64::try_from(EPOCH.get_or_init(Instant::now).elapsed().as_nanos())
        .unwrap_or(u64::MAX)
        .max(1)
}

/// Start the clock of [`now_ns`] now, from a non-RT thread, so no real-time
/// thread ever takes part in its one-time initialisation.
#[doc(hidden)]
#[cfg(feature = "profiling")]
pub(crate) fn warm() {
    let _ = now_ns();
}

#[cfg(all(test, feature = "profiling"))]
mod tests {
    use super::*;

    #[test]
    fn sections_and_counters_accumulate_and_reset() {
        // Process-wide values: other tests may add, so compare differences.
        let before = timing(Section::ClientHandoff);
        {
            let _s = span(Section::ClientHandoff);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let after = timing(Section::ClientHandoff);
        assert!(after.count > before.count);
        assert!(after.total_ns >= before.total_ns + 2_000_000);
        assert!(after.max_ns >= 2_000_000);
        let c = count(Counter::ClientAcks);
        add(Counter::ClientAcks, 3);
        assert!(count(Counter::ClientAcks) >= c + 3);
        assert_eq!(Section::ALL.len(), Section::ServerWindowHold as usize + 1);
        assert_eq!(Counter::ALL.len(), Counter::FileBatchRecords as usize + 1);
        for (i, section) in Section::ALL.iter().enumerate() {
            assert_eq!(*section as usize, i, "ALL follows declaration order");
        }
        for (i, counter) in Counter::ALL.iter().enumerate() {
            assert_eq!(*counter as usize, i, "ALL follows declaration order");
        }
    }

    #[test]
    fn a_stage_run_lands_in_its_log2_bucket() {
        assert_eq!(bucket(0), 0);
        assert_eq!(bucket(1), 0);
        assert_eq!(bucket(2), 1);
        assert_eq!(bucket(1_023), 9);
        assert_eq!(bucket(1_024), 10);
        assert_eq!(bucket(u64::MAX), BUCKETS - 1);
        let before = timing(Section::ClientAckReapLag);
        record(Section::ClientAckReapLag, 1_500_000);
        let after = timing(Section::ClientAckReapLag);
        assert_eq!(after.count, before.count + 1);
        assert_eq!(after.total_ns, before.total_ns + 1_500_000);
        assert_eq!(
            after.buckets[bucket(1_500_000)],
            before.buckets[bucket(1_500_000)] + 1
        );
    }

    #[test]
    fn quantiles_come_from_the_buckets_and_stay_below_the_maximum() {
        let mut t = Timing::default();
        assert_eq!(t.quantile_ns(0.5), 0);
        // 90 runs near 1 us (bucket 10), 10 runs near 1 ms (bucket 19).
        t.buckets[10] = 90;
        t.buckets[19] = 10;
        t.max_ns = 1_000_000;
        assert_eq!(t.quantile_ns(0.5), 2_047);
        assert_eq!(t.quantile_ns(0.9), 2_047);
        assert_eq!(t.quantile_ns(0.95), 1_000_000);
        assert_eq!(t.quantile_ns(1.0), 1_000_000);
    }

    #[test]
    fn the_last_bucket_keeps_runs_beyond_its_nominal_bound() {
        let mut t = Timing::default();
        t.buckets[BUCKETS - 1] = 3;
        t.max_ns = 5_000_000_000;
        assert_eq!(bucket(t.max_ns), BUCKETS - 1);
        assert_eq!(t.quantile_ns(0.5), 5_000_000_000);
        assert_eq!(t.quantile_ns(1.0), 5_000_000_000);
        // Zero-length runs only: nothing above zero to report.
        let mut zero = Timing::default();
        zero.buckets[0] = 2;
        assert_eq!(zero.quantile_ns(1.0), 0);
    }

    #[test]
    fn the_stamp_clock_never_runs_backwards() {
        assert!(now_ns() >= 1, "0 is reserved for an unset stamp");
        let a = now_ns();
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert!(now_ns() >= a + 1_000_000);
    }
}
