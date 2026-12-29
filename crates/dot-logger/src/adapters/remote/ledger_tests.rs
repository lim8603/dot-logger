//! Network output accounting in the hub (MS-013 §5.4, TASK-050 S2).
#![allow(clippy::unwrap_used)]
use super::hub::{EndCause, Event, Subscription};
use super::ledger::{Copies, Snapshot};
use super::*;
use crate::routing::Volume;
use crate::{capture::*, config::*, platform::*, query::QueryBudget};
use std::{
    net::SocketAddr,
    sync::Arc,
    task::Waker,
    time::{Duration, Instant},
};

fn limits(subscriptions: usize) -> RemoteLimits {
    RemoteLimits {
        connections: 4,
        subscriptions,
        commands: 4,
        message_bytes: MAX_CHUNK_BYTES + 1024,
        record_bytes: 1024 * 1024,
        subscription_records: 4,
        subscription_bytes: 2 * 1024 * 1024,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(1),
    }
}
fn budget() -> QueryBudget {
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 260 * 1024 * 1024,
            input_bytes: 1024 * 1024,
            raw_bytes: 0,
            output_bytes: 1024 * 1024,
            external_bytes: 256 * 1024 * 1024,
            control_bytes: 1024 * 1024,
            worker_bytes: 1024 * 1024,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 8,
                slot_bytes: 256,
                important_slots: 0,
            },
            raw: None,
        }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&PlatformCapabilities::default())
    .unwrap();
    QueryBudget::new(&plan)
}
fn record(seq: u64, channel: u32, len: usize) -> CapturedRecord {
    CapturedRecord {
        receipt: CaptureReceipt {
            session_id: 42,
            producer_id: 0,
            accepted_seq: seq,
        },
        metadata: RecordMetadata {
            channel_id: channel,
            schema_id: 99,
            schema_version: 1,
            mono_ns: seq,
            real_ns: seq as i64,
            source_time: None,
            level: Level::Info,
            importance: Some(Importance::Normal),
        },
        revision: 1,
        payload_len: len,
    }
}
fn filter(channel: Option<u32>, overflow: OverflowPolicy) -> SubscriptionFilter {
    SubscriptionFilter {
        channel,
        minimum_level: Level::Trace,
        originals: true,
        overflow,
    }
}
fn peer() -> SocketAddr {
    "127.0.0.1:9".parse().unwrap()
}
fn waker() -> Waker {
    Waker::noop().clone()
}
fn v(records: u64, bytes: u64) -> Volume {
    Volume { records, bytes }
}
fn hub(subscriptions: usize) -> (RemoteHub, CommandInbox, QueryBudget) {
    let b = budget();
    let (hub, inbox) = RemoteHub::accounting(&b, limits(subscriptions), None).unwrap();
    (hub, inbox, b)
}
fn sub(hub: &RemoteHub, channel: Option<u32>, records: usize, bytes: usize) -> Arc<Subscription> {
    hub.subscribe(
        peer(),
        filter(channel, OverflowPolicy::Gap),
        records,
        bytes,
        Duration::from_secs(5),
        false,
    )
    .unwrap()
}
/// One whole ring item as the network thread carries it; returns how many
/// subscriptions were owed a copy.
fn item(hub: &RemoteHub, seq: u64, channel: u32, payload: &[u8]) -> usize {
    let r = record(seq, channel, payload.len());
    let mut owed = [0u64; 16];
    hub.record_item(r, payload, false, &mut owed).unwrap();
    owed.iter().filter(|id| **id != 0).count()
}
fn chunk(s: &Subscription) -> super::types::Chunk {
    match s.next(&waker()).unwrap() {
        Some(Event::Chunk(c)) => c,
        _ => panic!("expected a chunk"),
    }
}
fn ack(hub: &RemoteHub, c: &super::types::Chunk) -> Result<(), RemoteError> {
    hub.ack_batch(
        vec![Ack {
            subscription: c.subscription,
            transfer: c.transfer,
            generation: c.generation,
            receipt: c.record.receipt,
        }],
        peer(),
    )
}
fn per(s: &Snapshot, id: u64) -> (bool, Copies) {
    s.subscriptions
        .iter()
        .find(|e| e.0 == id)
        .map(|e| (e.1, e.2))
        .unwrap()
}
/// Final identities after the end: every cumulative identity holds, the
/// instantaneous values are zero and L2 accounts for every copied original.
fn assert_final(s: &Snapshot, copied: Volume) {
    let t = &s.totals;
    assert!(t.is_conserved(), "{t:?}");
    for (name, v) in [
        ("offer_pending", t.offer_pending),
        ("in_queue", t.in_queue),
        ("ack_pending", t.ack_pending),
    ] {
        assert_eq!(v, Volume::default(), "{name}");
    }
    let r = &s.ring;
    assert_eq!(
        copied.records,
        r.dispatched.records + r.no_subscriber.records + r.abandoned.records
    );
    assert_eq!(
        copied.bytes,
        r.dispatched.bytes + r.no_subscriber.bytes + r.abandoned.bytes
    );
    for (_, _, c) in &s.subscriptions {
        assert!(c.is_conserved(), "{c:?}");
    }
}

#[test]
fn an_item_is_targeted_filtered_offered_sent_and_acknowledged_once() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    let b = sub(&hub, Some(9), 4, 1 << 20);
    // No item before any subscriber: no_subscriber.
    let (hub0, _i0, _b0) = self::hub(4);
    assert_eq!(item(&hub0, 1, 7, &[1; 5]), 0);
    assert_eq!(hub0.counts().ring.no_subscriber, v(1, 5));

    let r = record(1, 7, 10);
    let mut owed = [0u64; 4];
    assert_eq!(hub.begin_item(&r, false, &mut owed).unwrap(), 1);
    assert_eq!(owed[0], a.id);
    // Right after the item start: targeted 2 = filtered 1 + offer_pending 1.
    let s = hub.counts();
    assert_eq!(s.ring.dispatched, v(1, 10));
    assert_eq!(s.totals.targeted, v(2, 20));
    assert_eq!(s.totals.filtered, v(1, 10));
    assert_eq!(s.totals.offer_pending, v(1, 10));
    assert!(s.totals.is_conserved());
    assert_eq!(per(&s, b.id).1.filtered, v(1, 10));
    hub.offer_item(a.id, r, &[3; 10], false).unwrap();
    // The settled entry is not offered again.
    hub.offer_item(a.id, r, &[3; 10], false).unwrap();
    let s = hub.counts();
    assert_eq!(s.totals.offer_pending, Volume::default());
    assert_eq!(s.totals.enqueued, v(1, 10));
    assert_eq!(s.totals.in_queue, v(1, 10));
    assert!(s.totals.is_conserved());
    hub.end_item().unwrap();
    assert_eq!(hub.counts().totals.not_offered, Volume::default());

    let c = chunk(&a);
    let s = hub.counts();
    assert_eq!((s.totals.sent, s.totals.ack_pending), (v(1, 10), v(1, 10)));
    assert!(s.totals.is_conserved());
    ack(&hub, &c).unwrap();
    let s = hub.counts();
    assert_eq!(s.totals.acked, v(1, 10));
    assert_final(&s, v(1, 10));
    assert_eq!(per(&s, a.id), (false, s.totals_without_filtered()));
}

trait Without {
    fn totals_without_filtered(&self) -> Copies;
}
impl Without for Snapshot {
    fn totals_without_filtered(&self) -> Copies {
        let mut c = self.totals;
        c.targeted.records -= self.totals.filtered.records;
        c.targeted.bytes -= self.totals.filtered.bytes;
        c.filtered = Volume::default();
        c
    }
}

#[test]
fn a_full_window_is_gap_and_the_client_sees_the_same_count() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 1, 1 << 20);
    for seq in 1..=4 {
        item(&hub, seq, 7, &[seq as u8; 4]);
    }
    let s = hub.counts();
    assert_eq!(s.totals.enqueued, v(1, 4));
    assert_eq!(s.totals.gap, v(3, 12));
    assert!(s.totals.is_conserved());
    let c = chunk(&a);
    let Some(Event::Gap { first, last, .. }) = a.next(&waker()).unwrap() else {
        panic!("gap")
    };
    // Client Gap records = server gap.
    assert_eq!(last - first + 1, s.totals.gap.records);
    ack(&hub, &c).unwrap();
    drop(a);
    assert_final(&hub.counts(), v(4, 16));
}

#[test]
fn a_copy_that_can_never_fit_is_too_large_and_takes_no_transfer_number() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 64);
    item(&hub, 1, 7, &[1; 100]);
    item(&hub, 2, 7, &[2; 8]);
    let s = hub.counts();
    assert_eq!(s.totals.too_large, v(1, 100));
    assert_eq!(s.totals.gap, Volume::default());
    assert!(s.totals.is_conserved());
    // The next queued copy is transfer 1: the client sees no hole.
    let c = chunk(&a);
    assert_eq!(c.transfer, 1);
    assert!(a.next(&waker()).unwrap().is_none());
    ack(&hub, &c).unwrap();
    drop(a);
    assert_final(&hub.counts(), v(2, 108));
}

#[test]
fn ending_a_stream_cuts_queued_and_partial_copies_and_leaves_sent_unacked() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 2 << 20);
    item(&hub, 1, 7, &[1; 3]); // sent, never acknowledged
    item(&hub, 2, 7, &vec![2; MAX_CHUNK_BYTES + 1]); // partial
    item(&hub, 3, 7, &[3; 5]); // queued
    let first = chunk(&a);
    assert_eq!(first.data.len(), 3);
    let part = chunk(&a);
    assert_eq!(part.data.len(), MAX_CHUNK_BYTES);
    let s = hub.counts();
    assert_eq!(s.totals.sent, v(1, 3));
    assert_eq!(s.totals.in_queue.records, 2);
    a.close();
    let s = hub.counts();
    assert_eq!(s.totals.unacked, v(1, 3));
    assert_eq!(s.totals.cut, v(2, (MAX_CHUNK_BYTES + 1 + 5) as u64));
    let (ended, counts) = per(&s, a.id);
    assert!(ended);
    assert_eq!(counts.cut.records, 2);
    // A late ACK finds the stream gone and changes nothing.
    assert_eq!(ack(&hub, &first), Err(RemoteError::Gone));
    assert_eq!(hub.counts(), s);
    assert_final(&s, v(3, (MAX_CHUNK_BYTES + 1 + 8) as u64));
}

#[test]
fn a_stream_ending_mid_item_stays_owed_until_the_item_ends() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    let b = sub(&hub, None, 4, 1 << 20);
    let r = record(1, 7, 6);
    let mut owed = [0u64; 4];
    assert_eq!(hub.begin_item(&r, false, &mut owed).unwrap(), 2);
    hub.offer_item(a.id, r, &[1; 6], false).unwrap();
    let id = b.id;
    drop(b);
    hub.offer_item(id, r, &[1; 6], false).unwrap();
    let s = hub.counts();
    // Still owed after the end, and the identity holds.
    assert_eq!(s.totals.offer_pending, v(1, 6));
    assert!(s.totals.is_conserved());
    assert!(per(&s, id).0);
    hub.end_item().unwrap();
    let s = hub.counts();
    assert_eq!(s.totals.not_offered, v(1, 6));
    assert_eq!(per(&s, id).1.not_offered, v(1, 6));
    a.close();
    assert_final(&hub.counts(), v(1, 6));
}

/// The scripted item steps, each a place the network thread may stop.
#[derive(Clone, Copy, Debug)]
enum Stop {
    BeforeStart,
    AfterFilter,
    AfterGap,
    AfterTooLarge,
    AfterOffer,
    BeforeEnd,
}

#[test]
fn sealing_at_every_step_counts_each_copy_exactly_once_and_freezes_the_counts() {
    for stop in [
        Stop::BeforeStart,
        Stop::AfterFilter,
        Stop::AfterGap,
        Stop::AfterTooLarge,
        Stop::AfterOffer,
        Stop::BeforeEnd,
    ] {
        let (hub, _inbox, _b) = hub(4);
        let filtered = sub(&hub, Some(9), 4, 1 << 20);
        let full = sub(&hub, None, 1, 1 << 20);
        let small = sub(&hub, None, 4, 8);
        let ok = sub(&hub, None, 4, 1 << 20);
        // One earlier item fills `full` and is sent to `ok` (ack pending).
        item(&hub, 1, 7, &[1; 4]);
        let sent = chunk(&ok);
        // Two originals copied into the ring: the open one and one behind it.
        let copied = v(3, 4 + 16 + 16);
        let r = record(2, 7, 16);
        let p = [2u8; 16];
        let mut owed = [0u64; 4];
        let started = !matches!(stop, Stop::BeforeStart);
        if started {
            assert_eq!(hub.begin_item(&r, false, &mut owed).unwrap(), 3);
            assert_eq!(hub.counts().totals.filtered.records, 2);
        }
        let steps = [
            (Stop::AfterGap, full.id),
            (Stop::AfterTooLarge, small.id),
            (Stop::AfterOffer, ok.id),
        ];
        let reached = |s: Stop| match stop {
            Stop::BeforeStart | Stop::AfterFilter => false,
            Stop::AfterGap => matches!(s, Stop::AfterGap),
            Stop::AfterTooLarge => matches!(s, Stop::AfterGap | Stop::AfterTooLarge),
            Stop::AfterOffer | Stop::BeforeEnd => true,
        };
        for (s, id) in steps {
            if reached(s) {
                hub.offer_item(id, r, &p, false).unwrap();
            }
        }
        let snapshot = hub.counts();
        assert!(snapshot.totals.is_conserved(), "{stop:?}");
        assert!(hub.try_seal(copied), "{stop:?}");
        let sealed = hub.counts();
        assert!(sealed.sealed);
        // Only streams end: the listener still serves management requests.
        assert!(!hub.shared.closed.load(std::sync::atomic::Ordering::Acquire));
        assert_final(&sealed, copied);
        // Exactly once per copy: offered + not_offered + filtered = targeted.
        let t = sealed.totals;
        let expected = if started { 4 + 4 } else { 4 };
        assert_eq!(t.targeted.records, expected, "{stop:?}");
        // A late network thread, remote send or ACK changes nothing.
        assert_eq!(hub.begin_item(&r, false, &mut owed), Err(RemoteError::Gone));
        assert_eq!(hub.offer_item(ok.id, r, &p, false), Err(RemoteError::Gone));
        assert_eq!(hub.end_item(), Err(RemoteError::Gone));
        assert!(ok.next(&waker()).is_err());
        assert_eq!(ack(&hub, &sent), Err(RemoteError::Gone));
        assert!(
            hub.subscribe(
                peer(),
                filter(None, OverflowPolicy::Gap),
                1,
                8,
                Duration::from_secs(1),
                false
            )
            .is_err()
        );
        drop((filtered, full, small, ok));
        assert_eq!(hub.counts(), sealed, "{stop:?}");
        // Repeating the seal is idempotent.
        assert!(hub.try_seal(copied));
        assert_eq!(hub.counts(), sealed, "{stop:?}");
    }
}

#[test]
fn a_busy_ledger_defers_the_seal_to_the_next_turn() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    // Hold the ledger as a stalled network thread inside a section would.
    let held = hub.shared.ledger_for_test();
    assert!(!hub.try_seal(v(0, 0)));
    drop(held);
    assert!(hub.try_seal(v(0, 0)));
    assert!(a.next(&waker()).is_err());
}

#[test]
fn a_lapsed_lease_ends_the_stream_with_cut_and_unacked() {
    let (hub, _inbox, _b) = hub(4);
    let a = hub
        .subscribe(
            peer(),
            filter(None, OverflowPolicy::Gap),
            4,
            1 << 20,
            Duration::from_secs(5),
            false,
        )
        .unwrap();
    item(&hub, 1, 7, &[1; 2]);
    item(&hub, 2, 7, &[2; 3]);
    let _ = chunk(&a);
    // The test picks the moment: judged after the sent copy's lease the
    // stream ends. No sleep, so a late scheduler cannot change the outcome.
    assert!(
        a.next_at(&waker(), Instant::now() + Duration::from_secs(60))
            .is_err()
    );
    let s = hub.counts();
    assert_eq!((s.totals.unacked, s.totals.cut), (v(1, 2), v(1, 3)));
    assert_final(&s, v(2, 5));
}

#[test]
fn disconnect_overflow_counts_the_overflowing_copy_as_gap_and_cuts_the_queue() {
    let (hub, _inbox, _b) = hub(4);
    let a = hub
        .subscribe(
            peer(),
            filter(None, OverflowPolicy::Disconnect),
            1,
            1 << 20,
            Duration::from_secs(5),
            false,
        )
        .unwrap();
    item(&hub, 1, 7, &[1; 2]);
    item(&hub, 2, 7, &[2; 3]);
    // Ended: the third item no longer targets it.
    assert_eq!(item(&hub, 3, 7, &[3; 4]), 0);
    let s = hub.counts();
    assert_eq!((s.totals.gap, s.totals.cut), (v(1, 3), v(1, 2)));
    assert_eq!(s.ring.no_subscriber, v(1, 4));
    assert!(per(&s, a.id).0);
    assert_final(&s, v(3, 9));
}

#[test]
fn ended_streams_keep_eight_details_and_the_rest_retire_into_the_totals() {
    let (hub, _inbox, _b) = hub(2);
    let mut ids = Vec::new();
    for seq in 1..=11u64 {
        let a = sub(&hub, None, 4, 1 << 20);
        ids.push(a.id);
        item(&hub, seq, 7, &[1; 2]);
        drop(a);
    }
    let s = hub.counts();
    assert_eq!(s.subscriptions.len(), 8);
    assert_eq!(s.retired, 3);
    assert!(s.subscriptions.iter().all(|e| e.1));
    assert_eq!(s.subscriptions[0].0, ids[3]);
    assert_eq!(s.totals.cut, v(11, 22));
    // The admission limit counts active streams only.
    let x = sub(&hub, None, 4, 8);
    let y = sub(&hub, None, 4, 8);
    assert!(matches!(
        hub.subscribe(
            peer(),
            filter(None, OverflowPolicy::Gap),
            1,
            8,
            Duration::from_secs(1),
            false
        ),
        Err(RemoteError::Limit)
    ));
    drop((x, y));
}

#[test]
fn a_reader_meeting_a_writer_three_times_gets_the_last_snapshot_marked_stale() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    item(&hub, 1, 7, &[1; 2]);
    let good = hub.counts();
    assert!(!good.stale);
    hub.shared.published_for_test().hold_odd();
    let stale = hub.counts();
    assert!(stale.stale);
    assert_eq!(
        Snapshot {
            stale: false,
            ..stale
        },
        good
    );
    hub.shared.published_for_test().release_odd();
    assert!(!hub.counts().stale);
    drop(a);
}

#[test]
fn a_legacy_hub_counts_nothing_and_reserves_no_ledger() {
    let b = budget();
    let before = b.used_bytes();
    let (hub, _inbox) = RemoteHub::new(&b, limits(4)).unwrap();
    let legacy = b.used_bytes() - before;
    drop(hub);
    let (counted, _inbox) = RemoteHub::accounting(&b, limits(4), None).unwrap();
    assert_eq!(
        b.used_bytes() - before,
        legacy + RemoteHub::ledger_bytes(&limits(4)).unwrap()
    );
    drop(counted);
    let (hub, _inbox) = RemoteHub::new(&b, limits(4)).unwrap();
    let a = sub(&hub, None, 4, 1 << 20);
    hub.offer(a.id, record(1, 7, 3), &[1; 3], false, 1).unwrap();
    assert_eq!(hub.counts(), Snapshot::default());
}

/// A busy network thread runs lock sections back to back. Each counter
/// group has its own sequence, so readers still get fresh, conserved
/// snapshots instead of falling back to `stale` (found by the S3 heap test:
/// one sequence over every group was stale throughout a backlog drain).
/// The reader starts after the writer's first publication and checks that
/// publications went on while it read (RV-302); a failed assertion in the
/// reader stops the writer, so the test reports it instead of hanging.
#[test]
#[cfg_attr(miri, ignore)]
fn readers_get_fresh_snapshots_while_the_writer_is_busy() {
    let (hub, _inbox, _b) = hub(4);
    let subs: Vec<_> = (0..4).map(|_| sub(&hub, None, 1, 1 << 20)).collect();
    let stop = std::sync::atomic::AtomicBool::new(false);
    struct StopOnDrop<'a>(&'a std::sync::atomic::AtomicBool);
    impl Drop for StopOnDrop<'_> {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let (fresh, stale, progressed) = std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut seq = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                seq += 1;
                item(&hub, seq, 7, &[1; 8]);
            }
        });
        let reader = scope.spawn(|| {
            let _stop = StopOnDrop(&stop);
            let begun = std::time::Instant::now();
            while hub.counts().ring.dispatched.records == 0 {
                assert!(
                    begun.elapsed() < Duration::from_secs(10),
                    "writer never started"
                );
                std::thread::yield_now();
            }
            let first = hub.counts().ring.dispatched.records;
            let (mut fresh, mut stale) = (0, 0);
            for _ in 0..2_000 {
                let s = hub.counts();
                assert!(s.totals.is_conserved(), "{s:?}");
                for (_, _, c) in &s.subscriptions {
                    assert!(c.is_conserved(), "{c:?}");
                }
                if s.stale { stale += 1 } else { fresh += 1 }
            }
            let progressed = hub.counts().ring.dispatched.records - first;
            (fresh, stale, progressed)
        });
        // Joined inside the scope: a reader panic resumes here, after its
        // guard stopped the writer.
        match reader.join() {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    });
    assert!(progressed > 0, "the writer published while the reader read");
    // With one sequence over every group this was stale nearly always, so
    // a majority of fresh snapshots tells the two apart. How large the
    // majority is depends on scheduling: a CI Windows runner got 1,744
    // fresh to 256 stale (about 6.8 to 1, run `46421455580`).
    assert!(
        fresh > stale,
        "fresh {fresh}, stale {stale}, progressed {progressed}"
    );
    drop(subs);
}

/// One queued and one sent copy on a stream whose last handle is being
/// dropped: the destructor waits for the ledger, so the seal cannot reach
/// the stream through the registry. The ledger settles it from its own
/// counts, and the late destructor changes nothing (RV-293).
#[test]
#[cfg_attr(miri, ignore)]
fn a_seal_settles_a_stream_whose_last_handle_is_being_dropped() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    item(&hub, 1, 7, &[1; 5]);
    item(&hub, 2, 7, &[1; 3]);
    let sent = chunk(&a); // 5 B sent, awaiting ACK; 3 B still queued
    assert_eq!(sent.data.len(), 5);
    let weak = Arc::downgrade(&a);
    let mut held = hub.shared.ledger_for_test();
    std::thread::scope(|scope| {
        let dropper = scope.spawn(move || drop(a));
        let begun = std::time::Instant::now();
        while weak.strong_count() > 0 {
            assert!(begun.elapsed() < Duration::from_secs(10));
            std::thread::yield_now();
        }
        // The handle is gone from the registry's view; its drop waits.
        hub.seal_held(&mut held, v(2, 8));
        let sealed = hub.counts();
        let t = &sealed.totals;
        assert_eq!((t.unacked, t.cut), (v(1, 5), v(1, 3)), "{t:?}");
        assert_final(&sealed, v(2, 8));
        assert!(sealed.sealed && per(&sealed, 1).0, "{sealed:?}");
        drop(held);
        dropper.join().unwrap();
        assert_eq!(hub.counts(), sealed, "the late destructor changes nothing");
    });
}

/// A stream whose state lock is poisoned cannot be ended through it; the
/// seal still settles its copies from the ledger (RV-293).
#[test]
fn a_seal_settles_a_poisoned_stream_from_the_ledger() {
    let (hub, _inbox, _b) = hub(4);
    let a = sub(&hub, None, 4, 1 << 20);
    item(&hub, 1, 7, &[1; 5]);
    a.poison_for_test();
    assert!(hub.try_seal(v(1, 5)));
    let sealed = hub.counts();
    assert_eq!(sealed.totals.cut, v(1, 5));
    assert_final(&sealed, v(1, 5));
    drop(a);
    assert_eq!(hub.counts(), sealed);
}

/// An owed copy of a stream that ended and retired while its item was
/// open settles in the totals only, not in the slot a new stream reused
/// (RV-295).
#[test]
fn an_owed_copy_of_a_retired_stream_does_not_land_on_the_slot_reused() {
    // Two active places: `a` keeps one while its handle lives.
    let (hub, _inbox, _b) = hub(2);
    let a = sub(&hub, None, 4, 1 << 20);
    let r = record(1, 7, 4);
    let mut owed = [0u64; 2];
    assert_eq!(hub.begin_item(&r, false, &mut owed).unwrap(), 1);
    a.close();
    // Eight more streams end: `a`, the oldest ended, retires; its slot is
    // the first empty one again.
    for _ in 0..ledger::RECENT {
        sub(&hub, None, 4, 1 << 20).close();
    }
    let b = sub(&hub, None, 4, 1 << 20);
    assert_eq!(b.slot_for_test(), a.slot_for_test(), "b reuses a's slot");
    hub.end_item().unwrap();
    let s = hub.counts();
    assert_eq!(s.totals.not_offered, v(1, 4));
    assert!(s.totals.is_conserved(), "{s:?}");
    let (ended, counts) = per(&s, b.id);
    assert!(!ended);
    assert_eq!(counts, Copies::default(), "the new stream owes nothing");
    assert!(s.subscriptions.iter().all(|e| e.0 != a.id), "a retired");
}

/// The loss file reads every group as of one publication: the totals equal
/// the sum of the listed streams (none retired) in each consistent read,
/// while a writer keeps publishing (RV-296). The read allocates nothing.
///
/// A read that overlaps a publication returns `false`, and a writer that
/// never pauses can overlap every attempt on a loaded runner (Ubuntu 1.85.0
/// CI, run `48277549201`). So racing reads are checked whenever they are
/// consistent, and one read after the writer stopped must be consistent.
/// The first publication is made before the writer starts, so the final
/// read has something to count however the threads are scheduled
/// (REV-093 RV-373). The boundary itself is checked deterministically by
/// `a_publication_inside_a_read_is_never_taken_as_one_sample`.
#[test]
#[cfg_attr(miri, ignore)]
fn a_consistent_read_matches_the_totals_to_the_streams() {
    fn check(snapshot: &Snapshot) {
        let sum = |pick: fn(&Copies) -> Volume| {
            snapshot
                .subscriptions
                .iter()
                .fold(Volume::default(), |a, e| Volume {
                    records: a.records + pick(&e.2).records,
                    bytes: a.bytes + pick(&e.2).bytes,
                })
        };
        let t = &snapshot.totals;
        assert_eq!(sum(|c| c.targeted), t.targeted, "{snapshot:?}");
        assert_eq!(sum(|c| c.gap), t.gap, "{snapshot:?}");
        assert_eq!(sum(|c| c.enqueued), t.enqueued, "{snapshot:?}");
    }
    let (hub, _inbox, _b) = hub(4);
    let subs: Vec<_> = (0..2).map(|_| sub(&hub, None, 1, 1 << 20)).collect();
    item(&hub, 1, 7, &[1; 8]);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut snapshot = Snapshot::with_capacity(4);
    let allocations = std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut seq = 1;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                seq += 1;
                item(&hub, seq, 7, &[1; 8]);
            }
        });
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut allocations = 0;
            for _ in 0..2_000 {
                let (ok, n) = crate::test_alloc::allocations(|| hub.counts_into(&mut snapshot));
                allocations += n;
                if ok {
                    check(&snapshot);
                }
            }
            allocations
        }));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        match result {
            Ok(r) => r,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    });
    // The writer has ended (the scope joined it): nothing can overlap.
    let (ok, n) = crate::test_alloc::allocations(|| hub.counts_into(&mut snapshot));
    assert!(ok, "a quiet read is consistent");
    check(&snapshot);
    assert!(snapshot.totals.targeted.records > 0, "{snapshot:?}");
    assert_eq!(allocations + n, 0);
    drop(subs);
}

/// RV-373 (RV-296): a publication between the totals and the stream groups
/// of one read never yields a sample mixing the two publications: that
/// attempt is dropped and the retry reads one publication. Without the
/// final epoch check the read would return the old totals with the new
/// stream counts and the sums would differ.
#[test]
fn a_publication_inside_a_read_is_never_taken_as_one_sample() {
    let (hub, _inbox, _b) = hub(4);
    let _subs: Vec<_> = (0..2).map(|_| sub(&hub, None, 4, 1 << 20)).collect();
    item(&hub, 1, 7, &[1; 8]);
    let fired = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (inner, flag) = (hub.clone(), fired.clone());
    super::ledger::BETWEEN_GROUPS.with(|h| {
        *h.borrow_mut() = Some(Box::new(move || {
            item(&inner, 2, 7, &[2; 8]);
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }));
    });
    let mut snapshot = Snapshot::with_capacity(4);
    assert!(hub.counts_into(&mut snapshot), "the retry is consistent");
    assert!(fired.load(std::sync::atomic::Ordering::Relaxed));
    let sum: u64 = snapshot
        .subscriptions
        .iter()
        .map(|e| e.2.targeted.records)
        .sum();
    assert_eq!(snapshot.totals.targeted.records, 4, "{snapshot:?}");
    assert_eq!(sum, 4, "one publication: {snapshot:?}");
}

/// RV-304: streams join and drop their last handle while other threads look
/// streams up. A lookup holds the registry and must never drop a live
/// stream's last handle (its destructor takes the ledger: the reverse lock
/// order). Test builds assert it in the destructor.
#[test]
#[cfg_attr(miri, ignore)]
fn lookups_never_drop_another_streams_last_handle() {
    let (hub, _inbox, _b) = hub(4);
    let stop = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        let churn = scope.spawn(|| {
            let begun = std::time::Instant::now();
            while begun.elapsed() < Duration::from_millis(300) {
                if let Ok(s) = hub.subscribe(
                    peer(),
                    filter(None, OverflowPolicy::Gap),
                    1,
                    1 << 20,
                    Duration::from_secs(5),
                    false,
                ) {
                    drop(s);
                }
            }
        });
        let lookups: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    let mut ids = [0u64; 4];
                    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        let n = hub.subscriptions(&mut ids);
                        // A lookup of another id upgrades nothing it skips.
                        let _ = hub.discard_generations(ids[..n].last().map_or(1, |i| i + 1), 1);
                    }
                })
            })
            .collect();
        let churned = churn.join();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for l in lookups {
            if let Err(panic) = l.join() {
                std::panic::resume_unwind(panic);
            }
        }
        if let Err(panic) = churned {
            std::panic::resume_unwind(panic);
        }
    });
}

// ------------------------------------------- TASK-052 S2: switch markers

/// Producers the marker tests use.
const P: usize = 2;
fn marker_hub(subscriptions: usize, enabled: bool) -> (RemoteHub, CommandInbox, QueryBudget) {
    let b = budget();
    let (hub, inbox) =
        RemoteHub::accounting(&b, limits(subscriptions), Some((P, enabled))).unwrap();
    (hub, inbox, b)
}
fn marker_sub(hub: &RemoteHub, records: usize, age: Duration) -> Arc<Subscription> {
    hub.subscribe(
        peer(),
        filter(None, OverflowPolicy::Gap),
        records,
        2 * 1024 * 1024,
        age,
        true,
    )
    .unwrap()
}
fn le(boundary: [u64; P]) -> Vec<u8> {
    boundary.iter().flat_map(|v| v.to_le_bytes()).collect()
}
/// The network thread took a marker: epoch, state, `at_ns = 10 × epoch`.
fn take(hub: &RemoteHub, epoch: u64, enabled: bool, boundary: [u64; P]) {
    let mut ids = [0u64; 8];
    hub.take_marker(epoch, enabled, epoch * 10, &le(boundary), &mut ids)
        .unwrap();
}
fn event(s: &Subscription) -> Event {
    s.next(&waker()).unwrap().unwrap()
}
/// `(epoch, enabled, at_ns, boundary)` of a marker event.
fn marker(e: Event) -> (u64, bool, u64, Vec<u64>) {
    match e {
        Event::Marker {
            subscription,
            epoch,
            enabled,
            at_ns,
            boundary,
        } => {
            assert_ne!(subscription, 0, "a stream's own ID");
            (epoch, enabled, at_ns, unpack_boundary(&boundary))
        }
        _ => panic!("expected a marker"),
    }
}
fn seq(e: Event) -> u64 {
    match e {
        Event::Chunk(c) => c.record.receipt.accepted_seq,
        _ => panic!("expected a chunk"),
    }
}

/// MS-013 §5.6 「구독 가입 fence」: a marker stream's first event is the
/// switch state at the ring position the network thread reached — the last
/// marker it took, or the start state — not the host's latest.
#[test]
fn a_marker_stream_starts_from_the_ring_position_state() {
    let (hub, _inbox, _b) = marker_hub(2, false);
    let early = marker_sub(&hub, 4, Duration::from_secs(5));
    assert_eq!(
        marker(event(&early)),
        (0, false, 0, vec![0, 0]),
        "start state"
    );
    take(&hub, 1, true, [5, 6]);
    assert_eq!(marker(event(&early)), (1, true, 10, vec![5, 6]));
    let late = marker_sub(&hub, 4, Duration::from_secs(5));
    assert_eq!(
        marker(event(&late)),
        (1, true, 10, vec![5, 6]),
        "joined after the marker: starts from it, gets it once"
    );
    assert!(late.next(&waker()).unwrap().is_none());
}

/// A marker keeps its place among the records: after the ones taken before
/// it, before the ones taken after it (MS-013 §5.6 「링 안 순서」).
#[test]
fn markers_keep_their_place_among_records() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = marker(event(&s));
    item(&hub, 1, 7, &[1; 8]);
    take(&hub, 1, false, [2, 1]);
    item(&hub, 2, 7, &[2; 8]);
    assert_eq!(seq(event(&s)), 1);
    assert_eq!(marker(event(&s)).0, 1);
    assert_eq!(seq(event(&s)), 2);
}

/// A marker never comes between the chunks of one record, and it closes an
/// open gap first: the gap frame goes right before it (MS-013 §5.6 「구독
/// 큐 순서」). Markers use no ACK window: a full window still lets one by.
#[test]
fn a_marker_never_splits_a_record_and_follows_the_gap_it_closes() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let chunked = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = marker(event(&chunked));
    let big = vec![9u8; 3 * MAX_CHUNK_BYTES];
    item(&hub, 1, 7, &big);
    take(&hub, 1, false, [2, 1]);
    for offset in [0, MAX_CHUNK_BYTES, 2 * MAX_CHUNK_BYTES] {
        match event(&chunked) {
            Event::Chunk(c) => assert_eq!(c.offset, offset as u64),
            _ => panic!("a marker between the chunks of one record"),
        }
    }
    assert_eq!(marker(event(&chunked)).0, 1);

    // Window of one record: 2 overflows into a gap, the marker closes it.
    let narrow = marker_sub(&hub, 1, Duration::from_secs(5));
    let _ = marker(event(&narrow));
    item(&hub, 2, 7, &[2; 8]);
    item(&hub, 3, 7, &[3; 8]);
    take(&hub, 2, true, [4, 1]);
    item(&hub, 4, 7, &[4; 8]);
    assert_eq!(seq(event(&narrow)), 2);
    match event(&narrow) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (2, 2)),
        _ => panic!("the open gap goes before the marker"),
    }
    assert_eq!(marker(event(&narrow)).0, 2, "the window was full");
    match event(&narrow) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (3, 3), "a new gap"),
        _ => panic!("expected the gap after the marker"),
    }
    let s = hub.counts();
    assert!(s.totals.is_conserved(), "{s:?}");
}

/// A second marker before the first was sent ends that stream with
/// `MarkerOverflow` (MS-013 §5.6); its queued copies are cut, the counts
/// stay conserved. A stream that sent the first marker in time goes on.
#[test]
fn a_second_marker_before_the_first_was_sent_ends_the_stream() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let slow = marker_sub(&hub, 4, Duration::from_secs(5));
    let quick = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = marker(event(&slow));
    let _ = marker(event(&quick));
    item(&hub, 1, 7, &[1; 8]);
    take(&hub, 1, false, [2, 1]);
    assert_eq!(seq(event(&quick)), 1);
    assert_eq!(marker(event(&quick)).0, 1);
    take(&hub, 2, true, [2, 1]);
    assert_eq!(slow.ended_by(), Some(EndCause::MarkerOverflow));
    assert_eq!(marker(event(&slow)).0, 1, "the waiting marker (S3 RV-382)");
    assert!(
        matches!(event(&slow), Event::End { .. }),
        "End, then Gone (S3)"
    );
    assert_eq!(slow.next(&waker()).err(), Some(RemoteError::Gone));
    assert_eq!(quick.ended_by(), None);
    assert_eq!(marker(event(&quick)).0, 2);
    let s = hub.counts();
    let (ended, c) = per(&s, slow.id);
    assert!(ended);
    assert_eq!(c.cut, v(1, 8), "its queued record");
    assert!(s.totals.is_conserved(), "{s:?}");
}

/// Streams that did not ask for markers get neither markers nor heartbeats.
/// Its records are ACKed, so no lease can end it first; the times are
/// given, not slept (RV-370).
#[test]
fn streams_without_markers_get_no_markers_or_heartbeats() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let plain = hub
        .subscribe(
            peer(),
            filter(None, OverflowPolicy::Gap),
            4,
            1024,
            Duration::from_secs(5),
            false,
        )
        .unwrap();
    item(&hub, 1, 7, &[1; 8]);
    take(&hub, 1, false, [2, 1]);
    item(&hub, 2, 7, &[2; 8]);
    for want in [1, 2] {
        let c = chunk(&plain);
        assert_eq!(c.record.receipt.accepted_seq, want);
        ack(&hub, &c).unwrap();
    }
    let later = Instant::now() + Duration::from_secs(3600);
    assert!(plain.next_at(&waker(), later).unwrap().is_none());
    assert_eq!(plain.heartbeat_at(), None);
}

/// H3: a marker stream with nothing to send gets a heartbeat every half
/// age; records and markers go first. Each call is at a given time, so a
/// late scheduler cannot shift the half age (RV-370). The age is the
/// longest allowed, since nothing sleeps: the real-clock ACK of the record
/// has the whole 10 s lease, not a 60 ms one.
#[test]
fn an_idle_marker_stream_gets_a_heartbeat_every_half_age() {
    let age = Duration::from_secs(10);
    let just_before = |due: Instant| due.checked_sub(Duration::from_nanos(1)).unwrap();
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, age);
    let _ = marker(event(&s));
    let due = s.heartbeat_at().unwrap();
    assert!(
        s.next_at(&waker(), just_before(due)).unwrap().is_none(),
        "not due yet"
    );
    item(&hub, 1, 7, &[1; 8]);
    let c = match s.next_at(&waker(), due).unwrap() {
        Some(Event::Chunk(c)) => c,
        _ => panic!("a record before the heartbeat"),
    };
    assert_eq!(c.record.receipt.accepted_seq, 1);
    ack(&hub, &c).unwrap();
    let due = s.heartbeat_at().unwrap();
    assert!(
        s.next_at(&waker(), just_before(due)).unwrap().is_none(),
        "not due yet"
    );
    match s.next_at(&waker(), due).unwrap() {
        Some(Event::Heartbeat { subscription }) => assert_eq!(subscription, s.id),
        _ => panic!("expected a heartbeat"),
    }
    assert!(
        s.next_at(&waker(), due).unwrap().is_none(),
        "one per half age"
    );
}

/// RV-372: `next` reads the clock once it holds both locks. A lease that
/// ran out while it waited for the ledger is lapsed: the stream ends, its
/// copy is `cut`, nothing is sent. However late the thread gets to the
/// lock, it reads a time after the release, so the outcome is fixed.
#[test]
fn a_lease_that_lapses_while_waiting_for_the_ledger_sends_nothing() {
    let (hub, _inbox, _b) = hub(4);
    let a = hub
        .subscribe(
            peer(),
            filter(None, OverflowPolicy::Gap),
            4,
            1 << 20,
            Duration::from_millis(20),
            false,
        )
        .unwrap();
    item(&hub, 1, 7, &[1; 1]);
    let held = hub.shared.ledger_for_test();
    std::thread::scope(|scope| {
        let next = scope.spawn(|| a.next(&waker()).map(|e| e.is_some()));
        std::thread::sleep(Duration::from_millis(60));
        drop(held);
        assert_eq!(next.join().unwrap(), Err(RemoteError::Gone));
    });
    let s = hub.counts();
    let (ended, c) = per(&s, a.id);
    assert!(ended);
    assert_eq!((c.cut, c.sent), (v(1, 1), v(0, 0)), "{c:?}");
    assert!(s.totals.is_conserved(), "{s:?}");
}

/// RV-369: the stream queries take the ledger before the stream's state,
/// as every state access does. A query waiting for the ledger holds no
/// state, so the host — ledger held, then each state (seal) — never waits
/// for it.
#[test]
fn a_stream_query_waiting_for_the_ledger_holds_no_state() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let held = hub.shared.ledger_for_test();
    std::thread::scope(|scope| {
        let heartbeat = scope.spawn(|| s.heartbeat_at().is_some());
        let ended = scope.spawn(|| s.ended_by());
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            !heartbeat.is_finished(),
            "heartbeat_at waits for the ledger"
        );
        assert!(!ended.is_finished(), "ended_by waits for the ledger");
        assert!(s.state_free_for_test(), "while holding no state");
        drop(held);
        assert!(heartbeat.join().unwrap());
        assert_eq!(ended.join().unwrap(), None);
    });
}

/// A hub without a switch has no markers: marker streams are refused.
#[test]
fn a_hub_without_a_switch_refuses_marker_streams() {
    let (hub, _inbox, _b) = hub(2);
    let refused = hub.subscribe(
        peer(),
        filter(None, OverflowPolicy::Gap),
        4,
        1024,
        Duration::from_secs(5),
        true,
    );
    assert_eq!(refused.err(), Some(RemoteError::Unsupported));
    let mut ids = [0u64; 2];
    assert_eq!(
        hub.take_marker(1, true, 1, &le([1, 1]), &mut ids),
        Err(RemoteError::Unsupported)
    );
}

/// The network thread allocates nothing when it hands a marker to the hub
/// and its streams (RV-300); the places were built at subscribe. The hub's
/// reservation covers the places (MS-013 §5.10).
#[test]
fn taking_a_marker_allocates_nothing_and_its_places_are_reserved() {
    let (hub, _inbox, b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let other = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = (marker(event(&s)), marker(event(&other)));
    let bytes = le([3, 4]);
    let mut ids = [0u64; 8];
    let (r, allocations) =
        crate::test_alloc::allocations(|| hub.take_marker(1, false, 10, &bytes, &mut ids));
    assert_eq!(r, Ok(()));
    assert_eq!(allocations, 0);
    assert_eq!(marker(event(&s)).3, vec![3, 4]);
    // Reservation: the same limits with and without markers differ by the
    // places (the ring-position marker and one per subscription).
    let plain = budget();
    let (without, _i) = RemoteHub::accounting(&plain, limits(2), None).unwrap();
    let extra = RemoteHub::marker_bytes(&limits(2), P).unwrap();
    assert_eq!(b.used_bytes(), plain.used_bytes() + extra);
    drop(without);
}

// ------------------------------------------- TASK-052 S3: the End event

/// The End event of a marker stream that ended, or a panic.
fn end(e: Event) -> super::hub::EndValues {
    match e {
        Event::End { subscription, end } => {
            assert_ne!(subscription, 0, "a stream's own ID");
            end
        }
        _ => panic!("expected the End event"),
    }
}
/// After its End a stream gives `Gone`, never a second End.
fn assert_over(s: &Subscription) {
    assert_eq!(s.next(&waker()).err(), Some(RemoteError::Gone));
    assert_eq!(s.next(&waker()).err(), Some(RemoteError::Gone));
}

/// MS-013 §5.6 End 수치: the End carries the hub's counts for the stream
/// right after its end — `cut` (queued, never sent) and `unacked` (sent,
/// not acknowledged) — the same numbers the ledger publishes for it. A
/// forced end (`MarkerOverflow`) sends the waiting marker, then the End,
/// then `Gone`.
#[test]
fn a_forced_end_carries_the_streams_own_cut_and_unacked() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = marker(event(&s));
    item(&hub, 1, 7, &[1; 8]);
    item(&hub, 2, 7, &[2; 8]);
    item(&hub, 3, 7, &[3; 8]);
    let acked = chunk(&s);
    ack(&hub, &acked).unwrap();
    let _sent = chunk(&s); // record 2: sent, never acknowledged
    take(&hub, 1, false, [4, 1]);
    take(&hub, 2, true, [4, 1]); // before the first was sent
    assert_eq!(marker(event(&s)).0, 1, "the waiting marker, not the second");
    let e = end(event(&s));
    assert_eq!(e.cause, EndCause::MarkerOverflow);
    assert_eq!((e.cut, e.unacked), (1, 1), "record 3 cut, record 2 unacked");
    let (ended, c) = per(&hub.counts(), s.id);
    assert!(ended);
    assert_eq!((c.cut.records, c.unacked.records), (e.cut, e.unacked));
    assert_over(&s);
}

/// REV-093 follow-up ②: the End's place when the initial marker was not
/// yet sent and when it was. The marker waiting in the place goes before
/// the End (REV-095 RV-382), so an unsent initial marker is still the first
/// event; the marker that overflowed is never sent.
#[test]
fn a_marker_overflow_before_and_after_the_initial_marker_ends_with_one_end() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    // The initial marker still waits: the next marker overflows the place.
    let unsent = marker_sub(&hub, 4, Duration::from_secs(5));
    take(&hub, 1, false, [1, 1]);
    assert_eq!(
        marker(event(&unsent)),
        (0, true, 0, vec![0, 0]),
        "the initial marker is still the first event"
    );
    let e = end(event(&unsent));
    assert_eq!(
        (e.cause, e.cut, e.unacked),
        (EndCause::MarkerOverflow, 0, 0)
    );
    assert_over(&unsent);
    // The initial marker went out; the next one waits, a third overflows.
    let sent = marker_sub(&hub, 4, Duration::from_secs(5));
    assert_eq!(marker(event(&sent)).0, 1, "starts from the ring position");
    take(&hub, 2, true, [1, 1]);
    take(&hub, 3, false, [1, 1]);
    assert_eq!(marker(event(&sent)).0, 2, "the waiting marker");
    let e = end(event(&sent));
    assert_eq!(e.cause, EndCause::MarkerOverflow, "epoch 3 is never sent");
    assert_over(&sent);
}

/// A normal end (seal at shutdown) first sends the marker and the gaps
/// still waiting, in their order, then the End: nothing the stream had
/// placed before the end is lost. With nothing waiting the End is next.
#[test]
fn a_shutdown_end_sends_the_waiting_marker_and_gaps_then_the_end() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let narrow = marker_sub(&hub, 1, Duration::from_secs(5));
    let idle = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = (marker(event(&narrow)), marker(event(&idle)));
    item(&hub, 1, 7, &[1; 8]);
    item(&hub, 2, 7, &[2; 8]); // overflows: gap 2
    take(&hub, 1, false, [3, 1]);
    item(&hub, 3, 7, &[3; 8]); // overflows after the marker: gap 3
    let c = chunk(&idle);
    ack(&hub, &c).unwrap();
    let c = chunk(&idle);
    ack(&hub, &c).unwrap();
    let _ = marker(event(&idle));
    let c = chunk(&idle);
    ack(&hub, &c).unwrap();
    assert!(hub.try_seal(Volume::default()));
    // narrow: record 1 queued is cut by the end; then gap 2, the marker,
    // gap 3, and the End.
    match event(&narrow) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (2, 2)),
        _ => panic!("the marker's gap first"),
    }
    assert_eq!(marker(event(&narrow)).0, 1);
    match event(&narrow) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (3, 3)),
        _ => panic!("the gap after the marker"),
    }
    let e = end(event(&narrow));
    assert_eq!((e.cause, e.cut, e.unacked), (EndCause::Shutdown, 1, 0));
    assert_over(&narrow);
    let e = end(event(&idle));
    assert_eq!((e.cause, e.cut, e.unacked), (EndCause::Shutdown, 0, 0));
    assert_over(&idle);
}

/// A full window under `Disconnect` ends a marker stream with `Limit`, the
/// overflowing copy reported as its last gap; a lapsed lease ends with
/// `Lease`. Each End has that stream's own counts.
#[test]
fn a_window_limit_and_a_lapsed_lease_end_with_their_own_reasons() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let strict = hub
        .subscribe(
            peer(),
            filter(None, OverflowPolicy::Disconnect),
            1,
            1024,
            Duration::from_secs(5),
            true,
        )
        .unwrap();
    let lease = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = (marker(event(&strict)), marker(event(&lease)));
    item(&hub, 1, 7, &[1; 8]);
    let _sent = chunk(&lease);
    item(&hub, 2, 7, &[2; 8]); // strict: window of one is full
    match event(&strict) {
        Event::Gap { first, last, .. } => {
            assert_eq!((first, last), (2, 2), "the copy over the limit")
        }
        _ => panic!("the overflowing copy is reported first (RV-380)"),
    }
    let e = end(event(&strict));
    assert_eq!((e.cause, e.cut, e.unacked), (EndCause::Limit, 1, 0));
    assert_over(&strict);
    let later = Instant::now() + Duration::from_secs(60);
    match lease.next_at(&waker(), later).unwrap() {
        Some(Event::End { end, .. }) => {
            assert_eq!((end.cause, end.cut, end.unacked), (EndCause::Lease, 1, 1));
        }
        _ => panic!("expected the lease's End"),
    }
    assert_over(&lease);
}

/// The hub closed (admission off) before `try_close` could end a marker
/// stream: the stream ends itself with `Shutdown` at its next call, so its
/// End still has counts taken at its end. A plain stream gets `Gone`.
#[test]
fn a_closed_hub_ends_a_marker_stream_at_its_next_call() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let plain = sub(&hub, None, 4, 1024);
    let _ = marker(event(&s));
    item(&hub, 1, 7, &[1; 8]);
    let _sent = chunk(&s);
    item(&hub, 2, 7, &[2; 8]);
    hub.shared
        .closed
        .store(true, std::sync::atomic::Ordering::Release);
    let e = end(event(&s));
    assert_eq!((e.cause, e.cut, e.unacked), (EndCause::Shutdown, 1, 1));
    let (ended, c) = per(&hub.counts(), s.id);
    assert!(ended);
    assert_eq!((c.cut.records, c.unacked.records), (1, 1));
    assert_over(&s);
    assert_eq!(plain.next(&waker()).err(), Some(RemoteError::Gone));
}

/// The Subscribe body as the server builds it, with more to send than fits in
/// one go, gives the thread back every `YIELD_BYTES` and asks to be polled
/// again, so the connection writes what it has and reads ACKs in between. That
/// holds for small records, which the encoder joins, and for large ones. No
/// frame is lost or reordered by it.
#[test]
#[cfg(not(miri))]
fn a_body_with_a_backlog_yields_every_few_pieces() {
    use super::server::{
        CopyData, SubscriptionStream, YIELD_BYTES, frame_bytes, subscribe_encoder,
    };
    use prost::Message;
    use std::{sync::atomic, task};
    use tonic::codegen::Body;
    struct Wakes(atomic::AtomicUsize);
    impl task::Wake for Wakes {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, atomic::Ordering::Relaxed);
        }
    }
    let runtime = super::server::serving_runtime().unwrap();
    let _inside = runtime.enter();
    let max = 32 * 1024;
    for size in [1, 256, 1024, 4096, 20_000] {
        // More than two goes at every size; a frame adds at least 50 bytes.
        let records = 2 * YIELD_BYTES / (size + 50) + 2;
        let limits = RemoteLimits {
            message_bytes: max,
            subscription_records: records,
            ..limits(1)
        };
        let (hub, _inbox) = RemoteHub::accounting(&budget(), limits, None).unwrap();
        let s = sub(&hub, None, records, 2 * 1024 * 1024);
        for seq in 1..=records as u64 {
            item(&hub, seq, 1, &vec![7; size]);
        }
        let (drain, _drained) = tokio::sync::mpsc::channel(1);
        let stream = SubscriptionStream::new(s, drain, Duration::from_secs(600));
        let encoder = subscribe_encoder(max);
        let mut body = std::pin::pin!(CopyData::new(
            tonic::codec::EncodeBody::new_client(encoder, stream, None, Some(max),),
            max
        ));
        let wakes = Arc::new(Wakes(atomic::AtomicUsize::new(0)));
        let waker = Waker::from(wakes.clone());
        let mut cx = task::Context::from_waker(&waker);
        let mut sent = Vec::new();
        let mut yields = 0;
        loop {
            let before = sent.len();
            while let task::Poll::Ready(frame) = body.as_mut().poll_frame(&mut cx) {
                sent.extend_from_slice(&frame.unwrap().unwrap().into_data().unwrap());
            }
            let given = sent.len() - before;
            assert!(given < YIELD_BYTES + frame_bytes(max), "{size}: {given}");
            // Only a yield wakes the task itself; an empty stream waits.
            if wakes.0.swap(0, atomic::Ordering::Relaxed) == 0 {
                break;
            }
            assert!(given >= YIELD_BYTES, "{size}: {given}");
            yields += 1;
        }
        assert!(yields >= 1, "{size}: {} bytes in one go", sent.len());
        let mut sequences = Vec::new();
        let mut rest = &sent[..];
        while let [0, a, b, c, d, tail @ ..] = rest {
            let (frame, tail) = tail.split_at(u32::from_be_bytes([*a, *b, *c, *d]) as usize);
            let frame = super::wire::Frame::decode(frame).unwrap();
            sequences.extend(frame.record.map(|r| r.sequence));
            rest = tail;
        }
        assert!(rest.is_empty());
        assert_eq!(sequences, (1..=records as u64).collect::<Vec<_>>());
    }
}

/// HTTP/2 writes each DATA frame to the socket on its own, so a backlog leaves
/// in whole frames: no piece spills a few hundred bytes into a second one. What
/// is left when nothing more is ready goes at once, and the end of the stream
/// follows all data.
#[test]
#[cfg(not(miri))]
fn a_backlog_leaves_in_whole_http2_frames() {
    use super::server::{CopyData, frame_bytes, subscribe_encoder};
    use super::wire::Frame;
    use prost::Message;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::task::{Context, Poll};
    use tonic::codegen::Body;
    struct Wakes(AtomicUsize);
    impl std::task::Wake for Wakes {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let max = 32 * 1024;
    let whole = frame_bytes(max);
    assert_eq!(whole, 16 * 1024);
    for size in [1, 256, 1024, 4096, 20_000, 30_000] {
        for end in [Ok(()), Err(tonic::Status::internal("end"))] {
            let frame = |i: u64| Frame {
                transfer: i,
                data: vec![i as u8; size],
                ..Frame::default()
            };
            let records = (3 * whole / size + 2) as u64;
            // A backlog, a pause until released, one more record, then the end.
            let mut items: std::collections::VecDeque<_> =
                (1..=records).map(|i| Some(Ok(frame(i)))).collect();
            items.extend([None, Some(Ok(frame(records + 1)))]);
            let failed = end.is_err();
            items.extend(end.err().map(|e| Some(Err(e))));
            let released = Arc::new(AtomicBool::new(false));
            let release = Arc::clone(&released);
            let source = super::marker_wire_tests::PollFn(move |_: &mut Context<'_>| {
                if matches!(items.front(), Some(None)) {
                    if !released.load(Ordering::Relaxed) {
                        return Poll::Pending;
                    }
                    items.pop_front();
                }
                Poll::Ready(items.pop_front().flatten())
            });
            let body = tonic::codec::EncodeBody::new_server(
                subscribe_encoder(max),
                source,
                None,
                Default::default(),
                Some(max),
            );
            let mut body = std::pin::pin!(CopyData::new(body, max));
            let wakes = Arc::new(Wakes(AtomicUsize::new(0)));
            let waker = Waker::from(Arc::clone(&wakes));
            let mut cx = Context::from_waker(&waker);
            // The pieces of each go, and whether the trailers came last.
            let (mut goes, mut trailers) = (vec![Vec::new()], 0);
            loop {
                match body.as_mut().poll_frame(&mut cx) {
                    Poll::Ready(Some(Ok(frame))) => {
                        assert_eq!(trailers, 0, "{size}: data after the trailers");
                        match frame.into_data() {
                            Ok(data) => goes.last_mut().unwrap().push(data),
                            Err(_) => trailers += 1,
                        }
                    }
                    Poll::Ready(None) => break,
                    Poll::Ready(Some(Err(e))) => panic!("{e:?}"),
                    // Only a yield wakes the task itself; without one the
                    // backlog is gone and the source waits.
                    Poll::Pending if wakes.0.swap(0, Ordering::Relaxed) > 0 => {}
                    Poll::Pending => {
                        assert!(!release.swap(true, Ordering::Relaxed), "{size}: stuck");
                        goes.push(Vec::new());
                    }
                }
            }
            assert_eq!(trailers, 1, "{size}, failed {failed}");
            assert!(body.is_end_stream());
            let sent: Vec<u8> = goes.iter().flatten().flat_map(|p| p.to_vec()).collect();
            let mut transfers = Vec::new();
            let mut rest = &sent[..];
            while let [0, a, b, c, d, tail @ ..] = rest {
                let (frame, tail) = tail.split_at(u32::from_be_bytes([*a, *b, *c, *d]) as usize);
                transfers.push(Frame::decode(frame).unwrap().transfer);
                rest = tail;
            }
            assert_eq!(transfers, (1..=records + 1).collect::<Vec<_>>());
            // The record after the pause is alone in the second go.
            assert_eq!(goes.len(), 2, "{size}");
            for pieces in &goes {
                let (last, before) = pieces.split_last().unwrap();
                assert!(before.iter().all(|p| p.len() == whole), "{size}");
                assert!((1..=whole).contains(&last.len()), "{size}");
            }
        }
    }
}

/// Discarding a generation counts its copies like any other end of theirs and
/// gives their window back.
#[test]
fn discarded_generations_are_counted_and_leave_room() {
    let (hub, _inbox, _b) = hub(1);
    let s = sub(&hub, None, 2, 8);
    item(&hub, 1, 1, &[1; 3]);
    item(&hub, 2, 1, &[2; 5]);
    let sent = chunk(&s);
    hub.discard_generations(s.id, sent.generation + 1).unwrap();
    let totals = hub.counts().totals;
    assert_eq!(
        (totals.unacked, totals.cut),
        (v(1, 3), v(1, 5)),
        "{totals:?}"
    );
    // Both the record count and the bytes of the window are free again.
    item(&hub, 3, 1, &[3; 8]);
    assert_eq!(chunk(&s).record.receipt.accepted_seq, 3);
}

/// A generation discarded once the lease has run out: the lease ends the
/// stream and counts every copy, and the discard counts none again.
#[test]
fn discarding_after_the_lease_ran_out_counts_each_copy_once() {
    let (hub, _inbox, _b) = hub(1);
    let age = Duration::from_millis(1);
    let s = hub
        .subscribe(peer(), filter(None, OverflowPolicy::Gap), 4, 64, age, false)
        .unwrap();
    // The first copy is sent if the lease lasts that long; the end counts it
    // on one side or the other.
    item(&hub, 1, 1, &[1; 3]);
    let _ = s.next(&waker());
    item(&hub, 2, 1, &[2; 5]);
    let begun = Instant::now();
    while begun.elapsed() <= age {}
    hub.discard_generations(s.id, u64::MAX).unwrap();
    let counts = hub.counts();
    let t = &counts.totals;
    assert_eq!(
        t.unacked.records + t.cut.records,
        t.offered.records,
        "{t:?}"
    );
    assert_eq!(t.in_queue.records, 0);
    assert!(s.next(&waker()).is_err(), "ended by its lease");
}

/// The server's timer: with nothing to send, `next_due` gives a marker
/// stream's heartbeat time (the same as `heartbeat_at`) and nothing for a
/// plain stream; a call that gives an event leaves it empty.
#[test]
fn next_due_gives_the_heartbeat_time_of_an_idle_marker_stream() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(10));
    let plain = sub(&hub, None, 4, 1024);
    let mut due = Some(Instant::now());
    assert!(
        s.next_due(&waker(), &mut due).unwrap().is_some(),
        "the marker"
    );
    assert_eq!(due, None, "an event, no time");
    assert!(s.next_due(&waker(), &mut due).unwrap().is_none());
    assert_eq!(due, s.heartbeat_at());
    assert!(due.is_some());
    let mut due = Some(Instant::now());
    assert!(plain.next_due(&waker(), &mut due).unwrap().is_none());
    assert_eq!(due, None);
}

/// A marker event holds the boundary only in its wire form (REV-093
/// follow-up ①): 12 bytes per producer, IDs in order — no second copy.
#[test]
fn a_marker_event_holds_the_packed_boundary_only() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 4, Duration::from_secs(5));
    let _ = marker(event(&s));
    take(&hub, 1, false, [u64::MAX, 7]);
    match event(&s) {
        Event::Marker { boundary, .. } => {
            assert_eq!(boundary.len(), P * super::hub::MARKER_ENTRY_BYTES);
            assert_eq!(unpack_boundary(&boundary), vec![u64::MAX, 7]);
        }
        _ => panic!("expected a marker"),
    }
}

/// REV-095 RV-380: a forced end still sends what was waiting — the
/// marker's gap, the marker, the gap after it — before the End. Every transfer number the stream used is then a record sent, a gap
/// frame or a count in the End, and the gap frames match the hub's `gap`.
#[test]
fn a_forced_end_still_reports_its_waiting_gaps_before_the_end() {
    let (hub, _inbox, _b) = marker_hub(2, true);
    let s = marker_sub(&hub, 1, Duration::from_secs(5));
    let _ = marker(event(&s));
    item(&hub, 1, 7, &[1; 8]); // queued
    item(&hub, 2, 7, &[2; 8]); // window full: gap 2
    take(&hub, 1, false, [3, 1]); // waits, closing gap 2
    item(&hub, 3, 7, &[3; 8]); // gap 3, after the marker
    take(&hub, 2, true, [4, 1]); // overflow: forced end
    match event(&s) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (2, 2)),
        _ => panic!("the marker's gap first"),
    }
    assert_eq!(marker(event(&s)).0, 1, "the waiting marker");
    match event(&s) {
        Event::Gap { first, last, .. } => assert_eq!((first, last), (3, 3)),
        _ => panic!("the gap after the marker"),
    }
    let e = end(event(&s));
    assert_eq!(
        (e.cause, e.cut, e.unacked),
        (EndCause::MarkerOverflow, 1, 0)
    );
    assert_over(&s);
    let (_, c) = per(&hub.counts(), s.id);
    assert_eq!(c.gap.records, 2, "the hub's gaps are the frames sent");
    assert_eq!(c.cut.records, e.cut);
}

/// REV-095 RV-382: a stream ended by any forced cause before its initial
/// marker went out still gives the initial marker first (MS-013 §5.6
/// 「구독 가입 fence」), then the gap that was waiting, then the End.
#[test]
fn an_end_before_the_initial_marker_keeps_the_initial_marker_first() {
    for cause in [EndCause::MarkerOverflow, EndCause::Limit, EndCause::Lease] {
        let (hub, _inbox, _b) = marker_hub(2, true);
        let policy = if cause == EndCause::Limit {
            OverflowPolicy::Disconnect
        } else {
            OverflowPolicy::Gap
        };
        let s = hub
            .subscribe(
                peer(),
                filter(None, policy),
                1,
                1024,
                Duration::from_secs(5),
                true,
            )
            .unwrap();
        item(&hub, 1, 7, &[1; 8]); // queued behind the initial marker
        item(&hub, 2, 7, &[2; 8]); // window full: gap 2 (Limit: ends here)
        let mut first = None;
        match cause {
            EndCause::MarkerOverflow => take(&hub, 1, false, [1, 1]),
            EndCause::Lease => {
                let later = Instant::now() + Duration::from_secs(60);
                first = s.next_at(&waker(), later).unwrap();
            }
            _ => {}
        }
        let first = first.unwrap_or_else(|| event(&s));
        assert_eq!(marker(first), (0, true, 0, vec![0, 0]), "{cause:?}");
        match event(&s) {
            Event::Gap { first, last, .. } => assert_eq!((first, last), (2, 2), "{cause:?}"),
            _ => panic!("{cause:?}: the waiting gap"),
        }
        let e = end(event(&s));
        assert_eq!((e.cause, e.cut, e.unacked), (cause, 1, 0));
        assert_over(&s);
    }
}

/// TASK-057 RV-407: every snapshot of the legacy tap's tally, read while a
/// writer keeps counting, is one state: records and bytes agree and no
/// outcome outruns `offered`. Without the sequence lock a reader sees a
/// copy's outcome before its `offered`, or one half of a pair.
#[test]
fn tap_tally_snapshots_are_consistent_while_a_writer_counts() {
    use super::ledger::{Step, TapTally};
    use std::sync::atomic::{AtomicBool, Ordering};
    const BYTES: usize = 7;
    let tally = Arc::new(TapTally::default());
    let done = Arc::new(AtomicBool::new(false));
    let writer = {
        let (tally, done) = (tally.clone(), done.clone());
        std::thread::spawn(move || {
            // The one writer, as the ledger holder is.
            for _ in 0..400_000 {
                tally.count(Step::Enqueued, BYTES);
                tally.count(Step::Acked, BYTES);
                tally.count(Step::Gap, BYTES);
                tally.count(Step::Enqueued, BYTES);
                tally.count(Step::Cut, BYTES);
                tally.count(Step::Enqueued, BYTES);
                tally.count(Step::Unacked, BYTES);
                tally.refused(BYTES);
            }
            done.store(true, Ordering::Release);
        })
    };
    let (mut reads, mut last) = (0u64, 0);
    while !done.load(Ordering::Acquire) {
        let Some(c) = tally.snapshot() else { continue };
        reads += 1;
        for v in [c.offered, c.acked, c.gap, c.cut, c.unacked] {
            assert_eq!(v.bytes, v.records * BYTES as u64, "torn pair {c:?}");
        }
        let outcomes = c.acked.records + c.gap.records + c.cut.records + c.unacked.records;
        assert!(
            outcomes <= c.offered.records,
            "outcome before offered {c:?}"
        );
        assert!(c.offered.records >= last, "went backwards {c:?}");
        last = c.offered.records;
    }
    writer.join().unwrap();
    assert!(reads > 0, "the reader never got a snapshot");
    let c = tally.snapshot().unwrap();
    assert_eq!(c.offered.records, 5 * 400_000);
    assert_eq!(c.cut.records, 2 * 400_000);
}

/// TASK-065 S7: the network and remote threads meet on the ledger for every
/// record, so a small item takes one section for all its copies. Copies of a
/// large one take a section each: a hold stays as long as one copy.
#[test]
fn an_item_takes_one_ledger_section_unless_its_copies_are_large() {
    let (hub, _inbox, _b) = hub(10);
    let sections_of = |channel: u32, payload: &[u8]| {
        let before = hub.shared.published_for_test().publications();
        item(&hub, 1, channel, payload);
        hub.shared.published_for_test().publications() - before
    };
    let sections = |channel| sections_of(channel, &[1; 8]);
    assert_eq!(sections(1), 1, "no subscriber");
    let _a = sub(&hub, Some(1), 4, 1024);
    assert_eq!(sections(1), 1, "one copy");
    assert_eq!(sections(2), 1, "filtered");
    let _b = sub(&hub, None, 4, 1024);
    let _c = sub(&hub, Some(1), 4, 1024);
    assert_eq!(sections(1), 1, "three copies");
    let counts = hub.counts();
    assert_eq!(counts.ring.no_subscriber, v(1, 8));
    assert_eq!(counts.ring.dispatched, v(3, 24));
    assert_eq!(counts.totals.enqueued, v(4, 32));
    assert_eq!(counts.totals.filtered, v(1, 8));
    assert_eq!(counts.totals.offer_pending, v(0, 0));
    assert!(counts.totals.is_conserved());
    // Larger copies, for `_b` (over its window: `too_large`) and three more.
    let half = vec![1; super::hub::ITEM_SECTION / 2];
    let whole = vec![1; super::hub::ITEM_SECTION];
    let _big: Vec<_> = (0..3).map(|_| sub(&hub, Some(3), 4, 1 << 20)).collect();
    assert_eq!(sections_of(3, &half), 2, "four copies, two a section");
    assert_eq!(sections_of(3, &whole), 4, "four copies, one a section");
    let counts = hub.counts();
    assert_eq!(counts.totals.offer_pending, v(0, 0));
    assert!(counts.totals.is_conserved());
}

/// A section holds eight handles: the copies for more subscriptions go on in
/// the next one, and every one of them is made.
#[test]
fn an_item_for_more_subscriptions_than_a_section_holds_reaches_them_all() {
    for (n, sections) in [(8, 1), (9, 2), (16, 2)] {
        let (hub, _inbox, _b) = hub(16);
        let subs: Vec<_> = (0..n).map(|_| sub(&hub, None, 4, 1024)).collect();
        let before = hub.shared.published_for_test().publications();
        assert_eq!(item(&hub, 1, 1, &[7; 8]), n);
        let taken = hub.shared.published_for_test().publications() - before;
        assert_eq!(taken, sections, "{n} subscriptions");
        assert_eq!(hub.counts().totals.enqueued, v(n as u64, 8 * n as u64));
        assert_eq!(hub.counts().totals.not_offered, v(0, 0));
        for s in &subs {
            assert_eq!(chunk(s).data, [7; 8]);
        }
    }
}

/// What may come between two sections of one item, with one copy made and two
/// still owed: a seal, the hub's close, and the end of a stream still owed.
#[test]
fn an_item_interrupted_between_its_sections_counts_each_copy_once() {
    let len = super::hub::ITEM_SECTION as u64;
    let payload = vec![5u8; super::hub::ITEM_SECTION];
    let r = record(1, 1, payload.len());
    let interrupted = |between: Box<dyn FnOnce()>, hub: &RemoteHub| {
        super::hub::BETWEEN_SECTIONS.with(|h| *h.borrow_mut() = Some(between));
        let result = hub.record_item(r, &payload, false, &mut [0u64; 4]);
        super::hub::BETWEEN_SECTIONS.with(|h| assert!(h.borrow().is_none(), "never ran"));
        result
    };
    let three = |hub: &RemoteHub| [(); 3].map(|()| sub(hub, None, 4, 1 << 20));

    // Sealed: the counts are final and the rest of the item is refused.
    let (sealed, _inbox, _b) = hub(4);
    let _subs = three(&sealed);
    let copied = v(1, len);
    let seal = {
        let hub = sealed.clone();
        Box::new(move || assert!(hub.try_seal(copied)))
    };
    assert_eq!(interrupted(seal, &sealed), Err(RemoteError::Gone));
    let counts = sealed.counts();
    assert_final(&counts, copied);
    assert_eq!(counts.totals.targeted, v(3, 3 * len));
    assert_eq!(counts.totals.cut, v(1, len));
    assert_eq!(counts.totals.not_offered, v(2, 2 * len));

    // Closed: every stream ended, so the owed copies are never offered.
    let (closed, _inbox, _b) = hub(4);
    let _subs = three(&closed);
    let close = {
        let hub = closed.clone();
        Box::new(move || assert!(hub.try_close()))
    };
    assert_eq!(interrupted(close, &closed), Ok(()));
    let counts = closed.counts();
    assert_eq!(counts.totals.cut, v(1, len));
    assert_eq!(counts.totals.not_offered, v(2, 2 * len));
    assert_eq!(counts.totals.offer_pending, v(0, 0));
    assert!(counts.totals.is_conserved());

    // One owed stream ends, closed or dropped: the others get their copies.
    for dropped in [false, true] {
        let (hub, _inbox, _b) = hub(4);
        let [first, second, third] = three(&hub);
        let end: Box<dyn FnOnce()> = if dropped {
            Box::new(move || drop(second))
        } else {
            Box::new(move || second.close())
        };
        assert_eq!(interrupted(end, &hub), Ok(()));
        let counts = hub.counts();
        assert_eq!(counts.totals.enqueued, v(2, 2 * len));
        assert_eq!(counts.totals.not_offered, v(1, len));
        assert_eq!(counts.totals.offer_pending, v(0, 0));
        assert!(counts.totals.is_conserved());
        for s in [first, third] {
            assert_eq!(chunk(&s).data.len(), MAX_CHUNK_BYTES.min(payload.len()));
        }
    }
}

/// TASK-065 S7: acknowledgements settle up to `ACK_SECTION` at a time, so a
/// long batch neither locks once per item nor holds the ledger throughout.
#[test]
fn a_batch_of_acks_takes_one_ledger_section_per_part() {
    let b = budget();
    let limits = RemoteLimits {
        subscription_records: 256,
        ..limits(1)
    };
    let (hub, _inbox) = RemoteHub::accounting(&b, limits, None).unwrap();
    let s = sub(&hub, None, 256, 4096);
    let n = 2 * super::hub::ACK_SECTION + 2;
    let mut acks: Vec<Ack> = (1..=n as u64)
        .map(|seq| {
            item(&hub, seq, 1, &[1; 8]);
            let c = chunk(&s);
            Ack {
                subscription: c.subscription,
                transfer: c.transfer,
                generation: c.generation,
                receipt: c.record.receipt,
            }
        })
        .collect();
    // The last one was acknowledged already: the batch fails there.
    hub.ack_batch(vec![acks[n - 1]], peer()).unwrap();
    let before = hub.shared.published_for_test().publications();
    assert_eq!(hub.ack_batch(acks.clone(), peer()), Err(RemoteError::Gone));
    assert_eq!(hub.shared.published_for_test().publications() - before, 3);
    let counts = hub.counts();
    assert_eq!(counts.totals.acked.records, n as u64);
    assert_eq!(counts.totals.ack_pending, v(0, 0));
    // A failure in the first part leaves the later parts alone.
    for seq in 1..=n as u64 {
        item(&hub, n as u64 + seq, 1, &[1; 8]);
        let c = chunk(&s);
        acks[seq as usize - 1].transfer = c.transfer;
        acks[seq as usize - 1].receipt = c.record.receipt;
    }
    acks[1].transfer = 1;
    assert_eq!(hub.ack_batch(acks, peer()), Err(RemoteError::Gone));
    let counts = hub.counts();
    assert_eq!(counts.totals.acked.records, n as u64 + 1);
    assert_eq!(counts.totals.ack_pending.records, n as u64 - 1);
    assert!(counts.totals.is_conserved());
}

/// RV-304 for the whole item: a stream whose last outside handle goes while
/// its copy is made ends after the ledger is free (its destructor takes it).
#[test]
fn streams_dropped_during_items_end_without_deadlock() {
    let (hub, _inbox, _b) = hub(2);
    let (done, finished) = std::sync::mpsc::channel();
    let streams = {
        let hub = hub.clone();
        std::thread::spawn(move || {
            for _ in 0..300 {
                let s = sub(&hub, None, 4, 1024);
                std::thread::yield_now();
                drop(s);
            }
        })
    };
    let items = {
        let hub = hub.clone();
        std::thread::spawn(move || {
            let mut seq = 0;
            while !streams.is_finished() || seq < 300 {
                seq += 1;
                item(&hub, seq, 1, &[1; 8]);
            }
            streams.join().unwrap();
            done.send(seq).unwrap();
        })
    };
    // A timeout here is a destructor waiting for the ledger its thread holds.
    let seq = finished.recv_timeout(Duration::from_secs(60)).unwrap();
    items.join().unwrap();
    let counts = hub.counts();
    assert_eq!(
        counts.ring.dispatched.records + counts.ring.no_subscriber.records,
        seq
    );
    assert_eq!(counts.totals.offer_pending, v(0, 0));
    assert_eq!(counts.totals.in_queue, v(0, 0));
    assert!(counts.totals.is_conserved());
}
