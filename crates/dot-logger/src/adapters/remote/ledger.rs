//! Network output accounting inside the hub lock (MS-013 §5.4, TASK-050 S2).
//!
//! Every L2/L3 transition happens while the hub's ledger mutex is held: the
//! network thread's item start, per-subscription offer and item end, the
//! remote thread's send and ACK, subscription end and the supervisor's seal.
//! The lock order is ledger → registry → subscription state. After each
//! transition the holder publishes the totals and the touched subscription
//! slots under one sequence lock, so a `Health` reader never takes the mutex.
//!
//! Units: L2 counts originals, L3 counts subscription copies; each is a
//! record count and payload bytes. Counters saturate and set `saturated`.

use super::types::SubscriptionFilter;
use crate::routing::Volume;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering, fence};
use std::sync::{Arc, Mutex};

#[cfg(test)]
thread_local! {
    /// Test-only: runs once on this thread inside the next consistent read,
    /// after the totals and before the stream groups (REV-093 RV-373).
    pub(crate) static BETWEEN_GROUPS: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Ended subscriptions kept with their own counts (MS-013 §5.4).
pub(crate) const RECENT: usize = 8;

/// L2: originals taken from the ring (`ring_pending` is derived from L1).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ring {
    pub dispatched: Volume,
    pub no_subscriber: Volume,
    pub abandoned: Volume,
}

/// L3, one subscription copy per unit. `offer_pending`, `in_queue` and
/// `ack_pending` are instantaneous; the rest accumulate.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Copies {
    pub targeted: Volume,
    pub filtered: Volume,
    pub offered: Volume,
    pub not_offered: Volume,
    pub offer_pending: Volume,
    pub gap: Volume,
    pub too_large: Volume,
    pub adapter_failed: Volume,
    pub enqueued: Volume,
    pub cut: Volume,
    pub sent: Volume,
    pub in_queue: Volume,
    pub acked: Volume,
    pub unacked: Volume,
    pub ack_pending: Volume,
}

const COPY_FIELDS: usize = 15;
const RING_FIELDS: usize = 3;

impl Copies {
    fn fields(&self) -> [Volume; COPY_FIELDS] {
        [
            self.targeted,
            self.filtered,
            self.offered,
            self.not_offered,
            self.offer_pending,
            self.gap,
            self.too_large,
            self.adapter_failed,
            self.enqueued,
            self.cut,
            self.sent,
            self.in_queue,
            self.acked,
            self.unacked,
            self.ack_pending,
        ]
    }
    fn from_fields(v: [Volume; COPY_FIELDS]) -> Self {
        Self {
            targeted: v[0],
            filtered: v[1],
            offered: v[2],
            not_offered: v[3],
            offer_pending: v[4],
            gap: v[5],
            too_large: v[6],
            adapter_failed: v[7],
            enqueued: v[8],
            cut: v[9],
            sent: v[10],
            in_queue: v[11],
            acked: v[12],
            unacked: v[13],
            ack_pending: v[14],
        }
    }
}

/// One counted transition of a subscription copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    /// Item start: the subscription was active.
    Targeted,
    /// Item start: its filter excludes the record.
    Filtered,
    /// The offer queued the copy.
    Enqueued,
    /// The offer met a full window (either overflow policy).
    Gap,
    /// The copy can never fit this subscription or the hub's record limit.
    TooLarge,
    /// The adapter failed to take the copy (exhausted transfer numbers).
    AdapterFailed,
    /// The item ended or was sealed before this copy was offered.
    NotOffered,
    /// The last chunk of a queued copy was handed to the stream.
    Sent,
    /// The receiver acknowledged a sent copy.
    Acked,
    /// The subscription ended with the copy still queued or partly sent.
    Cut,
    /// The subscription ended with the sent copy unacknowledged.
    Unacked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SlotState {
    Empty,
    Active,
    Ended,
}

struct Slot {
    id: u64,
    state: SlotState,
    /// Order of ending, to retire the oldest ended slot first.
    ended_at: u64,
    filter: Option<SubscriptionFilter>,
    counts: Copies,
}

/// The current ring item: which active subscriptions still owe an offer.
pub(crate) struct Progress {
    bytes: usize,
    /// (subscription id, slot, settled); capacity fixed at `subscriptions`.
    entries: Vec<(u64, usize, bool)>,
}

/// Counter slots of [`TapTally`]: records and bytes of offered, acked, gap,
/// cut and unacked.
const TAP_VALUES: usize = 10;
const OFFERED: usize = 0;
const ACKED: usize = 2;
const GAP: usize = 4;
const CUT: usize = 6;
const UNACKED: usize = 8;
/// Reader tries before a snapshot gives up (the writer's odd window is a few
/// stores; only a descheduled writer makes a reader fail).
const TAP_READ_TRIES: usize = 64;

/// What a legacy (`remote()` tap) hub did with the copies offered to its
/// subscriptions. A legacy hub keeps no per-subscription slots; this is the
/// one total over all of them, readable without the ledger lock.
///
/// A sequence lock like [`Published`]: the one writer (whoever holds the
/// ledger mutex) makes `seq` odd, changes the counters, makes it even; a
/// reader keeps a read only if `seq` was even and unchanged around it. So
/// every snapshot is one state: its records and bytes agree, and
/// `offered >= acked + gap + cut + unacked` (a copy's `offered` and its
/// outcome change in the same write).
#[derive(Default)]
pub(crate) struct TapTally {
    seq: AtomicU64,
    values: [AtomicU64; TAP_VALUES],
    /// Every stream was ended by a hub close. Copies offered after it (and
    /// refused) still count as cut, so the counts are fixed only once the
    /// offering threads have stopped (the facade requires every IO thread
    /// published before it calls its report final).
    ended: AtomicBool,
}

/// A read of [`TapTally`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TapCounts {
    /// Copies offered to a subscription.
    pub offered: Volume,
    /// Acknowledged by the receiver.
    pub acked: Volume,
    /// Dropped: the subscription window was full.
    pub gap: Volume,
    /// Never sent: queued or partly sent when the stream ended, or refused
    /// because the hub had closed.
    pub cut: Volume,
    /// Sent, but the stream ended before the acknowledgement.
    pub unacked: Volume,
    /// Every stream ended.
    pub ended: bool,
}

impl TapTally {
    /// Apply one change as a single write. Only the ledger holder calls it,
    /// so there is one writer and plain loads and stores suffice.
    fn write(&self, change: impl FnOnce(&mut [u64; TAP_VALUES])) {
        let mut v = [0u64; TAP_VALUES];
        for (o, a) in v.iter_mut().zip(&self.values) {
            *o = a.load(Ordering::Relaxed);
        }
        change(&mut v);
        let seq = self.seq.load(Ordering::Relaxed);
        self.seq.store(seq.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        for (a, n) in self.values.iter().zip(v) {
            a.store(n, Ordering::Relaxed);
        }
        self.seq.store(seq.wrapping_add(2), Ordering::Release);
    }
    pub(crate) fn count(&self, step: Step, bytes: usize) {
        let add = |v: &mut [u64; TAP_VALUES], at: usize| {
            v[at] = v[at].saturating_add(1);
            v[at + 1] = v[at + 1].saturating_add(bytes as u64);
        };
        match step {
            Step::Enqueued => self.write(|v| add(v, OFFERED)),
            Step::Gap => self.write(|v| {
                add(v, OFFERED);
                add(v, GAP);
            }),
            Step::Acked => self.write(|v| add(v, ACKED)),
            Step::Cut => self.write(|v| add(v, CUT)),
            Step::Unacked => self.write(|v| add(v, UNACKED)),
            _ => {}
        }
    }
    /// A copy offered after the hub closed: counted as offered and cut.
    pub(crate) fn refused(&self, bytes: usize) {
        self.write(|v| {
            for at in [OFFERED, CUT] {
                v[at] = v[at].saturating_add(1);
                v[at + 1] = v[at + 1].saturating_add(bytes as u64);
            }
        });
    }
    /// One consistent state, or `None` when the writer kept overlapping
    /// (the caller keeps its last one). Never waits for the writer.
    pub(crate) fn snapshot(&self) -> Option<TapCounts> {
        let ended = self.ended.load(Ordering::Acquire);
        let mut v = [0u64; TAP_VALUES];
        for _ in 0..TAP_READ_TRIES {
            let before = self.seq.load(Ordering::Acquire);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            for (o, a) in v.iter_mut().zip(&self.values) {
                *o = a.load(Ordering::Relaxed);
            }
            fence(Ordering::Acquire);
            if self.seq.load(Ordering::Relaxed) == before {
                let pair = |at: usize| Volume {
                    records: v[at],
                    bytes: v[at + 1],
                };
                return Some(TapCounts {
                    offered: pair(OFFERED),
                    acked: pair(ACKED),
                    gap: pair(GAP),
                    cut: pair(CUT),
                    unacked: pair(UNACKED),
                    ended,
                });
            }
        }
        None
    }
}

/// Mutable accounting state, only behind the hub's ledger mutex.
pub(crate) struct Ledger {
    /// Counting enabled (network output hubs). Legacy hubs keep the lock
    /// order and allocate no slots; they keep only the tap's totals in
    /// `tally`.
    accounting: bool,
    /// The legacy hub's copy totals; unused (all zero) with `accounting`.
    pub(crate) tally: Arc<TapTally>,
    pub sealed: bool,
    saturated: bool,
    ring: Ring,
    totals: Copies,
    slots: Vec<Slot>,
    ended: u64,
    retired: u64,
    progress: Option<Progress>,
    /// Reused entry storage between items.
    spare: Vec<(u64, usize, bool)>,
    /// Slots changed since the last publication; only those are rewritten,
    /// which keeps the publication's odd window short.
    dirty: Vec<bool>,
}

/// One group of counters under its own sequence lock (MS-013 §5.4: each
/// counter group is published separately). A reader copies a short group,
/// so a busy writer rarely overlaps it.
struct Group {
    seq: AtomicU64,
    values: Box<[AtomicU64]>,
}

/// Published counters: the totals group (header, L2, L3 totals) and one
/// group per subscription slot. Each holds its own identities.
pub(crate) struct Published {
    /// Odd while a publication writes any group: a reader that needs every
    /// group from one moment (the loss file, RV-296) checks it around its
    /// copy. `Health` readers use the per-group sequences only.
    epoch: AtomicU64,
    /// Active subscriptions as of the last publication, one value
    /// (`Logger::output_state`, REV-092 RV-345).
    active: AtomicU64,
    totals: Group,
    slots: Box<[Group]>,
    /// Last consistent values per group, for the stale fallback.
    last: Mutex<Last>,
}

#[derive(Default)]
struct Last {
    totals: Option<Box<[u64]>>,
    slots: Vec<Option<Box<[u64]>>>,
}

const HEADER: usize = 3; // saturated, retired, sealed
const RING_AT: usize = HEADER;
const TOTALS_AT: usize = RING_AT + 2 * RING_FIELDS;
const TOTALS_WIDTH: usize = TOTALS_AT + 2 * COPY_FIELDS;
const SLOT_WIDTH: usize = 2 + 2 * COPY_FIELDS; // id, state, counts
/// Spins one read attempt waits for an even sequence (a few microseconds).
const PUBLISH_WAIT_SPINS: u32 = 4096;

/// A consistent copy of each published group.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Snapshot {
    pub saturated: bool,
    pub sealed: bool,
    pub retired: u64,
    pub ring: Ring,
    pub totals: Copies,
    /// (id, ended, counts) of active and recently ended subscriptions.
    pub subscriptions: Vec<(u64, bool, Copies)>,
    /// Three attempts met a writer: this is the last consistent snapshot.
    pub stale: bool,
}

impl Snapshot {
    /// Empty, with room for every slot of a hub of `subscriptions`.
    pub(crate) fn with_capacity(subscriptions: usize) -> Self {
        Self {
            subscriptions: Vec::with_capacity(subscriptions.saturating_add(RECENT)),
            ..Self::default()
        }
    }
}

/// Bytes of a `Snapshot::with_capacity(subscriptions)`.
pub(crate) fn snapshot_bytes(subscriptions: usize) -> Option<usize> {
    subscriptions
        .checked_add(RECENT)?
        .checked_mul(size_of::<(u64, bool, Copies)>())?
        .checked_add(size_of::<Snapshot>())
}

fn add(v: &mut Volume, bytes: usize, saturated: &mut bool) {
    let (records, a) = v.records.overflowing_add(1);
    let (sum, b) = v.bytes.overflowing_add(bytes as u64);
    if a || b {
        *saturated = true;
        v.records = v.records.saturating_add(1);
        v.bytes = v.bytes.saturating_add(bytes as u64);
    } else {
        v.records = records;
        v.bytes = sum;
    }
}
fn take(v: &mut Volume, bytes: usize) {
    v.records = v.records.saturating_sub(1);
    v.bytes = v.bytes.saturating_sub(bytes as u64);
}

/// Bytes the ledger and its publication hold for `subscriptions`
/// (MS-013 §5.10 hub state, progress and subscription accounting rows).
pub(crate) fn ledger_bytes(subscriptions: usize) -> Option<usize> {
    let slots = subscriptions.checked_add(RECENT)?;
    // Each group: its values, sequence, and a last-value copy for readers.
    let group = |width: usize| -> Option<usize> {
        width
            .checked_mul(2 * size_of::<AtomicU64>())?
            .checked_add(size_of::<Group>() + size_of::<Option<Box<[u64]>>>())
    };
    slots
        .checked_mul(size_of::<Slot>() + size_of::<bool>())?
        .checked_add(subscriptions.checked_mul(2 * size_of::<(u64, usize, bool)>())?)?
        .checked_add(group(TOTALS_WIDTH)?)?
        .checked_add(slots.checked_mul(group(SLOT_WIDTH)?)?)?
        .checked_add(size_of::<Published>() + size_of::<Snapshot>())
}

impl Ledger {
    pub(crate) fn new(subscriptions: usize, accounting: bool) -> Self {
        let slots = if accounting {
            (0..subscriptions + RECENT)
                .map(|_| Slot {
                    id: 0,
                    state: SlotState::Empty,
                    ended_at: 0,
                    filter: None,
                    counts: Copies::default(),
                })
                .collect()
        } else {
            Vec::new()
        };
        let entries = if accounting { subscriptions } else { 0 };
        Self {
            accounting,
            tally: Arc::default(),
            sealed: false,
            saturated: false,
            ring: Ring::default(),
            totals: Copies::default(),
            slots,
            ended: 0,
            retired: 0,
            progress: None,
            spare: Vec::with_capacity(entries),
            dirty: vec![
                true;
                if accounting {
                    subscriptions + RECENT
                } else {
                    0
                }
            ],
        }
    }

    pub(crate) fn accounting(&self) -> bool {
        self.accounting
    }

    /// A legacy hub's copy offered after the hub closed (offered and cut).
    pub(crate) fn refused(&self, bytes: usize) {
        self.tally.refused(bytes);
    }

    /// Every stream of a legacy hub ended: its totals are final once the
    /// offering side has stopped.
    pub(crate) fn mark_ended(&self) {
        self.tally.ended.store(true, Ordering::Release);
    }

    pub(crate) fn active(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.state == SlotState::Active)
            .count()
    }

    /// Admit a subscription at the join fence; returns its slot. A legacy
    /// ledger returns `usize::MAX` (no slot).
    pub(crate) fn join(&mut self, id: u64, filter: SubscriptionFilter) -> Option<usize> {
        if !self.accounting {
            return Some(usize::MAX);
        }
        let index = match self.slots.iter().position(|s| s.state == SlotState::Empty) {
            Some(i) => i,
            None => {
                // Active ≤ subscriptions, so an ended slot exists.
                let (i, _) = self
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.state == SlotState::Ended)
                    .min_by_key(|(_, s)| s.ended_at)?;
                self.retired = self.retired.saturating_add(1);
                i
            }
        };
        self.slots[index] = Slot {
            id,
            state: SlotState::Active,
            ended_at: 0,
            filter: Some(filter),
            counts: Copies::default(),
        };
        self.dirty[index] = true;
        Some(index)
    }

    /// Count one transition of a copy of `bytes` for the subscription in
    /// `slot` and in the totals.
    pub(crate) fn step(&mut self, slot: usize, step: Step, bytes: usize) {
        if !self.accounting {
            // A legacy hub counts its tap copies, with no slots.
            self.tally.count(step, bytes);
            return;
        }
        // Sealed counts are final: a late transition changes nothing (RV-293).
        if self.sealed {
            return;
        }
        apply(&mut self.totals, step, bytes, &mut self.saturated);
        if let Some(s) = self.slots.get_mut(slot) {
            apply(&mut s.counts, step, bytes, &mut self.saturated);
            self.dirty[slot] = true;
        }
    }

    /// `(cut, unacked)` copies counted for the subscription in `slot` (the
    /// End frame's server-side numbers, MS-013 §5.6); zero without a slot.
    pub(crate) fn end_counts(&self, slot: usize) -> (u64, u64) {
        self.slots
            .get(slot)
            .map_or((0, 0), |s| (s.counts.cut.records, s.counts.unacked.records))
    }

    /// End a subscription's slot; the oldest ended beyond `RECENT` retires.
    pub(crate) fn end(&mut self, slot: usize) {
        if !self.accounting || self.sealed {
            return;
        }
        let Some(s) = self.slots.get_mut(slot) else {
            return;
        };
        if s.state != SlotState::Active {
            return;
        }
        self.ended += 1;
        s.state = SlotState::Ended;
        s.ended_at = self.ended;
        s.filter = None;
        self.dirty[slot] = true;
        let ended = self
            .slots
            .iter()
            .filter(|s| s.state == SlotState::Ended)
            .count();
        if ended > RECENT {
            if let Some((i, oldest)) = self
                .slots
                .iter_mut()
                .enumerate()
                .filter(|(_, s)| s.state == SlotState::Ended)
                .min_by_key(|(_, s)| s.ended_at)
            {
                oldest.state = SlotState::Empty;
                self.dirty[i] = true;
                self.retired = self.retired.saturating_add(1);
            }
        }
    }

    /// Item start: every active subscription becomes an entry; filtered ones
    /// settle at once, the rest are `offer_pending`. Writes the ids still
    /// owed an offer into `owed` and returns their count.
    pub(crate) fn begin(
        &mut self,
        record: &crate::capture::CapturedRecord,
        original: bool,
        bytes: usize,
        owed: &mut [u64],
    ) -> usize {
        // An item left open is closed first; its owed copies were never offered.
        self.finish();
        let mut entries = std::mem::take(&mut self.spare);
        entries.clear();
        let mut active = 0;
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.state != SlotState::Active {
                continue;
            }
            active += 1;
            let passes = slot.filter.is_some_and(|f| passes(&f, record, original));
            entries.push((slot.id, index, !passes));
        }
        let saturated = &mut self.saturated;
        if active == 0 {
            add(&mut self.ring.no_subscriber, bytes, saturated);
        } else {
            add(&mut self.ring.dispatched, bytes, saturated);
        }
        let mut count = 0;
        for &(id, slot, filtered) in &entries {
            self.step(slot, Step::Targeted, bytes);
            if filtered {
                self.step(slot, Step::Filtered, bytes);
            } else if let Some(out) = owed.get_mut(count) {
                *out = id;
                count += 1;
            }
        }
        self.progress = Some(Progress { bytes, entries });
        count
    }

    /// The current item's unsettled entry for `id`, if any.
    pub(crate) fn owed(&self, id: u64) -> Option<(usize, usize)> {
        let p = self.progress.as_ref()?;
        p.entries
            .iter()
            .find(|(i, _, settled)| *i == id && !settled)
            .map(|&(_, slot, _)| (self.slot_of(id, slot), p.bytes))
    }

    /// `slot` while it still holds subscription `id`; else no slot, so a
    /// transition counts in the totals only. A retired subscription's slot
    /// can be reused by a later one during an item (RV-295).
    fn slot_of(&self, id: u64, slot: usize) -> usize {
        match self.slots.get(slot) {
            Some(s) if s.id == id && s.state != SlotState::Empty => slot,
            _ => usize::MAX,
        }
    }

    /// Settle `id`'s entry with the offer outcome counted by the caller.
    pub(crate) fn settle(&mut self, id: u64) {
        if let Some(p) = self.progress.as_mut() {
            if let Some(e) = p.entries.iter_mut().find(|(i, _, _)| *i == id) {
                e.2 = true;
            }
        }
    }

    /// Item end (or seal): entries still owed become `not_offered`.
    pub(crate) fn finish(&mut self) {
        let Some(p) = self.progress.take() else {
            return;
        };
        for &(id, slot, settled) in &p.entries {
            if !settled {
                let slot = self.slot_of(id, slot);
                self.step(slot, Step::NotOffered, p.bytes);
            }
        }
        self.spare = p.entries;
    }

    /// Seal (MS-013 §5.4 감독 정산): close the open item, then end every
    /// subscription still active from the ledger's own counts — queued and
    /// partly sent copies become `cut`, sent ones `unacked` — whether or not
    /// its handle is still reachable (a handle being dropped, a poisoned
    /// stream: RV-293). After this no transition counts. Idempotent.
    pub(crate) fn seal(&mut self) {
        if self.sealed {
            return;
        }
        self.finish();
        for slot in 0..self.slots.len() {
            if self.slots[slot].state != SlotState::Active {
                continue;
            }
            let counts = self.slots[slot].counts;
            for (step, owed) in [
                (Step::Cut, counts.in_queue),
                (Step::Unacked, counts.ack_pending),
            ] {
                self.step_volume(slot, step, owed);
            }
            self.end(slot);
        }
        self.sealed = true;
    }

    /// `step` for a whole volume at once (the seal's settlement).
    fn step_volume(&mut self, slot: usize, step: Step, v: Volume) {
        if v.records == 0 && v.bytes == 0 {
            return;
        }
        let (from_slot, to_slot, from_total, to_total) = {
            let s = &mut self.slots[slot].counts;
            let t = &mut self.totals;
            match step {
                Step::Cut => (&mut s.in_queue, &mut s.cut, &mut t.in_queue, &mut t.cut),
                _ => (
                    &mut s.ack_pending,
                    &mut s.unacked,
                    &mut t.ack_pending,
                    &mut t.unacked,
                ),
            }
        };
        for (from, to) in [(from_slot, to_slot), (from_total, to_total)] {
            *from = Volume {
                records: from.records.saturating_sub(v.records),
                bytes: from.bytes.saturating_sub(v.bytes),
            };
            let records = to.records.checked_add(v.records);
            let bytes = to.bytes.checked_add(v.bytes);
            self.saturated |= records.is_none() || bytes.is_none();
            *to = Volume {
                records: records.unwrap_or(u64::MAX),
                bytes: bytes.unwrap_or(u64::MAX),
            };
        }
        self.dirty[slot] = true;
    }

    /// Supervisor's position settlement: originals copied into the ring that
    /// no item start counted become `abandoned` (idempotent).
    pub(crate) fn abandon(&mut self, copied: Volume) {
        let r = &mut self.ring;
        let counted = |f: fn(&Volume) -> u64| {
            f(&r.dispatched)
                .saturating_add(f(&r.no_subscriber))
                .saturating_add(f(&r.abandoned))
        };
        let records = copied.records.saturating_sub(counted(|v| v.records));
        let bytes = copied.bytes.saturating_sub(counted(|v| v.bytes));
        r.abandoned.records = r.abandoned.records.saturating_add(records);
        r.abandoned.bytes = r.abandoned.bytes.saturating_add(bytes);
    }

    /// Publish the totals group and the slot groups changed since the last
    /// publication, each under its own sequence.
    pub(crate) fn publish(&mut self, out: &Published) {
        if !self.accounting {
            return;
        }
        out.epoch.fetch_add(1, Ordering::Relaxed);
        fence(Ordering::Release);
        out.active.store(self.active() as u64, Ordering::Relaxed);
        out.totals.write(|v| {
            v[0].store(self.saturated as u64, Ordering::Relaxed);
            v[1].store(self.retired, Ordering::Relaxed);
            v[2].store(self.sealed as u64, Ordering::Relaxed);
            let ring = [
                self.ring.dispatched,
                self.ring.no_subscriber,
                self.ring.abandoned,
            ];
            store(&v[RING_AT..TOTALS_AT], &ring);
            store(&v[TOTALS_AT..TOTALS_WIDTH], &self.totals.fields());
        });
        for (i, s) in self.slots.iter().enumerate() {
            if !std::mem::take(&mut self.dirty[i]) {
                continue;
            }
            out.slots[i].write(|v| {
                v[0].store(s.id, Ordering::Relaxed);
                v[1].store(s.state as u64, Ordering::Relaxed);
                store(&v[2..SLOT_WIDTH], &s.counts.fields());
            });
        }
        out.epoch.fetch_add(1, Ordering::Release);
    }
}

fn store(out: &[AtomicU64], values: &[Volume]) {
    for (pair, v) in out.chunks_exact(2).zip(values) {
        pair[0].store(v.records, Ordering::Relaxed);
        pair[1].store(v.bytes, Ordering::Relaxed);
    }
}

/// Whether a subscription filter admits the record (as `RemoteHub::offer`).
pub(crate) fn passes(
    f: &SubscriptionFilter,
    record: &crate::capture::CapturedRecord,
    original: bool,
) -> bool {
    (f.originals || !original)
        && f.channel.is_none_or(|c| c == record.metadata.channel_id)
        && record.metadata.level >= f.minimum_level
}

fn apply(c: &mut Copies, step: Step, bytes: usize, saturated: &mut bool) {
    match step {
        // A targeted copy is owed an offer until a later step settles it.
        Step::Targeted => {
            add(&mut c.targeted, bytes, saturated);
            add(&mut c.offer_pending, bytes, saturated);
        }
        Step::Filtered => {
            take(&mut c.offer_pending, bytes);
            add(&mut c.filtered, bytes, saturated);
        }
        Step::Enqueued | Step::Gap | Step::TooLarge | Step::AdapterFailed => {
            take(&mut c.offer_pending, bytes);
            add(&mut c.offered, bytes, saturated);
            match step {
                Step::Enqueued => {
                    add(&mut c.enqueued, bytes, saturated);
                    add(&mut c.in_queue, bytes, saturated);
                }
                Step::Gap => add(&mut c.gap, bytes, saturated),
                Step::TooLarge => add(&mut c.too_large, bytes, saturated),
                _ => add(&mut c.adapter_failed, bytes, saturated),
            }
        }
        Step::NotOffered => {
            take(&mut c.offer_pending, bytes);
            add(&mut c.not_offered, bytes, saturated);
        }
        Step::Sent => {
            take(&mut c.in_queue, bytes);
            add(&mut c.sent, bytes, saturated);
            add(&mut c.ack_pending, bytes, saturated);
        }
        Step::Acked => {
            take(&mut c.ack_pending, bytes);
            add(&mut c.acked, bytes, saturated);
        }
        Step::Cut => {
            take(&mut c.in_queue, bytes);
            add(&mut c.cut, bytes, saturated);
        }
        Step::Unacked => {
            take(&mut c.ack_pending, bytes);
            add(&mut c.unacked, bytes, saturated);
        }
    }
}

impl Group {
    fn new(width: usize) -> Self {
        Self {
            seq: AtomicU64::new(0),
            values: (0..width).map(|_| AtomicU64::new(0)).collect(),
        }
    }
    /// The single writer (the ledger holder) updates the group.
    fn write(&self, update: impl FnOnce(&[AtomicU64])) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        fence(Ordering::Release);
        update(&self.values);
        self.seq.fetch_add(1, Ordering::Release);
    }
    /// A consistent copy in at most three attempts. Each attempt waits a
    /// bounded moment for the writer to leave its section.
    fn read(&self) -> Option<Box<[u64]>> {
        let mut copy: Box<[u64]> = vec![0; self.values.len()].into();
        self.read_into(&mut copy).then_some(copy)
    }
    /// `read` into `out` (as long as the group), without allocating.
    fn read_into(&self, out: &mut [u64]) -> bool {
        for _ in 0..3 {
            let mut before = self.seq.load(Ordering::Acquire);
            for _ in 0..PUBLISH_WAIT_SPINS {
                if before % 2 == 0 {
                    break;
                }
                std::hint::spin_loop();
                before = self.seq.load(Ordering::Acquire);
            }
            if before % 2 == 1 {
                continue;
            }
            for (o, v) in out.iter_mut().zip(self.values.iter()) {
                *o = v.load(Ordering::Relaxed);
            }
            fence(Ordering::Acquire);
            if self.seq.load(Ordering::Relaxed) == before {
                return true;
            }
        }
        false
    }
}

impl Published {
    pub(crate) fn new(subscriptions: usize, accounting: bool) -> Self {
        let slots = if accounting {
            subscriptions + RECENT
        } else {
            0
        };
        Self {
            epoch: AtomicU64::new(0),
            active: AtomicU64::new(0),
            totals: Group::new(if accounting { TOTALS_WIDTH } else { 0 }),
            slots: (0..slots).map(|_| Group::new(SLOT_WIDTH)).collect(),
            last: crate::sync::warm_mutex(Last {
                totals: None,
                slots: vec![None; slots],
            }),
        }
    }

    /// Each group is read in at most three attempts; a group that met its
    /// writer every time contributes its last consistent values and the
    /// snapshot is `stale`. Never takes the ledger mutex.
    pub(crate) fn snapshot(&self) -> Snapshot {
        if self.totals.values.is_empty() {
            return Snapshot::default();
        }
        let mut stale = false;
        let Ok(mut last) = self.last.lock() else {
            return Snapshot {
                stale: true,
                ..Snapshot::default()
            };
        };
        let mut pick = |fresh: Option<Box<[u64]>>, kept: &mut Option<Box<[u64]>>, width| match fresh
        {
            Some(values) => {
                *kept = Some(values.clone());
                values
            }
            None => {
                stale = true;
                kept.clone().unwrap_or_else(|| vec![0; width].into())
            }
        };
        let t = pick(self.totals.read(), &mut last.totals, TOTALS_WIDTH);
        let mut subscriptions = Vec::new();
        for (group, kept) in self.slots.iter().zip(last.slots.iter_mut()) {
            let v = pick(group.read(), kept, SLOT_WIDTH);
            if v[1] == SlotState::Empty as u64 {
                continue;
            }
            subscriptions.push((
                v[0],
                v[1] == SlotState::Ended as u64,
                fields(pairs(&v[2..])),
            ));
        }
        subscriptions.sort_unstable_by_key(|s| s.0);
        let ring: Vec<Volume> = pairs(&t[RING_AT..TOTALS_AT]).collect();
        Snapshot {
            saturated: t[0] != 0,
            retired: t[1],
            sealed: t[2] != 0,
            ring: Ring {
                dispatched: ring[0],
                no_subscriber: ring[1],
                abandoned: ring[2],
            },
            totals: fields(pairs(&t[TOTALS_AT..TOTALS_WIDTH])),
            subscriptions,
            stale,
        }
    }

    /// Every group as of one publication, into `out` without allocating
    /// (its `subscriptions` must hold `subscriptions + RECENT` entries). At
    /// most three attempts, each waiting a bounded moment for a writer;
    /// `false` when every attempt met one (`out` is then unspecified).
    /// The loss file needs this: totals and subscription groups read at
    /// different moments would attribute one loss twice (RV-296).
    pub(crate) fn consistent_into(&self, out: &mut Snapshot) -> bool {
        if self.totals.values.is_empty() {
            *out = Snapshot {
                subscriptions: std::mem::take(&mut out.subscriptions),
                ..Snapshot::default()
            };
            out.subscriptions.clear();
            return true;
        }
        let mut t = [0u64; TOTALS_WIDTH];
        let mut v = [0u64; SLOT_WIDTH];
        for _ in 0..3 {
            let mut before = self.epoch.load(Ordering::Acquire);
            for _ in 0..PUBLISH_WAIT_SPINS {
                if before % 2 == 0 {
                    break;
                }
                std::hint::spin_loop();
                before = self.epoch.load(Ordering::Acquire);
            }
            if before % 2 == 1 {
                continue;
            }
            for (o, a) in t.iter_mut().zip(self.totals.values.iter()) {
                *o = a.load(Ordering::Relaxed);
            }
            #[cfg(test)]
            if let Some(between) = BETWEEN_GROUPS.with(|h| h.borrow_mut().take()) {
                between();
            }
            out.subscriptions.clear();
            for group in self.slots.iter() {
                for (o, a) in v.iter_mut().zip(group.values.iter()) {
                    *o = a.load(Ordering::Relaxed);
                }
                if v[1] != SlotState::Empty as u64 {
                    out.subscriptions.push((
                        v[0],
                        v[1] == SlotState::Ended as u64,
                        fields(pairs(&v[2..])),
                    ));
                }
            }
            fence(Ordering::Acquire);
            if self.epoch.load(Ordering::Relaxed) != before {
                continue;
            }
            out.subscriptions.sort_unstable_by_key(|s| s.0);
            let mut ring = pairs(&t[RING_AT..TOTALS_AT]);
            out.saturated = t[0] != 0;
            out.retired = t[1];
            out.sealed = t[2] != 0;
            out.ring = Ring {
                dispatched: ring.next().unwrap_or_default(),
                no_subscriber: ring.next().unwrap_or_default(),
                abandoned: ring.next().unwrap_or_default(),
            };
            out.totals = fields(pairs(&t[TOTALS_AT..TOTALS_WIDTH]));
            out.stale = false;
            return true;
        }
        false
    }

    /// Sealed, and the copies still queued and awaiting ACK (records),
    /// from the totals group without allocating. `None` when every attempt
    /// met the writer.
    /// Active subscriptions at the last publication.
    pub(crate) fn active(&self) -> u64 {
        self.active.load(Ordering::Relaxed)
    }
    pub(crate) fn pending(&self) -> Option<(bool, u64, u64)> {
        if self.totals.values.is_empty() {
            return Some((false, 0, 0));
        }
        let mut t = [0u64; TOTALS_WIDTH];
        if !self.totals.read_into(&mut t) {
            return None;
        }
        let at = |field: usize| t[TOTALS_AT + 2 * field];
        Some((t[2] != 0, at(11), at(14)))
    }

    /// Publications so far: one per ledger section that changed something.
    #[cfg(test)]
    pub(crate) fn publications(&self) -> u64 {
        self.epoch.load(Ordering::Acquire) / 2
    }

    /// Simulate a writer stuck mid-publication of the totals (stale path).
    #[cfg(test)]
    pub(crate) fn hold_odd(&self) {
        self.totals.seq.fetch_add(1, Ordering::AcqRel);
    }
    #[cfg(test)]
    pub(crate) fn release_odd(&self) {
        self.totals.seq.fetch_add(1, Ordering::AcqRel);
    }
}

fn pairs(values: &[u64]) -> impl Iterator<Item = Volume> + '_ {
    values.chunks_exact(2).map(|p| Volume {
        records: p[0],
        bytes: p[1],
    })
}

fn fields(values: impl Iterator<Item = Volume>) -> Copies {
    let mut out = [Volume::default(); COPY_FIELDS];
    for (o, v) in out.iter_mut().zip(values) {
        *o = v;
    }
    Copies::from_fields(out)
}

impl Copies {
    /// The L3 identities (MS-013 §5.4), in records and bytes.
    #[cfg(test)]
    pub(crate) fn is_conserved(&self) -> bool {
        let f = |pick: fn(&Volume) -> u64| {
            let s = |vs: &[Volume]| vs.iter().map(pick).fold(0u64, u64::saturating_add);
            pick(&self.targeted)
                == s(&[
                    self.filtered,
                    self.offered,
                    self.not_offered,
                    self.offer_pending,
                ])
                && pick(&self.offered)
                    == s(&[self.gap, self.too_large, self.adapter_failed, self.enqueued])
                && pick(&self.enqueued) == s(&[self.cut, self.sent, self.in_queue])
                && pick(&self.sent) == s(&[self.acked, self.unacked, self.ack_pending])
        };
        f(|v| v.records) && f(|v| v.bytes)
    }
}
