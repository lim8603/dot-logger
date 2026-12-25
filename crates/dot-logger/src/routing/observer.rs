//! Copy observer ring (MS-013 §5.1, API §25.1, TASK-049 S3).
//!
//! Two single-producer/single-consumer rings share one order: an entry ring of
//! `CapturedRecord`s and a payload byte ring. The dispatcher publishes the
//! payload bytes first and then the entry; the reader takes an entry and only
//! then its bytes, so an entry it sees always has its payload. Switch markers
//! share the entry ring, so records and markers keep one order (MS-013 §5.6
//! 「링 안 순서」); a marker's data sits in a control slot built at start.
//! The observer never holds a payload guard and never takes part in completion.

use super::{
    ObservedItem, ObservedMarker, ObservedRecord, ObserverConfig, ObserverCounts,
    ObserverReadError, Volume,
};
use crate::capture::CapturedRecord;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering, fence};

/// Switch markers in the ring at once (K, MS-013 §5.6): four toggles in a row
/// survive a stalled network thread. Each has its own control slot and
/// entry; there is no other control entry (the shutdown marker's fifth slot
/// went with TASK-052 S5 — the stop flag replaced it, 2026-12-11 Human).
pub(crate) const MARKER_SLOTS: usize = 4;

/// One ring entry: a record (and whether its payload is a raw original —
/// subscriptions may opt out of originals), or a switch marker by its
/// control slot.
#[derive(Clone, Copy)]
enum Entry {
    Record {
        record: CapturedRecord,
        original: bool,
    },
    #[cfg_attr(not(feature = "remote"), allow(dead_code))]
    Marker { slot: u8 },
}

/// One control slot: a marker's values, written by the dispatcher before it
/// pushes the marker's entry and read by the reader before it pops it.
struct ControlSlot {
    epoch: AtomicU64,
    enabled: AtomicBool,
    at_ns: AtomicU64,
    boundary: Box<[AtomicU64]>,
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
    /// Control slots, built at start (MS-013 §5.10): never allocated later.
    control: Box<[ControlSlot]>,
    /// Markers the reader took; the dispatcher counts the ones it pushed, so
    /// pushed − taken are in the ring.
    markers_taken: AtomicU64,
    /// Records the reader took; with `stats.copied.records` (the records
    /// pushed) it gives the records in the ring, apart from the markers
    /// (REV-093 RV-367·371).
    records_taken: AtomicU64,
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
    /// Records the ring holds at once (`ObserverConfig::ring_records`); the
    /// control slots are on top of it and never taken by records.
    ring_records: u64,
    enabled: bool,
    /// Markers pushed (dispatcher only).
    #[cfg_attr(not(feature = "remote"), allow(dead_code))]
    markers_pushed: u64,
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
/// with its control slots, the control slots' marker values (one boundary
/// per producer), the fixed ring headers and counters, and the boxed slot
/// holding both ends.
pub(crate) fn reservation_bytes(config: &ObserverConfig, producers: usize) -> Option<usize> {
    let control = producers
        .checked_mul(size_of::<AtomicU64>())?
        .checked_add(size_of::<ControlSlot>())?
        .checked_mul(MARKER_SLOTS)?;
    config
        .ring_records
        .checked_add(MARKER_SLOTS)?
        .checked_mul(size_of::<Entry>())?
        .checked_add(config.ring_bytes)?
        .checked_add(control)?
        .checked_add(2 * size_of::<rtrb::RingBuffer<u8>>())?
        .checked_add(size_of::<Shared>() + 2 * size_of::<usize>())?
        // The boxed dispatcher side itself.
        .checked_add(size_of::<Slot>())
        .filter(|n| *n <= isize::MAX as usize)
}

/// Bytes a reader's buffer needs for a marker's boundary: one little-endian
/// `u64` per producer.
pub(crate) fn marker_buffer_bytes(producers: usize) -> Option<usize> {
    producers.checked_mul(size_of::<u64>())
}

impl Observer {
    pub(crate) fn new(
        config: &ObserverConfig,
        producers: usize,
        reservation: crate::query::Reservation,
    ) -> (Self, ObserverReader) {
        let (entries, entries_read) = rtrb::RingBuffer::new(config.ring_records + MARKER_SLOTS);
        let (payload, payload_read) = rtrb::RingBuffer::new(config.ring_bytes);
        let control = (0..MARKER_SLOTS)
            .map(|_| ControlSlot {
                epoch: AtomicU64::new(0),
                enabled: AtomicBool::new(false),
                at_ns: AtomicU64::new(0),
                boundary: (0..producers).map(|_| AtomicU64::new(0)).collect(),
            })
            .collect();
        let shared = Arc::new(Shared {
            stats: Stats::default(),
            control,
            markers_taken: AtomicU64::new(0),
            records_taken: AtomicU64::new(0),
            last: Default::default(),
            _reservation: reservation,
        });
        (
            Self {
                id: config.id,
                copy_bytes_per_turn: config.copy_bytes_per_turn,
                ring_records: config.ring_records as u64,
                enabled: config.enabled,
                markers_pushed: 0,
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
    /// Room for one more switch marker (MS-013 §5.6 ③): fewer than K are in
    /// the ring. A failed output has no reader, so its markers are not kept
    /// and there is always room: the switch goes on working (§5.6 「네트워크
    /// 출력 실패 뒤」).
    #[cfg_attr(not(feature = "remote"), allow(dead_code))]
    pub(crate) fn marker_room(&self) -> bool {
        self.failed || self.markers_in_ring() < MARKER_SLOTS as u64
    }
    #[cfg_attr(not(feature = "remote"), allow(dead_code))]
    fn markers_in_ring(&self) -> u64 {
        self.markers_pushed
            .saturating_sub(self.shared.markers_taken.load(Ordering::Acquire))
    }
    /// Push a switch marker after the records copied so far (an OFF marker
    /// follows its last copied record, an ON marker precedes its first). The
    /// caller checked [`marker_room`](Self::marker_room); `false` if there
    /// was none. A failed output keeps no marker (`true`). Allocates nothing.
    #[cfg_attr(not(feature = "remote"), allow(dead_code))]
    pub(crate) fn push_marker(
        &mut self,
        epoch: u64,
        enabled: bool,
        at_ns: u64,
        boundary: &[u64],
    ) -> bool {
        if self.failed {
            return true;
        }
        if !self.marker_room() {
            return false;
        }
        // At most K − 1 markers are in the ring, so the slot this one takes
        // is free: unread markers hold `taken … pushed − 1`, and the reader
        // counts one taken only after reading its values (Release/Acquire).
        let index = (self.markers_pushed % MARKER_SLOTS as u64) as usize;
        let slot = &self.shared.control[index];
        slot.epoch.store(epoch, Ordering::Relaxed);
        slot.enabled.store(enabled, Ordering::Relaxed);
        slot.at_ns.store(at_ns, Ordering::Relaxed);
        for (cell, v) in slot.boundary.iter().zip(boundary) {
            cell.store(*v, Ordering::Relaxed);
        }
        // The push publishes the slot (the ring's release store).
        if self
            .entries
            .push(Entry::Marker { slot: index as u8 })
            .is_err()
        {
            // Unreachable: records never hold more than `ring_records`
            // entries, so the control entries are free.
            return false;
        }
        self.markers_pushed += 1;
        true
    }
    /// Records copied so far; exact on the dispatcher thread.
    pub(crate) fn copied_records(&self) -> u64 {
        self.shared.stats.copied.records.load(Ordering::Relaxed)
    }
    /// Entries published so far, records and markers; exact on the
    /// dispatcher thread. The host wakes the reader after a turn that
    /// changed it (K11, REV-093 RV-368).
    pub(crate) fn published(&self) -> u64 {
        self.copied_records().wrapping_add(self.markers_pushed)
    }
    /// Records in the ring: pushed − taken. A stale `records_taken` only
    /// overstates it, so records never exceed `ring_records`.
    fn records_in_ring(&self) -> u64 {
        self.copied_records()
            .saturating_sub(self.shared.records_taken.load(Ordering::Acquire))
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
        // Records have their own `ring_records` entries; markers waiting in
        // the control entries do not take them (MS-013 §5.1, RV-367).
        if self.records_in_ring() >= self.ring_records
            || self.payload.slots() < len
            || self.entries.is_full()
        {
            stats.record(&stats.ring_full, len);
            return;
        }
        // Only a record that is really copied is timed (feature `profiling`).
        let copy_span = crate::profiling::span(crate::profiling::Section::ObserveCopy);
        if len > 0 {
            let Ok(mut chunk) = self.payload.write_chunk(len) else {
                copy_span.cancel();
                stats.record(&stats.ring_full, len);
                return;
            };
            let (first, second) = chunk.as_mut_slices();
            let split = first.len();
            first.copy_from_slice(&bytes[..split]);
            second.copy_from_slice(&bytes[split..]);
            chunk.commit_all();
        }
        // The payload is published first; the entry makes it visible. The
        // record is counted before that: the reader may take and count it at
        // once, and L1 must not be behind L2 then.
        stats.record(&stats.copied, len);
        let pushed = self.entries.push(Entry::Record {
            record: *record,
            original,
        });
        // A free entry was checked above and only we push.
        debug_assert!(pushed.is_ok());
        #[cfg(test)]
        tests::AFTER_PUSH.with(|hook| {
            if let Some(hook) = hook.borrow_mut().as_mut() {
                hook();
            }
        });
        drop(copy_span);
        *turn_bytes += len;
    }
}

impl ObserverReader {
    /// Take the next item in ring order: a record, its payload into `out`, or
    /// a switch marker, its boundary into `out` as one little-endian `u64` per
    /// producer. A buffer too short for either returns `BufferTooSmall` and
    /// leaves the entry in the ring. Allocates nothing.
    pub fn try_next(&mut self, out: &mut [u8]) -> Result<Option<ObservedItem>, ObserverReadError> {
        let (record, original) = match self.entries.peek() {
            Err(_) => return Ok(None),
            Ok(&Entry::Record { record, original }) => (record, original),
            Ok(&Entry::Marker { slot }) => {
                let slot = &self.shared.control[usize::from(slot)];
                let len = slot.boundary.len() * size_of::<u64>();
                if out.len() < len {
                    return Err(ObserverReadError::BufferTooSmall { needed: len });
                }
                for (bytes, v) in out
                    .chunks_exact_mut(size_of::<u64>())
                    .zip(slot.boundary.iter())
                {
                    bytes.copy_from_slice(&v.load(Ordering::Relaxed).to_le_bytes());
                }
                let marker = ObservedMarker {
                    epoch: slot.epoch.load(Ordering::Relaxed),
                    enabled: slot.enabled.load(Ordering::Relaxed),
                    at_ns: slot.at_ns.load(Ordering::Relaxed),
                    producers: slot.boundary.len(),
                };
                let _ = self.entries.pop();
                // The slot is free once its values are read.
                self.shared.markers_taken.fetch_add(1, Ordering::Release);
                return Ok(Some(ObservedItem::Marker(marker)));
            }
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
        self.shared.records_taken.fetch_add(1, Ordering::Release);
        Ok(Some(ObservedItem::Record(ObservedRecord {
            record,
            len,
            original,
        })))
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
    /// Records and payload bytes still in the ring; switch markers are not
    /// records and are not counted (REV-093 RV-371). A sample of two rings:
    /// while the dispatcher runs, both can include a record whose entry is
    /// not yet published.
    pub fn backlog(&self) -> Volume {
        let pushed = self.shared.stats.copied.records.load(Ordering::Acquire);
        let taken = self.shared.records_taken.load(Ordering::Relaxed);
        Volume {
            records: pushed.saturating_sub(taken),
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

#[cfg(test)]
mod tests {
    //! Ring control area (TASK-052 S2-a, MS-013 §5.6 「링 안 순서」).
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::capture::{CaptureReceipt, Importance, Level, RecordMetadata};

    const P: usize = 2;

    thread_local! {
        /// Runs in `observe` right after the entry became visible.
        #[allow(clippy::type_complexity)]
        pub(super) static AFTER_PUSH: std::cell::RefCell<Option<Box<dyn FnMut()>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// REV-121 RV-510: a record the reader can take is counted as copied, so
    /// a fresh reading of L1 after L2 always covers L2.
    #[test]
    fn a_record_is_counted_before_the_reader_can_take_it() {
        struct Clear;
        impl Drop for Clear {
            fn drop(&mut self) {
                AFTER_PUSH.with(|hook| *hook.borrow_mut() = None);
            }
        }
        let (mut o, mut r) = ring();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0_u64));
        let _clear = Clear;
        let seen = std::rc::Rc::clone(&calls);
        AFTER_PUSH.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(move || {
                seen.set(seen.get() + 1);
                assert_eq!(next(&mut r), Some(Ok(seen.get())));
                assert_eq!(r.counts().copied.records, seen.get());
            }));
        });
        for seq in 1..=20 {
            copy_len(&mut o, seq, 4);
        }
        assert_eq!(calls.get(), 20);
        assert_eq!(o.counts().ring_full.records, 0);
    }

    fn ring() -> (Observer, ObserverReader) {
        ring_of(8)
    }
    fn ring_of(ring_records: usize) -> (Observer, ObserverReader) {
        let budget = crate::query::QueryBudget::with_limit(1 << 20);
        let config = ObserverConfig {
            id: 1,
            ring_records,
            ring_bytes: 256,
            copy_bytes_per_turn: 256,
            enabled: true,
            budget: budget.clone(),
        };
        let reservation = budget
            .reserve(reservation_bytes(&config, P).unwrap())
            .unwrap();
        Observer::new(&config, P, reservation)
    }
    fn record(seq: u64, len: usize) -> CapturedRecord {
        CapturedRecord {
            receipt: CaptureReceipt {
                session_id: 1,
                producer_id: 0,
                accepted_seq: seq,
            },
            metadata: RecordMetadata {
                channel_id: 7,
                schema_id: 1,
                schema_version: 1,
                mono_ns: seq,
                real_ns: 0,
                source_time: None,
                level: Level::Info,
                importance: Some(Importance::Normal),
            },
            revision: 1,
            payload_len: len,
        }
    }
    fn copy(o: &mut Observer, seq: u64) {
        copy_len(o, seq, 4);
    }
    fn copy_len(o: &mut Observer, seq: u64, len: usize) {
        let mut turn = 0;
        o.observe(&record(seq, len), &vec![seq as u8; len], false, &mut turn);
    }
    /// A marker's `(epoch, enabled, at_ns, boundary)`.
    type Seen = (u64, bool, u64, [u64; P]);
    /// The next item: `Ok(seq)` for a record, `Err(marker)` for a marker.
    fn next(r: &mut ObserverReader) -> Option<Result<u64, Seen>> {
        let mut buf = [0u8; 64];
        Some(match r.try_next(&mut buf).unwrap()? {
            ObservedItem::Record(rec) => Ok(rec.record.receipt.accepted_seq),
            ObservedItem::Marker(m) => {
                assert_eq!(m.producers, P);
                let b = |i: usize| u64::from_le_bytes(buf[8 * i..8 * i + 8].try_into().unwrap());
                Err((m.epoch, m.enabled, m.at_ns, [b(0), b(1)]))
            }
        })
    }

    /// The control area is exactly K = 4 slots (2026-12-11 Human: the fifth,
    /// once kept for a shutdown marker, went with TASK-052 S5 — the stop flag
    /// replaced it). The ring has `ring_records` + K entries, and the
    /// reservation counts K slots: one producer more adds K boundary cells.
    #[test]
    fn the_control_area_is_k_slots_and_reserved_as_such() {
        let (o, r) = ring_of(8);
        assert_eq!(MARKER_SLOTS, 4);
        assert_eq!(r.shared.control.len(), MARKER_SLOTS);
        assert_eq!(o.entries.buffer().capacity(), 8 + MARKER_SLOTS);
        let config = ObserverConfig {
            id: 1,
            ring_records: 8,
            ring_bytes: 256,
            copy_bytes_per_turn: 256,
            enabled: true,
            budget: crate::query::QueryBudget::with_limit(1 << 20),
        };
        let one = reservation_bytes(&config, 1).unwrap();
        let two = reservation_bytes(&config, 2).unwrap();
        assert_eq!(two - one, MARKER_SLOTS * size_of::<AtomicU64>());
        let more = ObserverConfig {
            ring_records: 9,
            ..config
        };
        assert_eq!(
            reservation_bytes(&more, 1).unwrap() - one,
            size_of::<Entry>()
        );
    }

    /// Feature `profiling`: each record copied into the ring runs the
    /// `ObserveCopy` section once (process-wide counter, so a lower bound).
    #[cfg(feature = "profiling")]
    #[test]
    fn a_copied_record_runs_the_copy_section() {
        use crate::profiling::{Section, timing};
        let (mut o, _r) = ring();
        let before = timing(Section::ObserveCopy).count;
        copy(&mut o, 1);
        copy(&mut o, 2);
        assert!(timing(Section::ObserveCopy).count >= before + 2);
    }

    /// An OFF marker follows the records copied before it and an ON marker
    /// precedes the ones copied after it: one ring order.
    #[test]
    fn markers_and_records_keep_one_order() {
        let (mut o, mut r) = ring();
        copy(&mut o, 1);
        assert!(o.push_marker(1, false, 100, &[2, 9]));
        o.set_enabled(false);
        copy(&mut o, 2); // switched off: not copied
        o.set_enabled(true);
        assert!(o.push_marker(2, true, 200, &[3, 9]));
        copy(&mut o, 3);
        assert_eq!(next(&mut r), Some(Ok(1)));
        assert_eq!(next(&mut r), Some(Err((1, false, 100, [2, 9]))));
        assert_eq!(next(&mut r), Some(Err((2, true, 200, [3, 9]))));
        assert_eq!(next(&mut r), Some(Ok(3)));
        assert_eq!(next(&mut r), None);
    }

    /// At most K = 4 markers wait in the ring; one more needs one taken
    /// (MS-013 §5.6 ③). Records never use the control entries, so a full
    /// record ring still takes a marker.
    #[test]
    fn the_control_area_holds_four_markers() {
        let (mut o, mut r) = ring();
        for seq in 1..=8 {
            copy(&mut o, seq);
        }
        copy(&mut o, 9);
        assert_eq!(o.counts().ring_full.records, 1, "the record area is full");
        for epoch in 1..=4 {
            assert!(o.marker_room());
            assert!(o.push_marker(epoch, epoch % 2 == 0, epoch, &[epoch, 0]));
        }
        assert!(!o.marker_room());
        assert!(!o.push_marker(5, true, 5, &[5, 0]), "no fifth marker");
        for seq in 1..=8 {
            assert_eq!(next(&mut r), Some(Ok(seq)));
        }
        assert_eq!(next(&mut r).unwrap().unwrap_err().0, 1);
        assert!(o.marker_room(), "a taken marker frees its slot");
        assert!(o.push_marker(5, true, 5, &[5, 0]));
        for epoch in 2..=5 {
            assert_eq!(next(&mut r).unwrap().unwrap_err().0, epoch);
        }
        assert_eq!(next(&mut r), None);
    }

    /// RV-367: markers waiting in the control entries do not take the
    /// record entries. Two record entries and four markers: two records
    /// still go in, the third is `ring_full`, and the ring keeps its order.
    #[test]
    fn waiting_markers_leave_the_record_entries_free() {
        let (mut o, mut r) = ring_of(2);
        for epoch in 1..=4 {
            assert!(o.push_marker(epoch, epoch % 2 == 0, epoch, &[epoch, 0]));
        }
        copy_len(&mut o, 1, 1);
        copy_len(&mut o, 2, 1);
        copy_len(&mut o, 3, 1);
        let counts = o.counts();
        assert_eq!(
            counts.copied,
            Volume {
                records: 2,
                bytes: 2
            }
        );
        assert_eq!(
            counts.ring_full,
            Volume {
                records: 1,
                bytes: 1
            }
        );
        for epoch in 1..=4 {
            assert_eq!(next(&mut r).unwrap().unwrap_err().0, epoch);
        }
        assert_eq!(next(&mut r), Some(Ok(1)));
        assert_eq!(next(&mut r), Some(Ok(2)));
        assert_eq!(next(&mut r), None);
        // Taken records free their entries again.
        copy_len(&mut o, 4, 1);
        assert_eq!(next(&mut r), Some(Ok(4)));
    }

    /// RV-371: `backlog().records` counts records only. Markers alone are
    /// zero records; with zero-byte records mixed in, it is their count.
    #[test]
    fn the_backlog_counts_records_not_markers() {
        let (mut o, r) = ring();
        for epoch in 1..=4 {
            assert!(o.push_marker(epoch, true, epoch, &[1, 1]));
        }
        assert_eq!(
            r.backlog(),
            Volume {
                records: 0,
                bytes: 0
            }
        );
        let (mut o2, mut r2) = ring();
        copy_len(&mut o2, 1, 0);
        assert!(o2.push_marker(1, false, 1, &[2, 0]));
        copy_len(&mut o2, 2, 0);
        copy_len(&mut o2, 3, 4);
        assert_eq!(
            r2.backlog(),
            Volume {
                records: 3,
                bytes: 4
            }
        );
        assert_eq!(next(&mut r2), Some(Ok(1)));
        assert_eq!(
            r2.backlog(),
            Volume {
                records: 2,
                bytes: 4
            }
        );
        assert!(next(&mut r2).unwrap().is_err(), "the marker");
        assert_eq!(
            r2.backlog(),
            Volume {
                records: 2,
                bytes: 4
            }
        );
        let _ = (next(&mut r2), next(&mut r2));
        assert_eq!(
            r2.backlog(),
            Volume {
                records: 0,
                bytes: 0
            }
        );
    }

    /// A failed output has no reader: its markers are not kept and there is
    /// always room, so the switch goes on working (MS-013 §5.6).
    #[test]
    fn a_failed_output_keeps_no_markers_and_always_has_room() {
        let (mut o, mut r) = ring();
        // Four markers never read, then the output fails: the switch must
        // not stay `Busy` behind them.
        for epoch in 1..=4 {
            assert!(o.push_marker(epoch, true, epoch, &[1, 1]));
        }
        assert!(!o.marker_room());
        o.set_failed();
        for epoch in 5..=10 {
            assert!(o.marker_room());
            assert!(o.push_marker(epoch, true, epoch, &[1, 1]));
        }
        for epoch in 1..=4 {
            assert_eq!(next(&mut r).unwrap().unwrap_err().0, epoch);
        }
        assert_eq!(next(&mut r), None, "nothing kept after the failure");
    }

    /// A buffer too short for a marker's boundary leaves it in the ring;
    /// pushing and taking a marker allocate nothing.
    #[test]
    fn markers_need_a_boundary_buffer_and_allocate_nothing() {
        let (mut o, mut r) = ring();
        let (pushed, allocations) =
            crate::test_alloc::allocations(|| o.push_marker(1, true, 1, &[7, 8]));
        assert!(pushed);
        assert_eq!(allocations, 0);
        let mut short = [0u8; 15];
        assert_eq!(
            r.try_next(&mut short),
            Err(ObserverReadError::BufferTooSmall { needed: 16 })
        );
        let mut buf = [0u8; 16];
        let (item, allocations) = crate::test_alloc::allocations(|| r.try_next(&mut buf));
        assert!(matches!(item, Ok(Some(ObservedItem::Marker(_)))));
        assert_eq!(allocations, 0);
    }
}
