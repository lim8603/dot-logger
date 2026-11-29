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
use std::sync::atomic::{AtomicU64, Ordering};

/// Entry slots kept free for stage 4 markers (K = 4) and the shutdown marker.
pub(crate) const CONTROL_SLOTS: usize = 5;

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

#[derive(Default)]
struct Stats {
    observed: Pair,
    copied: Pair,
    ring_full: Pair,
    copy_budget_dropped: Pair,
    switched_off: Pair,
    output_failed: Pair,
}
impl Stats {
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

/// Dispatcher side, owned by the router.
pub(crate) struct Observer {
    pub(crate) id: u32,
    copy_bytes_per_turn: usize,
    enabled: bool,
    entries: rtrb::Producer<CapturedRecord>,
    payload: rtrb::Producer<u8>,
    stats: Arc<Stats>,
    _reservation: crate::query::Reservation,
}

/// Consumer side: `Send + 'static`, independent of the capture owner.
pub struct ObserverReader {
    entries: rtrb::Consumer<CapturedRecord>,
    payload: rtrb::Consumer<u8>,
    stats: Arc<Stats>,
}

/// External bytes one observer reserves: the payload area, the entry area
/// with its control slots, the fixed ring headers and counters, and the boxed
/// dispatcher side.
pub(crate) fn reservation_bytes(config: &ObserverConfig) -> Option<usize> {
    config
        .ring_records
        .checked_add(CONTROL_SLOTS)?
        .checked_mul(size_of::<CapturedRecord>())?
        .checked_add(config.ring_bytes)?
        .checked_add(2 * size_of::<rtrb::RingBuffer<u8>>())?
        .checked_add(size_of::<Stats>() + 2 * size_of::<usize>())?
        // The boxed dispatcher side itself.
        .checked_add(size_of::<Observer>())
        .filter(|n| *n <= isize::MAX as usize)
}

impl Observer {
    pub(crate) fn new(
        config: &ObserverConfig,
        reservation: crate::query::Reservation,
    ) -> (Self, ObserverReader) {
        let (entries, entries_read) = rtrb::RingBuffer::new(config.ring_records + CONTROL_SLOTS);
        let (payload, payload_read) = rtrb::RingBuffer::new(config.ring_bytes);
        let stats = Arc::new(Stats::default());
        (
            Self {
                id: config.id,
                copy_bytes_per_turn: config.copy_bytes_per_turn,
                enabled: config.enabled,
                entries,
                payload,
                stats: Arc::clone(&stats),
                _reservation: reservation,
            },
            ObserverReader {
                entries: entries_read,
                payload: payload_read,
                stats,
            },
        )
    }
    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub(crate) fn counts(&self) -> ObserverCounts {
        self.stats.counts()
    }
    /// Copy one observed record within its dispatch. `turn_bytes` is the
    /// payload already copied in this turn.
    pub(crate) fn observe(
        &mut self,
        record: &CapturedRecord,
        bytes: &[u8],
        turn_bytes: &mut usize,
    ) {
        let len = bytes.len();
        self.stats.observed.add(len);
        if !self.enabled {
            self.stats.switched_off.add(len);
            return;
        }
        if len > self.copy_bytes_per_turn.saturating_sub(*turn_bytes) {
            self.stats.copy_budget_dropped.add(len);
            return;
        }
        // Records may use every entry slot except the reserved control slots.
        if self.entries.slots() <= CONTROL_SLOTS || self.payload.slots() < len {
            self.stats.ring_full.add(len);
            return;
        }
        if len > 0 {
            let Ok(mut chunk) = self.payload.write_chunk(len) else {
                self.stats.ring_full.add(len);
                return;
            };
            let (first, second) = chunk.as_mut_slices();
            let split = first.len();
            first.copy_from_slice(&bytes[..split]);
            second.copy_from_slice(&bytes[split..]);
            chunk.commit_all();
        }
        // The payload is published first; the entry makes it visible.
        if self.entries.push(*record).is_err() {
            // Unreachable: free slots were checked above and only we push.
            self.stats.ring_full.add(len);
            return;
        }
        *turn_bytes += len;
        self.stats.copied.add(len);
    }
}

impl ObserverReader {
    /// Take the next record into `out`. A buffer shorter than the payload
    /// returns `BufferTooSmall` and leaves the entry in the ring.
    pub fn try_next(
        &mut self,
        out: &mut [u8],
    ) -> Result<Option<ObservedRecord>, ObserverReadError> {
        let Ok(&record) = self.entries.peek() else {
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
        Ok(Some(ObservedRecord { record, len }))
    }
    /// L1 counters, the same values the dispatcher reports.
    pub fn counts(&self) -> ObserverCounts {
        self.stats.counts()
    }
    /// Records and payload bytes still in the ring.
    pub fn backlog(&self) -> Volume {
        Volume {
            records: self.entries.slots() as u64,
            bytes: self.payload.slots() as u64,
        }
    }
}
