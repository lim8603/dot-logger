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
}

impl Section {
    /// Every section, in declaration order.
    pub const ALL: [Section; 9] = [
        Section::NetworkItem,
        Section::HubLockWait,
        Section::HubLockHold,
        Section::ServerChunk,
        Section::ServerEncode,
        Section::ServerAck,
        Section::ClientFrame,
        Section::ClientHandoff,
        Section::ObserveCopy,
    ];
}

impl Counter {
    /// Every counter, in declaration order.
    pub const ALL: [Counter; 10] = [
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
    ];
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
}

#[cfg(feature = "profiling")]
struct Slot {
    count: AtomicU64,
    total: AtomicU64,
    max: AtomicU64,
}

#[cfg(feature = "profiling")]
#[allow(clippy::declare_interior_mutable_const)]
const SLOT: Slot = Slot {
    count: AtomicU64::new(0),
    total: AtomicU64::new(0),
    max: AtomicU64::new(0),
};
#[cfg(feature = "profiling")]
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicU64 = AtomicU64::new(0);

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
        let s = &SECTIONS[self.section as usize];
        s.count.fetch_add(1, Ordering::Relaxed);
        s.total.fetch_add(ns, Ordering::Relaxed);
        s.max.fetch_max(ns, Ordering::Relaxed);
    }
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
        assert_eq!(Section::ALL.len(), Section::ObserveCopy as usize + 1);
        assert_eq!(Counter::ALL.len(), Counter::ClientAcks as usize + 1);
    }
}
