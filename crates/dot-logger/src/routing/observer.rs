//! Copy observer ring (MS-013 §5.1, API §25.1, TASK-049 S3).
//!
//! Two single-producer/single-consumer rings share one order: an entry ring of
//! `CapturedRecord`s and a payload byte ring. The dispatcher publishes the
//! payload bytes first and then the entry; the reader takes an entry and only
//! then its bytes, so an entry it sees always has its payload. Entry order is
//! the ring sequence the stage 4 markers share; their slots are reserved now.
//! The observer never holds a payload guard and never takes part in completion.

use super::{ObservedRecord, ObserverConfig, ObserverCounts, ObserverReadError, Volume};
use crate::capture::CapturedRecord;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering, fence};

/// Entry slots kept free for stage 4 markers (K = 4) and the shutdown marker.
pub(crate) const CONTROL_SLOTS: usize = 5;

/// One ring entry: the record and whether its payload is a raw original
/// (subscriptions may opt out of originals).
#[derive(Clone, Copy)]
struct Entry {
    record: CapturedRecord,
    original: bool,
}

#[derive(Default)]
struct Pair {
    records: AtomicU64,
    bytes: AtomicU64,
}
impl Pair {
    fn add(&self, bytes: usize) {
        self.records.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes as u64, Ordering::Relaxed);
    }
    fn get(&self) -> Volume {
        Volume {
            records: self.records.load(Ordering::Acquire),
            bytes: self.bytes.load(Ordering::Acquire),
        }
    }
}

/// L1 counters behind a sequence lock: the single writer (dispatcher) makes
/// the sequence odd while it updates one record's counters, so a reader can
/// take a consistent snapshot (REV-085 RV-284).
#[derive(Default)]
struct Stats {
    seq: AtomicU64,
    observed: Pair,
    copied: Pair,
    ring_full: Pair,
    copy_budget_dropped: Pair,
    switched_off: Pair,
    output_failed: Pair,
}
impl Stats {
    /// One record's L1 update: `observed` and its outcome together.
    fn record(&self, outcome: &Pair, bytes: usize) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        fence(Ordering::Release);
        self.observed.add(bytes);
        outcome.add(bytes);
        self.seq.fetch_add(1, Ordering::Release);
    }
    /// A consistent snapshot, or `None` if three attempts met an update.
    fn snapshot(&self) -> Option<ObserverCounts> {
        for _ in 0..3 {
            let before = self.seq.load(Ordering::Acquire);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let counts = self.counts();
            fence(Ordering::Acquire);
            if self.seq.load(Ordering::Relaxed) == before {
                return Some(counts);
            }
        }
        None
    }
    fn counts(&self) -> ObserverCounts {
        ObserverCounts {
            observed: self.observed.get(),
            copied: self.copied.get(),
            ring_full: self.ring_full.get(),
            copy_budget_dropped: self.copy_budget_dropped.get(),
            switched_off: self.switched_off.get(),
            output_failed: self.output_failed.get(),
        }
    }
}

/// State both ring ends share. The ring memory is freed when both ends are
/// gone, so its external reservation lives here and is returned only then,
/// whichever end goes last (REV-085 RV-281).
struct Shared {
    stats: Stats,
    /// The reader's last consistent snapshot. Only the reader writes it;
    /// plain atomics, so no lock needs a first-use allocation (REV-085 RV-288).
    last: [AtomicU64; 12],
    _reservation: crate::query::Reservation,
}
impl Shared {
    fn store_last(&self, c: &ObserverCounts) {
        for (slot, v) in self.last.iter().zip(flatten(c)) {
            slot.store(v, Ordering::Relaxed);
        }
    }
    fn load_last(&self) -> ObserverCounts {
        let v: [u64; 12] = std::array::from_fn(|i| self.last[i].load(Ordering::Relaxed));
        let pair = |i: usize| Volume {
            records: v[2 * i],
            bytes: v[2 * i + 1],
        };
        ObserverCounts {
            observed: pair(0),
            copied: pair(1),
            ring_full: pair(2),
            copy_budget_dropped: pair(3),
            switched_off: pair(4),
            output_failed: pair(5),
        }
    }
}
fn flatten(c: &ObserverCounts) -> [u64; 12] {
    let parts = [
        c.observed,
        c.copied,
        c.ring_full,
        c.copy_budget_dropped,
        c.switched_off,
        c.output_failed,
    ];
    std::array::from_fn(|i| {
        let v = parts[i / 2];
        if i % 2 == 0 { v.records } else { v.bytes }
    })
}

/// The router's one boxed observer allocation: the dispatcher side and the
/// reader until `Router::take_observer` hands it out.
pub(crate) struct Slot {
    pub(crate) observer: Observer,
    pub(crate) reader: Option<ObserverReader>,
}

/// Dispatcher side, owned by the router.
pub(crate) struct Observer {
    pub(crate) id: u32,
    copy_bytes_per_turn: usize,
    enabled: bool,
    /// The observing output failed: later records count `output_failed`.
    failed: bool,
    entries: rtrb::Producer<Entry>,
    payload: rtrb::Producer<u8>,
    shared: Arc<Shared>,
}

/// Consumer side: `Send + 'static`, independent of the capture owner. It
/// keeps the ring's external reservation alive while it exists.
pub struct ObserverReader {
    entries: rtrb::Consumer<Entry>,
    payload: rtrb::Consumer<u8>,
    shared: Arc<Shared>,
}

/// External bytes one observer reserves: the payload area, the entry area
/// with its control slots, the fixed ring headers and counters, and the boxed
/// slot holding both ends.
pub(crate) fn reservation_bytes(config: &ObserverConfig) -> Option<usize> {
    config
        .ring_records
        .checked_add(CONTROL_SLOTS)?
        .checked_mul(size_of::<Entry>())?
        .checked_add(config.ring_bytes)?
        .checked_add(2 * size_of::<rtrb::RingBuffer<u8>>())?
        .checked_add(size_of::<Shared>() + 2 * size_of::<usize>())?
        // The boxed dispatcher side itself.
        .checked_add(size_of::<Slot>())
        .filter(|n| *n <= isize::MAX as usize)
}

impl Observer {
    pub(crate) fn new(
        config: &ObserverConfig,
        reservation: crate::query::Reservation,
    ) -> (Self, ObserverReader) {
        let (entries, entries_read) = rtrb::RingBuffer::new(config.ring_records + CONTROL_SLOTS);
        let (payload, payload_read) = rtrb::RingBuffer::new(config.ring_bytes);
        let shared = Arc::new(Shared {
            stats: Stats::default(),
            last: Default::default(),
            _reservation: reservation,
        });
        (
            Self {
                id: config.id,
                copy_bytes_per_turn: config.copy_bytes_per_turn,
                enabled: config.enabled,
                failed: false,
                entries,
                payload,
                shared: Arc::clone(&shared),
            },
            ObserverReader {
                entries: entries_read,
                payload: payload_read,
                shared,
            },
        )
    }
    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    #[cfg(feature = "remote")]
    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }
    /// The observing output failed for good (MS-013 §5.4 감독 정산 ①):
    /// nothing more is copied.
    pub(crate) fn set_failed(&mut self) {
        self.failed = true;
    }
    /// Records copied so far; exact on the dispatcher thread.
    pub(crate) fn copied_records(&self) -> u64 {
        self.shared.stats.copied.records.load(Ordering::Relaxed)
    }
    /// Exact on the dispatcher thread, the only writer.
    pub(crate) fn counts(&self) -> ObserverCounts {
        self.shared.stats.counts()
    }
    /// Copy one observed record within its dispatch. `turn_bytes` is the
    /// payload already copied in this turn.
    pub(crate) fn observe(
        &mut self,
        record: &CapturedRecord,
        bytes: &[u8],
        original: bool,
        turn_bytes: &mut usize,
    ) {
        let len = bytes.len();
        let stats = &self.shared.stats;
        if self.failed {
            stats.record(&stats.output_failed, len);
            return;
        }
        if !self.enabled {
            stats.record(&stats.switched_off, len);
            return;
        }
        if len > self.copy_bytes_per_turn.saturating_sub(*turn_bytes) {
            stats.record(&stats.copy_budget_dropped, len);
            return;
        }
        // Records may use every entry slot except the reserved control slots.
        if self.entries.slots() <= CONTROL_SLOTS || self.payload.slots() < len {
            stats.record(&stats.ring_full, len);
            return;
        }
        if len > 0 {
            let Ok(mut chunk) = self.payload.write_chunk(len) else {
                stats.record(&stats.ring_full, len);
                return;
            };
            let (first, second) = chunk.as_mut_slices();
            let split = first.len();
            first.copy_from_slice(&bytes[..split]);
            second.copy_from_slice(&bytes[split..]);
            chunk.commit_all();
        }
        // The payload is published first; the entry makes it visible.
        if self
            .entries
            .push(Entry {
                record: *record,
                original,
            })
            .is_err()
        {
            // Unreachable: free slots were checked above and only we push.
            stats.record(&stats.ring_full, len);
            return;
        }
        *turn_bytes += len;
        stats.record(&stats.copied, len);
    }
}

impl ObserverReader {
    /// Take the next record into `out`. A buffer shorter than the payload
    /// returns `BufferTooSmall` and leaves the entry in the ring.
    pub fn try_next(
        &mut self,
        out: &mut [u8],
    ) -> Result<Option<ObservedRecord>, ObserverReadError> {
        let Ok(&Entry { record, original }) = self.entries.peek() else {
            return Ok(None);
        };
        let len = record.payload_len;
        if out.len() < len {
            return Err(ObserverReadError::BufferTooSmall { needed: len });
        }
        if len > 0 {
            let Ok(chunk) = self.payload.read_chunk(len) else {
                // The producer publishes bytes before the entry.
                return Ok(None);
            };
            let (first, second) = chunk.as_slices();
            out[..first.len()].copy_from_slice(first);
            out[first.len()..len].copy_from_slice(second);
            chunk.commit_all();
        }
        let _ = self.entries.pop();
        Ok(Some(ObservedRecord {
            record,
            len,
            original,
        }))
    }
    /// A consistent L1 snapshot taken while the dispatcher may be running:
    /// it always satisfies `is_conserved()`. When three attempts meet an
    /// update, it is the previous consistent snapshot (it can lag). Exact
    /// values belong to `Dispatcher::observer_counts` or to a quiet ring.
    pub fn counts(&self) -> ObserverCounts {
        match self.shared.stats.snapshot() {
            Some(counts) => {
                self.shared.store_last(&counts);
                counts
            }
            None => self.shared.load_last(),
        }
    }
    /// A handle on the L1 counters for other readers (facade `Health`).
    #[cfg(feature = "remote")]
    pub(crate) fn stats(&self) -> ObserverStats {
        ObserverStats {
            shared: Arc::clone(&self.shared),
        }
    }
    /// Records and payload bytes still in the ring. A sample of two rings:
    /// while the dispatcher runs, `bytes` can include the payload of an
    /// entry not yet published; `records` counts published entries only.
    pub fn backlog(&self) -> Volume {
        Volume {
            records: self.entries.slots() as u64,
            bytes: self.payload.slots() as u64,
        }
    }
}

#[cfg(feature = "remote")]
/// L1 counters for readers other than the ring reader. It keeps the ring's
/// external reservation until dropped, which only delays its return.
#[derive(Clone)]
pub(crate) struct ObserverStats {
    shared: Arc<Shared>,
}
#[cfg(feature = "remote")]
impl ObserverStats {
    /// A consistent snapshot, or `None` when three attempts met an update.
    /// It does not touch the reader's own last-snapshot cache.
    pub(crate) fn snapshot(&self) -> Option<ObserverCounts> {
        self.shared.stats.snapshot()
    }
}
