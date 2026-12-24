//! Network output status (API §25.2, MS-013 §5.4): the loss accounting of
//! the copy ring (L1), the network thread's ring items (L2) and the
//! subscription copies (L3).

use crate::routing::{ObserverCounts, Volume};

#[cfg(feature = "remote")]
use crate::adapters::remote::ledger::{Copies, Snapshot};

/// Stage L2: originals the network thread took from the copy ring.
///
/// `copied = dispatched + no_subscriber + abandoned + ring_pending`.
/// `ring_pending` is what is still in the ring (zero in a final report).
/// `copied` comes from L1 and the rest from L2, so in a reading marked
/// [`stale`](NetworkHealth::stale) this need not hold.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct RingCounts {
    /// Copied into the ring (L1 `copied`).
    pub copied: Volume,
    /// Taken with at least one active subscription.
    pub dispatched: Volume,
    /// Taken while no subscription was active.
    pub no_subscriber: Volume,
    /// Left in the ring when the output failed or shut down.
    pub abandoned: Volume,
    /// Still in the ring.
    pub ring_pending: Volume,
}

impl RingCounts {
    /// The L2 identity holds in records and bytes.
    pub fn is_conserved(&self) -> bool {
        let sum = |f: fn(&Volume) -> u64| {
            [
                self.dispatched,
                self.no_subscriber,
                self.abandoned,
                self.ring_pending,
            ]
            .iter()
            .map(f)
            .fold(0u64, u64::saturating_add)
        };
        sum(|v| v.records) == self.copied.records && sum(|v| v.bytes) == self.copied.bytes
    }
}

/// Stage L3: subscription copies (one per targeted subscription), cumulative
/// over ended subscriptions too.
///
/// - `targeted = filtered + offered + not_offered + offer_pending`
/// - `offered = gap + too_large + adapter_failed + enqueued`
/// - `enqueued = cut + sent + in_queue`
/// - `sent = acked + unacked + ack_pending`
///
/// `offer_pending`, `in_queue` and `ack_pending` are current values (zero in
/// a final report); the rest only grow.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct SubscriptionCounts {
    /// Active subscriptions when a ring item started.
    pub targeted: Volume,
    /// Excluded by the subscription's channel, level or originals filter.
    pub filtered: Volume,
    /// Offered to the subscription's queue (any outcome below).
    pub offered: Volume,
    /// The subscription ended before its copy was offered.
    pub not_offered: Volume,
    /// Targeted, not yet offered (current item).
    pub offer_pending: Volume,
    /// The subscription's window was full (its overflow policy applied).
    pub gap: Volume,
    /// Larger than the subscription's window or the record limit.
    pub too_large: Volume,
    /// The server failed to take the copy.
    pub adapter_failed: Volume,
    /// Queued for sending.
    pub enqueued: Volume,
    /// The subscription ended while the copy was queued or partly sent.
    pub cut: Volume,
    /// Fully handed to the stream.
    pub sent: Volume,
    /// Queued or partly sent now.
    pub in_queue: Volume,
    /// Acknowledged by the receiving client.
    pub acked: Volume,
    /// The subscription ended before the client acknowledged it.
    pub unacked: Volume,
    /// Sent, waiting for the client's ACK now.
    pub ack_pending: Volume,
}

impl SubscriptionCounts {
    /// The four L3 identities hold in records and bytes.
    pub fn is_conserved(&self) -> bool {
        let check = |f: fn(&Volume) -> u64| {
            let sum = |vs: &[Volume]| vs.iter().map(f).fold(0u64, u64::saturating_add);
            f(&self.targeted)
                == sum(&[
                    self.filtered,
                    self.offered,
                    self.not_offered,
                    self.offer_pending,
                ])
                && f(&self.offered)
                    == sum(&[self.gap, self.too_large, self.adapter_failed, self.enqueued])
                && f(&self.enqueued) == sum(&[self.cut, self.sent, self.in_queue])
                && f(&self.sent) == sum(&[self.acked, self.unacked, self.ack_pending])
        };
        check(|v| v.records) && check(|v| v.bytes)
    }
}

/// One subscription: active, or among the eight most recently ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct SubscriptionReport {
    /// Server-side subscription ID; a reconnect gets a new one.
    pub id: u64,
    /// The subscription ended.
    pub ended: bool,
    /// Its copies.
    pub counts: SubscriptionCounts,
}

/// The network output's accounting in [`Health`](super::Health).
///
/// The totals of each stage and each subscription's counts are separate
/// consistent snapshots, read without locking the writers; a reader that
/// meets a writer three times gets the last consistent one with `stale`
/// set. Each identity holds within its snapshot; [`ring`](Self::ring) spans
/// two, L1 and L2, and holds when `stale` is false. Across stages, and between
/// the L3 totals and a subscription's counts, values can differ momentarily
/// (a record counted in L1 may not be in L2 yet). The shutdown report's
/// final counts agree across all of them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct NetworkHealth {
    /// The network output thread failed, while running or while finishing
    /// at shutdown; only this output stopped and later records count
    /// `observed.output_failed`.
    pub failed: bool,
    /// A stage is the previous consistent snapshot.
    pub stale: bool,
    /// A counter reached `u64::MAX` and stopped there.
    pub saturated: bool,
    /// L1: originals on routes to the network output.
    pub observed: ObserverCounts,
    /// L2: ring items.
    pub ring: RingCounts,
    /// L3: subscription copies, including ended subscriptions.
    pub subscriptions: SubscriptionCounts,
    /// Active subscriptions and the eight most recently ended, by ID.
    pub recent: Vec<SubscriptionReport>,
    /// Ended subscriptions no longer listed in `recent`.
    pub retired: u64,
    /// Loss file intervals merged (`None` without a loss file).
    pub loss_file_coarsened: Option<u64>,
    /// Loss file entries dropped (`None` without a loss file).
    pub loss_file_dropped: Option<u64>,
}

#[cfg(feature = "remote")]
fn counts(c: &Copies) -> SubscriptionCounts {
    SubscriptionCounts {
        targeted: c.targeted,
        filtered: c.filtered,
        offered: c.offered,
        not_offered: c.not_offered,
        offer_pending: c.offer_pending,
        gap: c.gap,
        too_large: c.too_large,
        adapter_failed: c.adapter_failed,
        enqueued: c.enqueued,
        cut: c.cut,
        sent: c.sent,
        in_queue: c.in_queue,
        acked: c.acked,
        unacked: c.unacked,
        ack_pending: c.ack_pending,
    }
}

/// Combine a hub snapshot (L2, L3) taken first with an L1 snapshot taken
/// after it, so `copied` covers every original L2 counted.
#[cfg(feature = "remote")]
pub(crate) fn health(
    hub: Snapshot,
    observed: Option<ObserverCounts>,
    last_observed: ObserverCounts,
    failed: bool,
) -> NetworkHealth {
    let stale_l1 = observed.is_none();
    let observed = observed.unwrap_or(last_observed);
    let r = hub.ring;
    let taken = |f: fn(&Volume) -> u64| {
        f(&r.dispatched)
            .saturating_add(f(&r.no_subscriber))
            .saturating_add(f(&r.abandoned))
    };
    let copied = observed.copied;
    NetworkHealth {
        failed,
        stale: hub.stale || stale_l1,
        saturated: hub.saturated,
        observed,
        ring: RingCounts {
            copied,
            dispatched: r.dispatched,
            no_subscriber: r.no_subscriber,
            abandoned: r.abandoned,
            ring_pending: Volume {
                records: copied.records.saturating_sub(taken(|v| v.records)),
                bytes: copied.bytes.saturating_sub(taken(|v| v.bytes)),
            },
        },
        subscriptions: counts(&hub.totals),
        recent: hub
            .subscriptions
            .iter()
            .map(|(id, ended, c)| SubscriptionReport {
                id: *id,
                ended: *ended,
                counts: counts(c),
            })
            .collect(),
        retired: hub.retired,
        loss_file_coarsened: None,
        loss_file_dropped: None,
    }
}
