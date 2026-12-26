//! Finished small records go back to the dispatcher (`TargetConsumer::release`)
//! and their memory is used again without mixing two records' contents.
#![allow(clippy::unwrap_used)]
use super::observer_tests::{meta, plan};
use super::*;
use crate::capture::{CaptureOwner, ChannelConfig, Importance, Level, Producer};
use crate::completion::{Boundaries, CompletionConfig, TargetContract};
use crate::control::config_update::{ChannelPatch, ConfigPatch, ConfigUpdateError, ConfigUpdates};
use std::time::Duration;

/// Routing of channel 7 to `targets` outputs.
fn routing(targets: u32, shared_records: usize) -> RoutingConfig {
    let ids: Vec<u32> = (10..10 + targets).collect();
    RoutingConfig {
        targets: ids
            .iter()
            .map(|&id| TargetConfig {
                id,
                required: true,
                queue_slots: 16,
                pending_slots: 0,
                retained_bytes: 1024,
                max_attempts: 1,
                max_age: Duration::from_secs(60),
            })
            .collect(),
        routes: vec![Route {
            channel_id: 7,
            targets: ids,
            observe: None,
        }],
        shared_records,
        small_copy_bytes: 128,
        schedule: Schedule {
            record_quantum: 8,
            byte_quantum: 256,
            records_per_turn: 8,
            bytes_per_turn: 256,
            retries_per_target: 2,
            reclaim_slots_per_producer: 2,
        },
        observer: None,
    }
}
/// Run `test` with one writer and `targets` outputs that all take channel 7.
fn with_outputs(
    targets: u32,
    shared_records: usize,
    test: impl for<'s, 't, 'o> FnOnce(
        &mut Producer<'o>,
        &mut Dispatcher<'s, 'o>,
        &mut [TargetConsumer<'t, 'o>],
    ),
) {
    let plan = plan();
    let config = routing(targets, shared_records);
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|mut scope| {
        let (mut producer, input) = scope.next().unwrap();
        let mut router = Router::new(&plan, vec![input], config).unwrap();
        router.scope(|mut dispatcher, mut outputs| {
            test(&mut producer, &mut dispatcher, &mut outputs);
        });
    });
}
/// Record each payload and dispatch them in one turn; returns live records.
fn send(producer: &mut Producer<'_>, d: &mut Dispatcher<'_, '_>, payloads: &[&[u8]]) -> usize {
    for payload in payloads {
        producer.try_record_small(meta(7), payload).unwrap();
    }
    let report = d.turn(Instant::now(), &mut [None; 32]).unwrap();
    assert_eq!((report.records, report.fault), (payloads.len(), None));
    d.snapshot().live_records
}
fn take<'o>(output: &mut TargetConsumer<'_, 'o>) -> Vec<Delivery<'o>> {
    std::iter::from_fn(|| output.try_next(Instant::now()).map(Result::unwrap)).collect()
}
fn contents(batch: &[Delivery<'_>]) -> Vec<(u64, Vec<u8>)> {
    batch
        .iter()
        .map(|d| (d.record().receipt.accepted_seq, d.payload().to_vec()))
        .collect()
}

#[test]
fn a_returned_record_keeps_its_permit_until_its_memory_is_used_again_or_freed() {
    with_outputs(1, 8, |producer, d, outputs| {
        send(producer, d, &[&[1; 4], &[2; 4]]);
        let mut batch = take(&mut outputs[0]);
        let mut memory: Vec<_> = batch.iter().map(|d| d.payload().as_ptr()).collect();
        outputs[0].release(&mut batch);
        assert!(batch.is_empty());
        assert_eq!(outputs[0].snapshot().retained_records, 0);
        assert_eq!(d.snapshot().live_records, 2, "counted while handed back");

        // Same size: the same memory with the new records in it.
        assert_eq!(send(producer, d, &[&[3; 4], &[4; 4]]), 2);
        let mut batch = take(&mut outputs[0]);
        assert_eq!(contents(&batch), [(3, vec![3; 4]), (4, vec![4; 4])]);
        let mut again: Vec<_> = batch.iter().map(|d| d.payload().as_ptr()).collect();
        memory.sort_unstable();
        again.sort_unstable();
        assert_eq!(again, memory);

        // Another size frees the one it looked at and leaves the rest.
        outputs[0].release(&mut batch);
        assert_eq!(send(producer, d, &[&[5; 6]]), 2);
        let mut batch = take(&mut outputs[0]);
        assert_eq!(contents(&batch), [(5, vec![5; 6])]);
        outputs[0].release(&mut batch);
        assert_eq!(send(producer, d, &[&[6; 4]]), 2);
        drop(take(&mut outputs[0]));
        // A shorter record does not fit a longer one's memory either: that one
        // is freed, not kept beside it.
        assert_eq!(send(producer, d, &[&[6; 3]]), 1);
        let mut batch = take(&mut outputs[0]);
        assert_eq!(contents(&batch), [(7, vec![6; 3])]);
        outputs[0].release(&mut batch);
        assert_eq!(d.drain_state().live, 0);
    });
}

/// Records often come in groups with turns between them that find none. Their
/// memory must wait for the next group instead of being freed and allocated
/// again each time.
#[test]
fn turns_without_records_keep_the_returned_memory() {
    with_outputs(1, 8, |producer, d, outputs| {
        send(producer, d, &[&[1; 4], &[2; 4]]);
        let mut batch = take(&mut outputs[0]);
        let mut memory: Vec<_> = batch.iter().map(|d| d.payload().as_ptr()).collect();
        memory.sort_unstable();
        for group in 0..3 {
            outputs[0].release(&mut batch);
            for _ in 0..3 {
                assert_eq!(send(producer, d, &[]), 2, "group {group}");
            }
            assert_eq!(send(producer, d, &[&[3; 4], &[4; 4]]), 2);
            batch = take(&mut outputs[0]);
            let mut again: Vec<_> = batch.iter().map(|d| d.payload().as_ptr()).collect();
            again.sort_unstable();
            assert_eq!(again, memory, "group {group}");
        }
        drop(batch);
        assert_eq!(d.drain_state().live, 0);
    });
}

#[test]
fn returned_records_never_hold_the_shared_limits_against_new_ones() {
    // Four records at most; two of them stay with the output.
    with_outputs(1, 4, |producer, d, outputs| {
        for size in [1, 6, 3, 16, 2_usize] {
            send(producer, d, &[&[9; 5], &[9; 5]]);
            let held = take(&mut outputs[0]);
            let payload = vec![size as u8; size];
            for _ in 0..3 {
                assert_eq!(send(producer, d, &[&payload, &payload]), 4);
                let mut batch = take(&mut outputs[0]);
                assert_eq!(batch.len(), 2);
                assert!(batch.iter().all(|d| d.payload() == payload));
                outputs[0].release(&mut batch);
            }
            drop(held);
            assert_eq!(d.drain_state().live, 0);
        }
    });
    // 128 bytes of copies at most: 112 stay with the output and 16 are handed
    // back in two records, which must both go for one of 12 bytes.
    with_outputs(1, 64, |producer, d, outputs| {
        send(producer, d, &[[1; 16].as_slice(); 7]);
        let held = take(&mut outputs[0]);
        send(producer, d, &[[2; 8].as_slice(); 2]);
        let mut batch = take(&mut outputs[0]);
        outputs[0].release(&mut batch);
        assert_eq!(send(producer, d, &[&[3; 12]]), 8);
        assert_eq!(held.len(), 7);
    });
}

#[test]
fn a_full_list_frees_the_rest_at_once() {
    assert_eq!(
        [0, 1, 2, 2047, 2048, 1 << 20].map(Returned::capacity),
        [0, 0, 1, 1023, 1024, 1024]
    );
    for (shared, kept) in [(8, 4), (6, 3), (4, 2)] {
        with_outputs(1, shared, |producer, d, outputs| {
            let payloads = vec![[1; 4].as_slice(); shared];
            assert_eq!(send(producer, d, &payloads), shared);
            let mut batch = take(&mut outputs[0]);
            outputs[0].release(&mut batch);
            assert_eq!(d.snapshot().live_records, kept);
        });
    }
}

/// The dispatcher and an output on their own threads, as the logger runs them:
/// every record arrives once, in order and with its own bytes, while its
/// memory goes round, and nothing is left at the end.
#[test]
fn records_go_round_between_two_threads_unmixed() {
    const RECORDS: u64 = if cfg!(miri) { 60 } else { 20_000 };
    let payload = |seq: u64| vec![seq as u8; 1 + (seq / 7 % 3) as usize * 4];
    with_outputs(1, 8, |producer, d, outputs| {
        std::thread::scope(|threads| {
            let output = &mut outputs[0];
            let reader = threads.spawn(move || {
                let mut seen = 0;
                while seen < RECORDS {
                    let mut batch = take(output);
                    for delivery in &batch {
                        seen += 1;
                        assert_eq!(delivery.record().receipt.accepted_seq, seen);
                        assert_eq!(delivery.payload(), payload(seen));
                    }
                    output.release(&mut batch);
                    std::thread::yield_now();
                }
            });
            let mut sent = 0;
            while !reader.is_finished() {
                // A full input just takes the record on a later round.
                if sent < RECORDS
                    && producer
                        .try_record_small(meta(7), &payload(sent + 1))
                        .is_ok()
                {
                    sent += 1;
                }
                let report = d.turn(Instant::now(), &mut [None; 32]).unwrap();
                assert_eq!(report.fault, None);
            }
            reader.join().unwrap();
        });
        assert_eq!(d.drain_state().live, 0);
    });
}

#[test]
fn a_record_another_output_still_holds_is_never_written_over() {
    with_outputs(2, 8, |producer, d, outputs| {
        send(producer, d, &[&[1; 4]]);
        let slow = take(&mut outputs[1]);
        let mut fast = take(&mut outputs[0]);
        outputs[0].release(&mut fast);
        send(producer, d, &[&[2; 4]]);
        assert_eq!(contents(&slow), [(1, vec![1; 4])]);
        assert_eq!(contents(&take(&mut outputs[0])), [(2, vec![2; 4])]);
        assert_eq!(contents(&take(&mut outputs[1])), [(2, vec![2; 4])]);
    });
}

/// Like `with_outputs`, with configuration updates enabled.
fn with_updates(
    targets: u32,
    test: impl for<'s, 't, 'o> FnOnce(
        ConfigUpdates<'o>,
        &mut Producer<'o>,
        &mut Dispatcher<'s, 'o>,
        &mut [TargetConsumer<'t, 'o>],
    ),
) {
    let plan = plan();
    let config = routing(targets, 8);
    let tracking = CompletionConfig {
        history_retention: Duration::from_secs(60),
        window_records: 32,
        max_queries: 1,
        page_items: 1,
        feedback_events: 32,
        updates_per_turn: 32,
        reconcile_per_turn: 4,
        targets: (10..10 + targets)
            .map(|id| TargetContract {
                id,
                required: true,
                supported: Boundaries::FILE,
                completion: Boundary::Enqueued,
            })
            .collect(),
    };
    let channels = [ChannelConfig::new(7, 99, 1)];
    let mut owner = CaptureOwner::new_tracked(&plan, 42, 1, &channels, &config, tracking).unwrap();
    owner.enable_config_updates(&config).unwrap();
    owner.scope(|mut scope| {
        let updates = scope.config_updates().unwrap();
        let (mut producer, input) = scope.next().unwrap();
        let mut router = Router::new(&plan, vec![input], config).unwrap();
        router.scope(|mut d, mut outputs| {
            test(updates, &mut producer, &mut d, &mut outputs);
        });
    });
}
fn level(minimum_level: Level) -> ConfigPatch {
    ConfigPatch {
        channels: vec![ChannelPatch {
            channel_id: 7,
            minimum_level,
            sample_every: 1,
        }],
        ..ConfigPatch::default()
    }
}

/// A handed-back record holds the guard of its configuration revision. It must
/// give it up for the new record's revision when it is used again, and must
/// not keep it while only raw records come in: a further change waits for it.
#[test]
fn a_returned_record_never_keeps_an_old_configuration_alive() {
    for raw in [false, true] {
        with_updates(1, |updates, producer, d, outputs| {
            let output = &mut outputs[0];
            send(producer, d, &[&[1; 4], &[1; 4]]);
            let mut batch = take(output);
            output.release(&mut batch);
            assert_eq!(updates.apply_config(1, &level(Level::Debug)), Ok(2));
            producer.apply_pending_config();
            // Both spares go to, or are passed by, records of revision 2,
            // which the output keeps.
            let mut held = Vec::new();
            for _ in 0..2 {
                if raw {
                    let loan = producer.try_acquire(64, Importance::Normal).unwrap();
                    producer.try_record_raw(meta(7), loan).unwrap();
                    d.turn(Instant::now(), &mut [None; 32]).unwrap();
                } else {
                    send(producer, d, &[&[2; 4]]);
                }
                held.extend(take(output));
            }
            assert_eq!(
                updates.apply_config(2, &level(Level::Trace)),
                Ok(3),
                "raw {raw}"
            );
            // The held records do guard their own revision.
            producer.apply_pending_config();
            assert_eq!(
                updates.apply_config(3, &level(Level::Debug)),
                Err(ConfigUpdateError::RevisionBusy)
            );
            held.clear();
            assert_eq!(
                updates.apply_config(3, &level(Level::Debug)),
                Ok(4),
                "raw {raw}"
            );
        });
    }
}

/// Kept memory of the old revision, in the dispatcher's list and in the one
/// still to be taken, lets go of that revision in a turn without records.
#[test]
fn a_turn_without_records_releases_the_old_configuration_and_keeps_the_memory() {
    with_updates(1, |updates, producer, d, outputs| {
        let output = &mut outputs[0];
        send(producer, d, &[&[1; 4], &[1; 4], &[1; 4]]);
        let mut batch = take(output);
        let mut late = batch.split_off(2);
        output.release(&mut batch);
        send(producer, d, &[]);
        output.release(&mut late);
        assert_eq!(
            (d.spares.len(), d.returned.try_lock().unwrap().len()),
            (2, 1)
        );
        assert_eq!(updates.apply_config(1, &level(Level::Debug)), Ok(2));
        producer.apply_pending_config();
        assert_eq!(
            updates.apply_config(2, &level(Level::Trace)),
            Err(ConfigUpdateError::RevisionBusy)
        );
        assert_eq!(send(producer, d, &[]), 3);
        assert_eq!(updates.apply_config(2, &level(Level::Trace)), Ok(3));
    });
}

/// Every output hands back the same record. The handles must not keep each
/// other, and with them the old revision, alive; an output that still reads
/// the record does.
#[test]
fn a_record_two_outputs_returned_releases_the_old_configuration() {
    for turn_between in [false, true] {
        with_updates(2, |updates, producer, d, outputs| {
            send(producer, d, &[&[1; 4]]);
            let mut first = take(&mut outputs[0]);
            let mut second = take(&mut outputs[1]);
            assert_eq!(updates.apply_config(1, &level(Level::Debug)), Ok(2));
            producer.apply_pending_config();
            outputs[0].release(&mut first);
            if turn_between {
                send(producer, d, &[]);
                assert_eq!(second[0].payload(), [1; 4]);
                assert_eq!(
                    updates.apply_config(2, &level(Level::Trace)),
                    Err(ConfigUpdateError::RevisionBusy)
                );
            }
            outputs[1].release(&mut second);
            send(producer, d, &[]);
            assert_eq!(
                updates.apply_config(2, &level(Level::Trace)),
                Ok(3),
                "turn between {turn_between}"
            );
        });
    }
    // The change comes when one handle is already in the dispatcher's list.
    with_updates(2, |updates, producer, d, outputs| {
        send(producer, d, &[&[1; 4]]);
        let mut first = take(&mut outputs[0]);
        let mut second = take(&mut outputs[1]);
        outputs[0].release(&mut first);
        send(producer, d, &[]);
        outputs[1].release(&mut second);
        assert_eq!(updates.apply_config(1, &level(Level::Debug)), Ok(2));
        producer.apply_pending_config();
        send(producer, d, &[]);
        assert_eq!(updates.apply_config(2, &level(Level::Trace)), Ok(3));
    });
}

/// A record can still arrive with the revision whose guard its new memory
/// gave up: then it needs that guard again.
#[test]
fn memory_without_a_guard_takes_one_for_a_record_of_the_same_revision() {
    with_updates(1, |updates, producer, d, outputs| {
        let output = &mut outputs[0];
        send(producer, d, &[&[1; 4]]);
        let mut batch = take(output);
        output.release(&mut batch);
        send(producer, d, &[]);
        Arc::get_mut(&mut d.spares[0]).unwrap()._plan = None;
        send(producer, d, &[&[2; 4]]);
        let held = take(output);
        assert_eq!(updates.apply_config(1, &level(Level::Debug)), Ok(2));
        producer.apply_pending_config();
        assert_eq!(
            updates.apply_config(2, &level(Level::Trace)),
            Err(ConfigUpdateError::RevisionBusy)
        );
        drop(held);
        assert_eq!(updates.apply_config(2, &level(Level::Trace)), Ok(3));
    });
}

/// An output that finds the list taken frees its records itself, and a list
/// whose holder panicked still empties, or a shutdown would never finish.
#[test]
fn a_busy_or_poisoned_list_loses_nothing() {
    with_outputs(1, 8, |producer, d, outputs| {
        send(producer, d, &[&[1; 4]]);
        let mut batch = take(&mut outputs[0]);
        let busy = d.returned.try_lock().unwrap();
        outputs[0].release(&mut batch);
        assert_eq!(
            (batch.len(), d.ledger.records.load(Ordering::Acquire)),
            (0, 0)
        );
        drop(busy);

        send(producer, d, &[&[2; 4]]);
        let mut batch = take(&mut outputs[0]);
        outputs[0].release(&mut batch);
        let list = d.returned;
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = list.0.lock().unwrap();
            panic!("the list's holder");
        }));
        assert!(poisoned.is_err() && list.0.is_poisoned());
        assert_eq!(d.drain_state().live, 0);
    });
}
