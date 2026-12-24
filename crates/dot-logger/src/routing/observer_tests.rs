//! TASK-049 S4 (MS-013 §5.1·§8.1): the observer never keeps an original. An
//! observer-only `SharedPayload` lives for at most the dispatch that created
//! it (0 turns), even with the reader stopped and a stalled file output
//! holding other records. The probe exists only in test builds.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::capture::{CaptureOwner, ChannelConfig, Importance, Level, RecordMetadata};
use crate::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use crate::platform::{PlatformCapabilities, Requirement};
use std::time::{Duration, Instant};

pub(super) fn plan() -> crate::config::ValidatedConfig {
    SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 1024 * 1024 + 64 * 1024,
            input_bytes: 128 * 1024,
            raw_bytes: 128 * 1024,
            output_bytes: 256 * 1024,
            external_bytes: 64 * 1024,
            control_bytes: 256 * 1024,
            worker_bytes: 256 * 1024,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 8,
                slot_bytes: 16,
                important_slots: 0,
            },
            raw: Some(PoolQuota {
                slots: 2,
                slot_bytes: 64,
                important_slots: 0,
            }),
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
    .unwrap()
}
pub(super) fn meta(channel_id: u32) -> RecordMetadata {
    RecordMetadata {
        channel_id,
        schema_id: 99,
        schema_version: 1,
        mono_ns: 0,
        real_ns: 0,
        source_time: None,
        level: Level::Info,
        importance: None,
    }
}

#[test]
fn observer_only_payloads_never_outlive_their_dispatch() {
    let plan = plan();
    let config = RoutingConfig {
        targets: vec![TargetConfig {
            id: 10,
            required: true,
            queue_slots: 8,
            pending_slots: 0,
            retained_bytes: 1024,
            max_attempts: 1,
            max_age: Duration::from_secs(60),
        }],
        routes: vec![
            // observer only
            Route {
                channel_id: 7,
                targets: vec![],
                observe: Some(1),
            },
            // file only; the file reader never runs (stalled output)
            Route {
                channel_id: 8,
                targets: vec![10],
                observe: None,
            },
        ],
        shared_records: 8,
        small_copy_bytes: 128,
        schedule: Schedule {
            record_quantum: 8,
            byte_quantum: 256,
            records_per_turn: 8,
            bytes_per_turn: 256,
            retries_per_target: 2,
            reclaim_slots_per_producer: 2,
        },
        observer: Some(ObserverConfig {
            id: 1,
            ring_records: 2,
            ring_bytes: 128,
            copy_bytes_per_turn: 256,
            enabled: true,
            budget: crate::query::QueryBudget::new(&plan),
        }),
    };
    let channels = [ChannelConfig::new(7, 99, 1), ChannelConfig::new(8, 99, 1)];
    let mut owner = CaptureOwner::new(&plan, 42, 1, &channels).unwrap();
    owner.scope(|mut scope| {
        let (mut p, input) = scope.next().unwrap();
        let mut router = Router::new(&plan, vec![input], config).unwrap();
        let _stopped_reader = router.take_observer().unwrap();
        router.scope(|mut d, _stalled_outputs| {
            let now = Instant::now();
            let mut events = [None; 16];
            for round in 0..20u8 {
                // one frame and one small for the observer, one small for the file
                if let Ok(mut loan) = p.try_acquire(64, Importance::Normal) {
                    loan.payload_mut().fill(round);
                    let _ = p.try_record_raw(meta(7), loan);
                }
                let _ = p.try_record_small(meta(7), &[round]);
                let _ = p.try_record_small(meta(8), &[round]);
                for _ in 0..2 {
                    d.turn(now, &mut events).unwrap();
                }
            }
            assert!(
                d.snapshot().live_records > 0,
                "the stalled file output holds its records"
            );
            let counts = d.observer_counts().unwrap();
            assert!(
                counts.observed.records > 2,
                "more than the ring holds: {counts:?}"
            );
            assert!(
                counts.ring_full.records > 0,
                "the stopped reader filled the ring"
            );
            assert_eq!(d.observer_only_max_hold(), 0);
        });
    });
}
