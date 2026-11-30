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
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering, fence};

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

/// Mutable accounting state, only behind the hub's ledger mutex.
pub(crate) struct Ledger {
    /// Counting enabled (network output hubs). Legacy hubs keep the lock
    /// order but count nothing and allocate no slots.
    accounting: bool,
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
}

/// Published values under one sequence lock: header, ring, totals, slots.
pub(crate) struct Published {
    seq: AtomicU64,
    values: Box<[AtomicU64]>,
    last: Mutex<Option<Snapshot>>,
}

const HEADER: usize = 3; // saturated, retired, sealed
const RING_AT: usize = HEADER;
const TOTALS_AT: usize = RING_AT + 2 * RING_FIELDS;
const SLOTS_AT: usize = TOTALS_AT + 2 * COPY_FIELDS;
const SLOT_WIDTH: usize = 2 + 2 * COPY_FIELDS; // id, state, counts

/// A consistent copy of the published counters.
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
    let values = slots.checked_mul(SLOT_WIDTH)?.checked_add(SLOTS_AT)?;
    slots
        .checked_mul(size_of::<Slot>())?
        .checked_add(subscriptions.checked_mul(2 * size_of::<(u64, usize, bool)>())?)?
        .checked_add(values.checked_mul(size_of::<AtomicU64>())?)?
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
            sealed: false,
            saturated: false,
            ring: Ring::default(),
            totals: Copies::default(),
            slots,
            ended: 0,
            retired: 0,
            progress: None,
            spare: Vec::with_capacity(entries),
        }
    }

    pub(crate) fn accounting(&self) -> bool {
        self.accounting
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
        Some(index)
    }

    /// Count one transition of a copy of `bytes` for the subscription in
    /// `slot` and in the totals.
    pub(crate) fn step(&mut self, slot: usize, step: Step, bytes: usize) {
        if !self.accounting {
            return;
        }
        apply(&mut self.totals, step, bytes, &mut self.saturated);
        if let Some(s) = self.slots.get_mut(slot) {
            apply(&mut s.counts, step, bytes, &mut self.saturated);
        }
    }

    /// End a subscription's slot; the oldest ended beyond `RECENT` retires.
    pub(crate) fn end(&mut self, slot: usize) {
        if !self.accounting {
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
        let ended = self
            .slots
            .iter()
            .filter(|s| s.state == SlotState::Ended)
            .count();
        if ended > RECENT {
            if let Some(oldest) = self
                .slots
                .iter_mut()
                .filter(|s| s.state == SlotState::Ended)
                .min_by_key(|s| s.ended_at)
            {
                oldest.state = SlotState::Empty;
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
            .map(|&(_, slot, _)| (slot, p.bytes))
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
        for &(_, slot, settled) in &p.entries {
            if !settled {
                self.step(slot, Step::NotOffered, p.bytes);
            }
        }
        self.spare = p.entries;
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

    /// Publish the header, ring, totals and every slot.
    pub(crate) fn publish(&self, out: &Published) {
        if !self.accounting {
            return;
        }
        out.seq.fetch_add(1, Ordering::Relaxed);
        fence(Ordering::Release);
        let v = &out.values;
        v[0].store(self.saturated as u64, Ordering::Relaxed);
        v[1].store(self.retired, Ordering::Relaxed);
        v[2].store(self.sealed as u64, Ordering::Relaxed);
        let ring = [
            self.ring.dispatched,
            self.ring.no_subscriber,
            self.ring.abandoned,
        ];
        store(&v[RING_AT..TOTALS_AT], &ring);
        store(&v[TOTALS_AT..SLOTS_AT], &self.totals.fields());
        for (i, s) in self.slots.iter().enumerate() {
            let at = SLOTS_AT + i * SLOT_WIDTH;
            v[at].store(s.id, Ordering::Relaxed);
            v[at + 1].store(s.state as u64, Ordering::Relaxed);
            store(&v[at + 2..at + SLOT_WIDTH], &s.counts.fields());
        }
        out.seq.fetch_add(1, Ordering::Release);
    }
}

fn store(out: &[AtomicU64], values: &[Volume]) {
    for (pair, v) in out.chunks_exact(2).zip(values) {
        pair[0].store(v.records, Ordering::Relaxed);
        pair[1].store(v.bytes, Ordering::Relaxed);
    }
}
fn load(values: &[AtomicU64]) -> impl Iterator<Item = Volume> + '_ {
    values.chunks_exact(2).map(|p| Volume {
        records: p[0].load(Ordering::Relaxed),
        bytes: p[1].load(Ordering::Relaxed),
    })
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

impl Published {
    pub(crate) fn new(subscriptions: usize, accounting: bool) -> Self {
        let len = if accounting {
            SLOTS_AT + (subscriptions + RECENT) * SLOT_WIDTH
        } else {
            0
        };
        Self {
            seq: AtomicU64::new(0),
            values: (0..len).map(|_| AtomicU64::new(0)).collect(),
            last: crate::sync::warm_mutex(None),
        }
    }

    /// A consistent snapshot in at most three attempts; otherwise the last
    /// consistent one with `stale` set. Never takes the ledger mutex.
    pub(crate) fn snapshot(&self) -> Snapshot {
        for _ in 0..3 {
            let before = self.seq.load(Ordering::Acquire);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = self.read();
            fence(Ordering::Acquire);
            if self.seq.load(Ordering::Relaxed) == before {
                if let Ok(mut last) = self.last.lock() {
                    *last = Some(snapshot.clone());
                }
                return snapshot;
            }
        }
        let mut last = self
            .last
            .lock()
            .ok()
            .and_then(|l| l.clone())
            .unwrap_or_default();
        last.stale = true;
        last
    }

    fn read(&self) -> Snapshot {
        let v = &self.values;
        if v.is_empty() {
            return Snapshot::default();
        }
        let ring: Vec<Volume> = load(&v[RING_AT..TOTALS_AT]).collect();
        let totals = fields(load(&v[TOTALS_AT..SLOTS_AT]));
        let mut subscriptions = Vec::new();
        for slot in v[SLOTS_AT..].chunks_exact(SLOT_WIDTH) {
            let state = slot[1].load(Ordering::Relaxed);
            if state == SlotState::Empty as u64 {
                continue;
            }
            subscriptions.push((
                slot[0].load(Ordering::Relaxed),
                state == SlotState::Ended as u64,
                fields(load(&slot[2..])),
            ));
        }
        subscriptions.sort_unstable_by_key(|s| s.0);
        Snapshot {
            saturated: v[0].load(Ordering::Relaxed) != 0,
            retired: v[1].load(Ordering::Relaxed),
            sealed: v[2].load(Ordering::Relaxed) != 0,
            ring: Ring {
                dispatched: ring[0],
                no_subscriber: ring[1],
                abandoned: ring[2],
            },
            totals,
            subscriptions,
            stale: false,
        }
    }

    /// Simulate a writer stuck mid-publication (tests of the stale path).
    #[cfg(test)]
    pub(crate) fn hold_odd(&self) {
        self.seq.fetch_add(1, Ordering::AcqRel);
    }
    #[cfg(test)]
    pub(crate) fn release_odd(&self) {
        self.seq.fetch_add(1, Ordering::AcqRel);
    }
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
