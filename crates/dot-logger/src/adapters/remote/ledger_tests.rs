//! Network output accounting in the hub (MS-013 §5.4, TASK-050 S2).
#![allow(clippy::unwrap_used)]
use super::hub::{Event, Subscription};
use super::ledger::{Copies, Snapshot};
use super::*;
use crate::routing::Volume;
use crate::{capture::*, config::*, platform::*, query::QueryBudget};
use std::{net::SocketAddr, sync::Arc, task::Waker, time::Duration};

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
    let (hub, inbox) = RemoteHub::accounting(&b, limits(subscriptions)).unwrap();
    (hub, inbox, b)
}
fn sub(hub: &RemoteHub, channel: Option<u32>, records: usize, bytes: usize) -> Arc<Subscription> {
    hub.subscribe(
        peer(),
        filter(channel, OverflowPolicy::Gap),
        records,
        bytes,
        Duration::from_secs(5),
    )
    .unwrap()
}
/// One whole ring item: start, offer every owed copy, end.
fn item(hub: &RemoteHub, seq: u64, channel: u32, payload: &[u8]) -> usize {
    let r = record(seq, channel, payload.len());
    let mut owed = [0u64; 8];
    let n = hub.begin_item(&r, false, &mut owed).unwrap();
    for &id in &owed[..n] {
        hub.offer_item(id, r, payload, false).unwrap();
    }
    hub.end_item().unwrap();
    n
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
                Duration::from_secs(1)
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
            Duration::from_millis(20),
        )
        .unwrap();
    item(&hub, 1, 7, &[1; 2]);
    item(&hub, 2, 7, &[2; 3]);
    let _ = chunk(&a);
    std::thread::sleep(Duration::from_millis(40));
    assert!(a.next(&waker()).is_err());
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
            Duration::from_secs(1)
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
    let (counted, _inbox) = RemoteHub::accounting(&b, limits(4)).unwrap();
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
#[test]
#[cfg_attr(miri, ignore)]
fn a_consistent_read_matches_the_totals_to_the_streams() {
    let (hub, _inbox, _b) = hub(4);
    let subs: Vec<_> = (0..2).map(|_| sub(&hub, None, 1, 1 << 20)).collect();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut snapshot = Snapshot::with_capacity(4);
    let (consistent, allocations) = std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut seq = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                seq += 1;
                item(&hub, seq, 7, &[1; 8]);
            }
        });
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut consistent = 0;
            let mut allocations = 0;
            for _ in 0..2_000 {
                let (ok, n) = crate::test_alloc::allocations(|| hub.counts_into(&mut snapshot));
                allocations += n;
                if !ok {
                    continue;
                }
                consistent += 1;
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
            (consistent, allocations)
        }));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        match result {
            Ok(r) => r,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    });
    assert!(consistent > 0, "no consistent read in 2,000 attempts");
    assert_eq!(allocations, 0);
    drop(subs);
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
