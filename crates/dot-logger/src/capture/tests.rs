//! Boundary tests requiring otherwise unreachable counter states.

#![allow(clippy::unwrap_used)]

use super::*;

fn metadata() -> RecordMetadata {
    RecordMetadata {
        channel_id: 1,
        schema_id: 2,
        schema_version: 1,
        mono_ns: 0,
        real_ns: 0,
        source_time: None,
        level: Level::Info,
        importance: None,
    }
}

fn entry() -> (Entry, Endpoint) {
    let (record_write, record_read) = rtrb::RingBuffer::new(1);
    let (byte_write, byte_read) = rtrb::RingBuffer::new(1);
    let endpoint = Endpoint {
        write: WriteState {
            records: record_write,
            bytes: byte_write,
            sequence: 0,
            normal_accepted: 0,
            small_accepted: 0,
            raw_cursor: 0,
            sampling: vec![0].into_boxed_slice(),
        },
        read: ReadState {
            records: record_read,
            bytes: byte_read,
            normal_consumed: 0,
            small_consumed: 0,
            reclaim_cursor: 0,
            last_sequence: 0,
        },
    };
    let entry = Entry {
        consumed: Consumed {
            normal: AtomicUsize::new(0),
            small: AtomicUsize::new(0),
        },
        slot_bytes: 1,
        small_slots: 1,
        normal_limit: 1,
        raw: None,
    };
    (entry, endpoint)
}

fn owner((entry, endpoint): (Entry, Endpoint)) -> CaptureOwner {
    CaptureOwner {
        endpoints: vec![endpoint].into_boxed_slice(),
        core: CaptureCore {
            entries: vec![entry].into_boxed_slice(),
            channels: vec![ChannelConfig::new(1, 2, 1)].into_boxed_slice(),
            closing: AtomicBool::new(false),
            session_id: 3,
            revision: 4,
            input_reserved_bytes: 0,
            raw_reserved_bytes: 0,
            control_reserved_bytes: 0,
            follow: None,
            telemetry: None,
            telemetry_epoch: 0,
            loss: None,
            updates: None,
            wall: clock::WallClock::new(),
            memory: crate::config::MemoryBudget {
                total_bytes: 0,
                input_bytes: 0,
                raw_bytes: 0,
                output_bytes: 0,
                external_bytes: 0,
                control_bytes: 0,
                worker_bytes: 0,
            },
        },
    }
}

#[test]
fn sequence_exhaustion_rejects_without_reusing_identity_or_publishing_bytes() {
    let mut entry = entry();
    entry.1.write.sequence = u64::MAX - 1;
    let mut owner = owner(entry);
    owner.scope(|mut scope| {
        let (mut producer, mut consumer) = scope.next().unwrap();
        let RecordOutcome::Accepted(receipt) = producer.try_record_small(metadata(), b"a").unwrap()
        else {
            panic!("unexpected skip")
        };
        assert_eq!(receipt.accepted_seq, u64::MAX);
        assert_eq!(
            consumer.try_read(&mut [0]).unwrap().unwrap().receipt,
            receipt
        );
        assert_eq!(
            producer.try_record_small(metadata(), b"b"),
            Err(CaptureError::SequenceExhausted)
        );
        assert!(consumer.try_read(&mut [0]).unwrap().is_none());
    });
}

#[test]
fn normal_quota_remains_correct_across_wrapping_occupancy_counters() {
    let mut entry = entry();
    entry.1.write.normal_accepted = usize::MAX - 1;
    entry.1.write.small_accepted = usize::MAX - 1;
    entry.1.read.normal_consumed = usize::MAX - 1;
    entry.1.read.small_consumed = usize::MAX - 1;
    for consumed in [&entry.0.consumed.normal, &entry.0.consumed.small] {
        consumed.store(usize::MAX - 1, Ordering::Release);
    }
    let mut owner = owner(entry);
    owner.scope(|mut scope| {
        let (mut producer, mut consumer) = scope.next().unwrap();
        for expected in 1..=4 {
            producer.try_record_small(metadata(), b"x").unwrap();
            assert_eq!(
                producer.try_record_small(metadata(), b"y"),
                Err(CaptureError::Capacity)
            );
            assert_eq!(
                consumer
                    .try_read(&mut [0])
                    .unwrap()
                    .unwrap()
                    .receipt
                    .accepted_seq,
                expected
            );
        }
    });
}

#[test]
fn pre_submit_failures_after_closing_do_not_change_loss_watermarks() {
    let mut owner = owner(entry());
    owner.core.loss = Some(crate::loss::Bank::new(3, 1, vec![1], vec![10]).into());
    owner
        .core
        .loss_before_submit(0, Some(1), crate::loss::Cause::Encode)
        .unwrap();
    let bank = owner.core.loss.as_ref().unwrap();
    let before: Vec<_> = bank
        .sample(10, 1, 0, 0, crate::loss::Coverage::Observed)
        .counts;
    owner.core.control().close();
    for cause in [crate::loss::Cause::Encode, crate::loss::Cause::InvalidInput] {
        assert_eq!(
            owner.core.loss_before_submit(0, Some(1), cause),
            Err(CaptureError::Closing)
        );
    }
    assert_eq!(
        bank.sample(10, 2, 0, 0, crate::loss::Coverage::Observed)
            .counts,
        before
    );
}

/// A full pool is counted with where its slots are; any other refusal only
/// as "other". Counters are process-wide, so the checks are lower bounds on
/// differences.
#[cfg(feature = "profiling")]
#[test]
fn acquire_refusals_are_counted_by_cause_with_the_slot_states() {
    use crate::profiling::{Counter, count};
    let quota = crate::config::PoolQuota {
        slots: 2,
        slot_bytes: 8,
        important_slots: 0,
    };
    let pool = RawPool::new(&quota);
    let mut cursor = 0;
    let first = pool.acquire(1, Importance::Normal, &mut cursor).unwrap();
    let second = pool.acquire(1, Importance::Normal, &mut cursor).unwrap();
    let counters = [
        Counter::AcquireRefusedPool,
        Counter::AcquireRefusedOther,
        Counter::AcquireRefusedLoaned,
    ];
    let before = counters.map(count);
    let full = pool
        .acquire(1, Importance::Normal, &mut cursor)
        .unwrap_err();
    assert_eq!(full, CaptureError::Capacity);
    count_acquire_refusal(&pool, full);
    count_acquire_refusal(&pool, CaptureError::TooLarge);
    let after = counters.map(count);
    assert!(after[0] > before[0], "the full pool is counted");
    assert!(after[1] > before[1], "another cause is counted apart");
    assert!(
        after[2] >= before[2] + 2,
        "both loans are counted in their state"
    );
    drop((first, second));
}

/// One writer of 8 small and 2 raw slots whose records are followed by number.
fn numbered(test: impl FnOnce(&CaptureCore, &mut WriteState, &mut ReadState)) {
    use crate::routing::{RoutingConfig, Schedule, observer_tests::plan};
    let mut owner = CaptureOwner::new(&plan(), 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    let before = owner.control_reserved_bytes();
    owner.enable_numbers(vec![10]).unwrap();
    let expected = Progress::required(1).unwrap() + crate::loss::Bank::required(1, 1, 1).unwrap();
    assert_eq!(owner.control_reserved_bytes() - before, expected);
    assert!(owner.completion().is_none() && owner.loss_tracking().is_some());
    let routing = RoutingConfig {
        targets: vec![],
        routes: vec![],
        shared_records: 1,
        small_copy_bytes: 1,
        schedule: Schedule {
            record_quantum: 1,
            byte_quantum: 1,
            records_per_turn: 1,
            bytes_per_turn: 1,
            retries_per_target: 1,
            reclaim_slots_per_producer: 1,
        },
        observer: None,
    };
    owner.enable_config_updates(&routing).unwrap();
    let (core, mut writes, mut reads) = owner.into_parts();
    test(&core, &mut writes[0], &mut reads[0]);
}

/// By number, only the rings bound admission: a refused record takes no number
/// and nothing answers `CompletionCapacity`.
#[test]
fn a_numbered_record_is_accepted_until_the_ring_is_full() {
    use crate::routing::observer_tests::meta;
    numbered(|core, write, read| {
        let numbers = core.numbers().unwrap();
        let count = || {
            let mut out = [crate::progress::Counts::default()];
            numbers.read(&mut out);
            out[0]
        };
        let accepted = || count().accepted;
        let mut producer = core.producer(0, write);
        for n in 1..=8 {
            producer.try_record_small(meta(7), &[1; 4]).unwrap();
            assert_eq!(accepted(), n);
        }
        assert_eq!(
            producer.try_record_small(meta(7), &[1; 4]),
            Err(CaptureError::Capacity)
        );
        assert_eq!(accepted(), 8);
        let loan = producer.try_acquire(64, Importance::Normal).unwrap();
        producer.try_record_raw(meta(7), loan).unwrap();
        assert_eq!((accepted(), numbers.active_calls()), (9, 0));
        // A freed ring slot is room again, whatever has ended by then.
        let mut consumer = core.consumer(0, read);
        consumer.try_read(&mut [0; 16]).unwrap().unwrap();
        producer.try_record_small(meta(7), &[1; 4]).unwrap();
        assert_eq!(accepted(), 10);
        assert_eq!(count().pending(), 10);
    });
}

/// By number, a replaced configuration ends when its records left the ring; the
/// ledger is not asked. Here the generic consumer empties the ring at once. The
/// thread that writes the file must count a record as ended before it does.
#[test]
fn a_numbered_configuration_change_waits_for_the_ring_only() {
    use crate::control::config_update::{ChannelPatch, ConfigPatch, ConfigUpdateError};
    use crate::routing::observer_tests::meta;
    let patch = |minimum_level| ConfigPatch {
        channels: vec![ChannelPatch {
            channel_id: 7,
            minimum_level,
            sample_every: 1,
        }],
        ..ConfigPatch::default()
    };
    numbered(|core, write, read| {
        let updates = core.config_updates().unwrap();
        let mut producer = core.producer(0, write);
        producer.try_record_small(meta(7), &[1; 4]).unwrap();
        assert_eq!(updates.apply_config(1, &patch(Level::Debug)), Ok(2));
        producer.apply_pending_config();
        assert_eq!(
            updates.apply_config(2, &patch(Level::Trace)),
            Err(ConfigUpdateError::RevisionBusy)
        );
        core.consumer(0, read)
            .try_read(&mut [0; 16])
            .unwrap()
            .unwrap();
        assert_eq!(updates.apply_config(2, &patch(Level::Trace)), Ok(3));
    });
}

/// Numbers and loss counters are reserved together: with room for one of them
/// only, nothing is made and the same call works once there is room.
#[test]
fn numbers_without_room_for_the_loss_counters_change_nothing() {
    let plan = crate::routing::observer_tests::plan();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    let before = owner.control_reserved_bytes();
    let both = Progress::required(1).unwrap() + crate::loss::Bank::required(1, 1, 1).unwrap();
    let room = owner.core.memory.control_bytes;
    owner.core.memory.control_bytes = before + both - 1;
    assert!(matches!(
        owner.enable_numbers(vec![10]),
        Err(CaptureBuildError::Config(ConfigError::BudgetExceeded { required, .. }))
            if required == before + both
    ));
    assert_eq!(owner.control_reserved_bytes(), before);
    assert!(owner.core.numbers().is_none() && owner.loss_tracking().is_none());
    owner.core.memory.control_bytes = room;
    owner.enable_numbers(vec![10]).unwrap();
    assert_eq!(owner.control_reserved_bytes(), before + both);
}

/// A batch read where it lies keeps its records and their room until it is
/// released, also when payloads wrap around the end of the ring.
#[test]
fn a_batch_read_in_place_gives_its_room_back_only_when_released() {
    use crate::config::*;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 256 * 1024,
            input_bytes: 64 * 1024,
            raw_bytes: 0,
            output_bytes: 64 * 1024,
            external_bytes: 0,
            control_bytes: 64 * 1024,
            worker_bytes: 64 * 1024,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 4,
                slot_bytes: 5,
                important_slots: 1,
            },
            raw: None,
        }],
        importance: ImportancePolicy::PrioritizeImportant,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: crate::platform::Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&Default::default())
    .unwrap();
    let mut owner = CaptureOwner::new(&plan, 3, 1, &[ChannelConfig::new(1, 2, 1)]).unwrap();
    owner.enable_numbers(vec![1]).unwrap();
    owner.scope(|mut scope| {
        let (mut producer, mut ring) = scope.next().unwrap();
        let mut next = 0u8;
        let mut log = |producer: &mut Producer<'_>, len: usize| {
            next += 1;
            let result = producer.try_record_small(metadata(), &[next; 5][..len]);
            if result.is_err() {
                next -= 1;
            }
            result.map(|_| ())
        };
        let read = |ring: &mut CaptureConsumer<'_>, max| {
            let (mut joined, mut seen) = (Vec::with_capacity(5), Vec::new());
            let mut room = super::Room {
                records: max,
                bytes: usize::MAX,
                raw: 0,
            };
            let taken = ring.read_batch(&mut room, &mut joined, |record, payload| {
                assert_eq!(
                    payload,
                    vec![record.receipt.accepted_seq as u8; payload.len()]
                );
                seen.push((record.receipt.accepted_seq, payload.len()));
                true
            });
            (taken.unwrap(), seen)
        };
        // Three of 20 bytes' worth of five: the next round wraps inside one.
        for _ in 0..3 {
            log(&mut producer, 4).unwrap();
        }
        assert_eq!(log(&mut producer, 1), Err(CaptureError::Capacity));
        let (taken, seen) = read(&mut ring, 2);
        assert_eq!(seen, [(1, 4), (2, 4)]);
        // Still there, for the writer and for another look.
        assert_eq!(log(&mut producer, 1), Err(CaptureError::Capacity));
        assert_eq!((ring.pending_len(), ring.last_released()), (3, 0));
        assert_eq!(read(&mut ring, 9).1, [(1, 4), (2, 4), (3, 4)]);
        ring.release_batch(taken).unwrap();
        assert_eq!((ring.pending_len(), ring.last_released()), (1, 2));
        log(&mut producer, 5).unwrap();
        log(&mut producer, 5).unwrap();
        assert_eq!(log(&mut producer, 1), Err(CaptureError::Capacity));
        let mut waiting = Vec::new();
        ring.each_waiting(usize::MAX, |record| {
            waiting.push(record.receipt.accepted_seq)
        });
        assert_eq!(waiting, [3, 4, 5]);
        let (taken, seen) = read(&mut ring, 9);
        assert_eq!(seen, [(3, 4), (4, 5), (5, 5)]);
        ring.release_batch(taken).unwrap();
        assert_eq!((ring.pending_len(), ring.last_released()), (0, 5));
        assert_eq!(read(&mut ring, 9).1, []);
    });
}

/// Originals and small records of one writer, read where they lie by another
/// thread: each comes once, whole and in order; a slot is lent again without a
/// reclaim, and only once its record left the queue, which has room for it then.
#[test]
fn originals_read_in_place_are_lent_again_after_their_room_is_free() {
    use crate::config::*;
    const SLOTS: usize = 32;
    /// Every slot, and the small one: the queue is full.
    const FULL: u64 = SLOTS as u64 + 1;
    const ALL: u64 = FULL * if cfg!(miri) { 4 } else { 5_000 };
    let pool = |slots, slot_bytes| PoolQuota {
        slots,
        slot_bytes,
        important_slots: 0,
    };
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 1 << 20,
            input_bytes: 1 << 16,
            raw_bytes: 1 << 16,
            output_bytes: 1 << 16,
            external_bytes: 1 << 16,
            control_bytes: 1 << 16,
            worker_bytes: 1 << 16,
        },
        producers: vec![ProducerQuota {
            small: pool(1, 8),
            raw: Some(pool(SLOTS, 64)),
        }],
        importance: ImportancePolicy::PrioritizeImportant,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: crate::platform::Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&Default::default())
    .unwrap();
    let mut owner = CaptureOwner::new(&plan, 3, 1, &[ChannelConfig::new(1, 2, 1)]).unwrap();
    owner.enable_numbers(vec![1]).unwrap();
    owner.scope(|mut scope| {
        let (mut producer, mut ring) = scope.next().unwrap();
        std::thread::scope(|threads| {
            let writer = threads.spawn(move || {
                let mut number = 0u64;
                while number < ALL {
                    // Every other loan is dropped: it is lent again, too.
                    drop(producer.try_acquire(1, Importance::Normal));
                    if number % FULL == FULL - 1 {
                        let accepted = producer.try_record_small(metadata(), &number.to_le_bytes());
                        number += u64::from(accepted.is_ok());
                    } else if let Ok(mut loan) = producer.try_acquire(64, Importance::Normal) {
                        loan.payload_mut().fill(number as u8);
                        loan.payload_mut()[..8].copy_from_slice(&number.to_le_bytes());
                        // A refusal here means a slot came back before its room.
                        producer.try_record_raw(metadata(), loan).unwrap();
                        number += 1;
                    } else {
                        std::hint::spin_loop();
                    }
                }
            });
            let (mut joined, mut next) = (Vec::with_capacity(8), 0u64);
            while next < ALL {
                if ring.pending_len() < FULL as usize {
                    // The scope reports its panic.
                    if writer.is_finished() && ring.pending_len() < FULL as usize {
                        break;
                    }
                    std::thread::yield_now();
                    continue;
                }
                let mut room = super::Room {
                    records: usize::MAX,
                    bytes: usize::MAX,
                    raw: SLOTS,
                };
                let taken = ring.read_batch(&mut room, &mut joined, |_, payload| {
                    assert_eq!(payload[..8], next.to_le_bytes());
                    assert!(payload[8..].iter().all(|b| *b == next as u8));
                    next += 1;
                    true
                });
                ring.release_batch(taken.unwrap()).unwrap();
            }
        });
    });
}
