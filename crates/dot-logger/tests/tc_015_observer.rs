//! TC-015 stage 1 (TASK-049): core copy observer — MS-013 §5.1 route case
//! table, copy budget, ring limits, switch, external reservation, per-revision
//! observe and the zero-tracked-target (network-only) core configuration.
//! API §25.1.
#![allow(clippy::unwrap_used)]
mod support;
use dot_logger::capture::{CaptureOwner, ChannelConfig, Importance, RecordMetadata, RecordOutcome};
use dot_logger::completion::{Boundary, CompletionConfig, ProducerRange, QueryOutcome, Update};
use dot_logger::config::{ConfigError, Resource};
use dot_logger::control::config_update::{ConfigPatch, ConfigUpdateError};
use dot_logger::control::{ControlConfig, ControlError, ControlOwner, ShutdownPlan, ShutdownPoll};
use dot_logger::loss::{Cause, Counters};
use dot_logger::pool::RawRecordOutcome;
use dot_logger::query::QueryBudget;
use dot_logger::routing::{
    DispatchOutcome, ObservedItem, ObserverConfig, ObserverReadError, ObserverReader, Route,
    Router, RoutingConfig, RoutingError, Volume,
};
use std::time::{Duration, Instant};
use support::{meta, routing, tracking};

const OBS: u32 = 1;
const RAW: usize = 64;
const EXTERNAL: usize = 64 * 1024;

/// The shared test plan plus an external partition for the observer ring.
fn plan() -> dot_logger::config::ValidatedConfig {
    let mut cfg = support::plan().config().clone();
    cfg.memory.external_bytes = EXTERNAL;
    cfg.memory.total_bytes += EXTERNAL;
    dot_logger::config::SessionBuilder::new(cfg)
        .validate(&dot_logger::platform::PlatformCapabilities::default())
        .unwrap()
}

fn meta_on(channel: u32) -> RecordMetadata {
    RecordMetadata {
        channel_id: channel,
        ..meta()
    }
}
fn route(channel_id: u32, targets: Vec<u32>, observe: Option<u32>) -> Route {
    Route {
        channel_id,
        targets,
        observe,
    }
}
fn observer(ring_records: usize, ring_bytes: usize, per_turn: usize) -> ObserverConfig {
    ObserverConfig {
        id: OBS,
        ring_records,
        ring_bytes,
        copy_bytes_per_turn: per_turn,
        enabled: true,
        budget: QueryBudget::new(&plan()),
    }
}
/// File target 10 only, the given routes and observer.
fn config(routes: Vec<Route>, obs: Option<ObserverConfig>) -> RoutingConfig {
    let mut r = routing();
    r.targets.retain(|t| t.id == 10);
    r.routes = routes;
    r.schedule.byte_quantum = 256;
    r.schedule.record_quantum = 8;
    r.observer = obs;
    r
}
fn tracked(targets: &[u32]) -> CompletionConfig {
    let mut t = tracking(16);
    t.targets.retain(|c| targets.contains(&c.id));
    t
}
fn raw(p: &mut dot_logger::capture::Producer<'_>, channel: u32, fill: u8) {
    let mut loan = p.try_acquire(RAW, Importance::Normal).unwrap();
    loan.payload_mut().fill(fill);
    assert!(matches!(
        p.try_record_raw(meta_on(channel), loan).unwrap(),
        RawRecordOutcome::Accepted(_)
    ));
}
fn drain(reader: &mut ObserverReader) -> Vec<(u32, Vec<u8>)> {
    let mut out = vec![];
    let mut buf = [0u8; RAW];
    while let Some(item) = reader.try_next(&mut buf).unwrap() {
        let entry = record_of(item);
        assert_eq!(entry.len, entry.record.payload_len);
        out.push((entry.record.metadata.channel_id, buf[..entry.len].to_vec()));
    }
    out
}
/// The ring item as a record: these rings carry no switch markers.
fn record_of(item: ObservedItem) -> dot_logger::routing::ObservedRecord {
    match item {
        ObservedItem::Record(r) => r,
        other => panic!("not a record: {other:?}"),
    }
}
fn loss_count(loss: &Counters<'_>, cause: Cause, channel: u32) -> u64 {
    (0..loss.len())
        .map(|i| loss.get(i).unwrap())
        .filter(|row| row.cause == cause && row.channel == Some(channel))
        .map(|row| row.count)
        .sum()
}
fn loss_total(loss: &Counters<'_>) -> u64 {
    (0..loss.len()).map(|i| loss.get(i).unwrap().count).sum()
}
fn vol(records: u64, bytes: u64) -> Volume {
    Volume { records, bytes }
}

// ---------------------------------------------------------------- ①

#[test]
fn case1_no_output_and_unknown_observer_are_rejected() {
    let plan = plan();
    let channels = [ChannelConfig::new(7, 99, 1)];
    // no target, no observer: Registry and Router reject as today
    let mut none = config(vec![route(7, vec![], None)], None);
    none.targets.clear();
    assert!(CaptureOwner::new_tracked(&plan, 42, 1, &channels, &none, tracked(&[])).is_err());
    for bad in [
        none,
        // a route names an observer that is not configured
        config(vec![route(7, vec![10], Some(OBS))], None),
        // a route names another observer ID
        config(
            vec![route(7, vec![10], Some(OBS + 1))],
            Some(observer(8, 1024, 128)),
        ),
    ] {
        let mut owner = CaptureOwner::new(&plan, 42, 1, &channels).unwrap();
        owner.scope(|scope| {
            assert!(matches!(
                Router::new(&plan, scope.map(|(_, c)| c).collect(), bad),
                Err(RoutingError::InvalidConfig)
            ));
        });
    }
}

#[test]
fn startup_rejects_ring_or_budget_below_the_largest_record() {
    let plan = plan();
    for obs in [
        observer(0, 1024, 128),
        observer(8, RAW - 1, 128),
        observer(8, 1024, RAW - 1),
    ] {
        let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
        owner.scope(|scope| {
            let r = Router::new(
                &plan,
                scope.map(|(_, c)| c).collect(),
                config(vec![route(7, vec![10], Some(OBS))], Some(obs)),
            );
            assert!(matches!(r, Err(RoutingError::InvalidConfig)));
        });
    }
}

#[test]
fn ring_reservation_is_charged_to_the_external_partition_and_released() {
    let plan = plan();
    let external = plan.config().memory.external_bytes;
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|scope| {
        let r = Router::new(
            &plan,
            scope.map(|(_, c)| c).collect(),
            config(
                vec![route(7, vec![10], Some(OBS))],
                Some(observer(8, external + 1, 128)),
            ),
        );
        assert!(matches!(
            r,
            Err(RoutingError::Config(ConfigError::BudgetExceeded {
                resource: Resource::External,
                ..
            }))
        ));
    });
    let budget = QueryBudget::new(&plan);
    let mut obs = observer(8, 4096, 128);
    obs.budget = budget.clone();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|scope| {
        let router = Router::new(
            &plan,
            scope.map(|(_, c)| c).collect(),
            config(vec![route(7, vec![10], Some(OBS))], Some(obs)),
        )
        .unwrap();
        assert!(budget.used_bytes() >= 4096, "payload area is reserved");
        drop(router);
    });
    assert_eq!(budget.used_bytes(), 0, "released with the router");
}

// ------------------------------------------------ ④ network-only (K12)

#[test]
fn case4_zero_tracked_targets_start_admit_reclaim_and_close() {
    let plan = plan();
    let mut routes = config(
        vec![route(7, vec![], Some(OBS))],
        Some(observer(2, 2 * RAW, 2 * RAW)),
    );
    routes.targets.clear();
    let mut owner = CaptureOwner::new_tracked(
        &plan,
        42,
        1,
        &[ChannelConfig::new(7, 99, 1)],
        &routes,
        tracked(&[]),
    )
    .unwrap();
    owner.enable_loss_tracking().unwrap();
    owner.scope(|mut scope| {
        let loss = scope.loss_tracking().unwrap();
        let completion = scope.completion().unwrap();
        let now = Instant::now();
        let control = ControlOwner::new(
            &plan,
            scope.control(),
            ControlConfig {
                sync_slots: 1,
                work_per_poll: 4,
            },
            now,
        )
        .unwrap();
        let (mut p, a) = scope.next().unwrap();
        let (_, b) = scope.next().unwrap();
        let mut router = Router::new(&plan, vec![a, b], routes).unwrap();
        let mut reader = router.take_observer().unwrap();
        assert!(router.take_observer().is_none(), "taken once");
        router.scope(|mut d, outputs| {
            assert!(outputs.is_empty());
            let mut events = [None; 8];
            // raw pool has 2 slots: originals return while the reader is stopped
            for round in 0..10u8 {
                raw(&mut p, 7, round);
                raw(&mut p, 7, round);
                let r = d.turn(now, &mut events).unwrap();
                assert_eq!((r.records, r.events), (2, 0), "④ emits no core event");
                assert_eq!(d.snapshot().live_records, 0);
                assert_eq!(d.turn(now, &mut events).unwrap().reclaimed, 2);
            }
            let c = d.observer_counts().unwrap();
            assert!(c.is_conserved(), "{c:?}");
            assert_eq!(c.observed, vol(20, 20 * RAW as u64));
            assert_eq!(c.copied, vol(2, 2 * RAW as u64));
            assert_eq!(c.ring_full, vol(18, 18 * RAW as u64));
            assert_eq!(loss_total(&loss), 0, "④ counts no loss cause");
            let totals = completion.totals(false);
            assert_eq!(
                (totals.records, totals.assigned, totals.pending),
                (20, 0, 0)
            );
            let mut ranges = [ProducerRange::default(); 2];
            let s = completion.capture_scope(&mut ranges).unwrap();
            assert_eq!(
                control.request_sync(s, &[], now, now + Duration::from_secs(1)),
                Err(ControlError::InvalidConfig)
            );
            let end = now + Duration::from_secs(1);
            let begun = control
                .begin_shutdown(ShutdownPlan { sync_files: true }, now, end, &mut d)
                .unwrap();
            let report = match begun {
                ShutdownPoll::Closed(report) => report,
                _ => {
                    let mut last = control.poll_shutdown(now, &mut d).unwrap();
                    for _ in 0..8 {
                        d.turn(now, &mut events).unwrap();
                        last = control.poll_shutdown(now, &mut d).unwrap();
                    }
                    match last {
                        ShutdownPoll::Closed(report) => report,
                        other => panic!("not closed: {other:?}"),
                    }
                }
            };
            assert!(report.is_success(), "{report:?}");
        });
        assert_eq!(drain(&mut reader).len(), 2, "ring kept the first two");
    });
}

// ----------------------------------------- ② ④ ⑤ in one configuration

/// Channel 7 ④, channel 8 ② (`targets=[]`, `observe=None`), channel 9 ⑤.
/// Channel 8 behaves exactly as in the same configuration without observer.
#[test]
fn case2_is_unchanged_next_to_case4_and_case5_has_file_cells_only() {
    #[derive(Debug, PartialEq)]
    struct Two {
        events: Vec<(Option<u32>, DispatchOutcome)>,
        no_route: u64,
        reclaimed: usize,
    }
    fn run(with_observer: bool) -> (Two, u64, Vec<(u32, Vec<u8>)>) {
        let plan = plan();
        let channels = [
            ChannelConfig::new(7, 99, 1),
            ChannelConfig::new(8, 99, 1),
            ChannelConfig::new(9, 99, 1),
        ];
        let obs = with_observer.then_some(OBS);
        let routes = config(
            vec![
                route(7, if with_observer { vec![] } else { vec![10] }, obs),
                route(8, vec![], None),
                route(9, vec![10], obs),
            ],
            with_observer.then(|| observer(8, 4096, 1024)),
        );
        let mut owner =
            CaptureOwner::new_tracked(&plan, 42, 1, &channels, &routes, tracked(&[10])).unwrap();
        owner.enable_loss_tracking().unwrap();
        let mut two = None;
        let mut no_route_7 = 0;
        let mut copied = vec![];
        owner.scope(|mut scope| {
            let loss = scope.loss_tracking().unwrap();
            let completion = scope.completion().unwrap();
            let (mut p, a) = scope.next().unwrap();
            let (_, b) = scope.next().unwrap();
            let mut router = Router::new(&plan, vec![a, b], routes).unwrap();
            let mut reader = router.take_observer();
            let now = Instant::now();
            let mut events_b = vec![];
            let mut reclaimed = 0;
            router.scope(|mut d, mut outputs| {
                let mut events = [None; 16];
                raw(&mut p, 8, 8);
                p.try_record_small(meta_on(8), &[8]).unwrap();
                let RecordOutcome::Accepted(r9) = p.try_record_small(meta_on(9), &[9]).unwrap()
                else {
                    panic!()
                };
                let r = d.turn(now, &mut events).unwrap();
                for e in events[..r.events].iter().flatten() {
                    if e.receipt == r9 {
                        assert_eq!(e.target_id, Some(10), "⑤ event for the file only");
                    } else {
                        events_b.push((e.target_id, e.outcome));
                    }
                }
                reclaimed = d.turn(now, &mut events).unwrap().reclaimed;
                let item = outputs[0].try_next(now).unwrap().unwrap();
                assert_eq!(item.record().receipt, r9);
                item.report(Update::Confirmed(Boundary::Written)).unwrap();
                drop(item);
                d.turn(now, &mut events).unwrap();
                assert_eq!(
                    completion.poll(r9, 10, Boundary::Written).unwrap().outcome,
                    QueryOutcome::Complete
                );
                if with_observer {
                    p.try_record_small(meta_on(7), &[7]).unwrap();
                    assert_eq!(d.turn(now, &mut events).unwrap().events, 0);
                    let c = d.observer_counts().unwrap();
                    assert_eq!(c.observed, vol(2, 2));
                    assert!(c.is_conserved());
                }
            });
            two = Some(Two {
                events: events_b,
                no_route: loss_count(&loss, Cause::NoRoute, 8),
                reclaimed,
            });
            no_route_7 = loss_count(&loss, Cause::NoRoute, 7);
            if let Some(reader) = reader.as_mut() {
                copied = drain(reader);
            }
        });
        (two.unwrap(), no_route_7, copied)
    }
    let (base, _, none) = run(false);
    let (mixed, no_route_7, copied) = run(true);
    assert!(none.is_empty());
    assert_eq!(base, mixed, "② unchanged by an observer on other channels");
    assert_eq!(mixed.no_route, 2);
    assert_eq!(
        mixed.events,
        vec![
            (None, DispatchOutcome::Unrouted),
            (None, DispatchOutcome::Unrouted)
        ]
    );
    assert_eq!(no_route_7, 0, "④ counts no NoRoute");
    assert_eq!(
        copied,
        vec![(9, vec![9]), (7, vec![7])],
        "ring order = dispatch order"
    );
}

// ------------------------------------------------- budget, ring, switch

#[test]
fn copy_budget_ring_limits_and_switch_leave_files_untouched() {
    let plan = plan();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|mut scope| {
        let (mut p, a) = scope.next().unwrap();
        let (_, b) = scope.next().unwrap();
        // payload area holds 2 frames + 1 byte; entry area holds 3 records
        let mut router = Router::new(
            &plan,
            vec![a, b],
            config(
                vec![route(7, vec![10], Some(OBS))],
                Some(observer(3, 2 * RAW + 1, RAW)),
            ),
        )
        .unwrap();
        let mut reader = router.take_observer().unwrap();
        let now = Instant::now();
        router.scope(|mut d, mut outputs| {
            let mut events = [None; 8];
            let mut turn = |d: &mut dot_logger::routing::Dispatcher<'_, '_>| {
                d.turn(now, &mut events).unwrap();
                let mut got = vec![];
                while let Some(Ok(item)) = outputs[0].try_next(now) {
                    got.push(item.payload()[0]);
                }
                got
            };
            // per-turn budget 64 B: two frames in one turn → one copy, one drop
            raw(&mut p, 7, 1);
            raw(&mut p, 7, 2);
            assert_eq!(turn(&mut d), vec![1, 2], "files get both");
            let c = d.observer_counts().unwrap();
            assert_eq!((c.copied, c.copy_budget_dropped), (vol(1, 64), vol(1, 64)));
            turn(&mut d);
            // payload area: one frame fits, the next is ring_full
            raw(&mut p, 7, 3);
            assert_eq!(turn(&mut d), vec![3]);
            raw(&mut p, 7, 4);
            assert_eq!(turn(&mut d), vec![4]);
            let c = d.observer_counts().unwrap();
            assert_eq!((c.copied, c.ring_full), (vol(2, 128), vol(1, 64)));
            // 2 frames + 1 small fill both areas; the next small is ring_full
            p.try_record_small(meta(), &[5]).unwrap();
            p.try_record_small(meta(), &[6]).unwrap();
            assert_eq!(turn(&mut d), vec![5, 6]);
            let c = d.observer_counts().unwrap();
            assert_eq!((c.copied.records, c.ring_full.records), (3, 2));
            assert_eq!(reader.backlog(), vol(3, 129));
            // switch off: no copy, files unaffected
            assert_eq!(
                drain(&mut reader)
                    .iter()
                    .map(|e| e.1[0])
                    .collect::<Vec<_>>(),
                vec![1, 3, 5]
            );
            d.set_observer_enabled(false);
            p.try_record_small(meta(), &[7]).unwrap();
            assert_eq!(turn(&mut d), vec![7]);
            d.set_observer_enabled(true);
            p.try_record_small(meta(), &[8]).unwrap();
            assert_eq!(turn(&mut d), vec![8]);
            let c = d.observer_counts().unwrap();
            assert_eq!(c.switched_off, vol(1, 1));
            assert_eq!(c.output_failed, vol(0, 0));
            assert!(c.is_conserved(), "{c:?}");
            assert_eq!(c, reader.counts());
            assert_eq!(drain(&mut reader), vec![(7, vec![8])]);
        });
    });
}

#[test]
fn a_short_read_buffer_does_not_consume_the_entry() {
    let plan = plan();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|mut scope| {
        let (mut p, a) = scope.next().unwrap();
        let (_, b) = scope.next().unwrap();
        let mut router = Router::new(
            &plan,
            vec![a, b],
            config(
                vec![route(7, vec![10], Some(OBS))],
                Some(observer(4, 256, 128)),
            ),
        )
        .unwrap();
        let mut reader = router.take_observer().unwrap();
        router.scope(|mut d, _| {
            p.try_record_small(meta(), &[1, 2, 3]).unwrap();
            d.turn(Instant::now(), &mut [None; 4]).unwrap();
        });
        let mut short = [0u8; 2];
        assert_eq!(
            reader.try_next(&mut short),
            Err(ObserverReadError::BufferTooSmall { needed: 3 })
        );
        assert_eq!(drain(&mut reader), vec![(7, vec![1, 2, 3])]);
        // the reader can move to another thread
        std::thread::spawn(move || drop(reader)).join().unwrap();
    });
}

// --------------------------------------------- per-revision observe (bank)

#[test]
fn observe_follows_the_record_revision_through_config_updates() {
    let plan = plan();
    let channels = [ChannelConfig::new(7, 99, 1)];
    let routes = config(
        vec![route(7, vec![10], Some(OBS))],
        Some(observer(8, 1024, 1024)),
    );
    let mut owner =
        CaptureOwner::new_tracked(&plan, 42, 1, &channels, &routes, tracked(&[10])).unwrap();
    owner.enable_config_updates(&routes).unwrap();
    owner.enable_loss_tracking().unwrap();
    owner.scope(|mut scope| {
        let u = scope.config_updates().unwrap();
        let loss = scope.loss_tracking().unwrap();
        let (mut a, ar) = scope.next().unwrap();
        let (mut b, br) = scope.next().unwrap();
        // an unknown observer ID is not a valid patch
        assert_eq!(
            u.validate_config(
                1,
                &ConfigPatch {
                    routes: vec![route(7, vec![10], Some(OBS + 1))],
                    ..Default::default()
                }
            ),
            Err(ConfigUpdateError::InvalidPatch)
        );
        // observe-only change is a route change, with information loss
        let off = ConfigPatch {
            routes: vec![route(7, vec![10], None)],
            ..Default::default()
        };
        let v = u.validate_config(1, &off).unwrap();
        assert_eq!(v.changed_routes, 1);
        assert!(v.information_loss);
        let mut router = Router::new(&plan, vec![ar, br], routes).unwrap();
        let mut reader = router.take_observer().unwrap();
        let now = Instant::now();
        let mut files = vec![];
        router.scope(|mut d, mut outputs| {
            let mut events = [None; 8];
            let mut dispatch = |d: &mut dot_logger::routing::Dispatcher<'_, '_>| {
                for _ in 0..2 {
                    d.turn(now, &mut events).unwrap();
                }
                while let Some(Ok(item)) = outputs[0].try_next(now) {
                    files.push(item.payload()[0]);
                    item.report(Update::Confirmed(Boundary::Written)).unwrap();
                }
                d.turn(now, &mut events).unwrap();
            };
            a.try_record_small(meta(), &[1]).unwrap(); // revision 1: observed
            dispatch(&mut d);
            assert_eq!(u.apply_config(1, &off), Ok(2));
            a.try_record_small(meta(), &[2]).unwrap(); // revision 2: not observed
            b.apply_pending_config();
            dispatch(&mut d);
            // revision 3: observer-only (case ④ by revision)
            let only = ConfigPatch {
                routes: vec![route(7, vec![], Some(OBS))],
                ..Default::default()
            };
            assert_eq!(u.apply_config(2, &only), Ok(3));
            a.try_record_small(meta(), &[3]).unwrap();
            b.apply_pending_config();
            dispatch(&mut d);
        });
        assert_eq!(files, vec![1, 2], "revision 3 routes to no file");
        assert_eq!(drain(&mut reader), vec![(7, vec![1]), (7, vec![3])]);
        assert_eq!(
            loss_count(&loss, Cause::NoRoute, 7),
            0,
            "revision 3 is ④, not ②"
        );
    });
}

#[test]
fn registry_and_router_must_agree_on_observe() {
    let plan = plan();
    let channels = [ChannelConfig::new(7, 99, 1)];
    let tracked_routes = config(
        vec![route(7, vec![10], Some(OBS))],
        Some(observer(8, 1024, 128)),
    );
    let mut owner =
        CaptureOwner::new_tracked(&plan, 42, 1, &channels, &tracked_routes, tracked(&[10]))
            .unwrap();
    owner.scope(|scope| {
        let other = config(vec![route(7, vec![10], None)], Some(observer(8, 1024, 128)));
        assert!(matches!(
            Router::new(&plan, scope.map(|(_, c)| c).collect(), other),
            Err(RoutingError::InputsMismatch)
        ));
    });
}

// --------------------------------------------------- isolation (S4, §8.1)

/// Same input, observer reader draining vs stopped: identical ingress call
/// results (RT `Capacity` included), per-turn routing results, file drops
/// and file record order. Raw pool 2 slots, Important and normal records,
/// file output saturated (1 queue slot, no retry, drained every third step).
#[test]
fn file_and_rt_results_are_identical_whether_the_reader_runs_or_not() {
    #[derive(Debug, PartialEq)]
    struct Run {
        ingress: Vec<String>,
        turns: Vec<(usize, usize, usize, bool)>,
        drops: Vec<DispatchOutcome>,
        written: Vec<u8>,
    }
    fn run(drain_reader: bool) -> (Run, dot_logger::routing::ObserverCounts) {
        let plan = plan();
        let mut routes = config(
            vec![route(7, vec![10], Some(OBS))],
            Some(observer(1, RAW, 1024)),
        );
        routes.targets[0].queue_slots = 1;
        routes.targets[0].pending_slots = 0;
        routes.targets[0].max_attempts = 1;
        let mut owner = CaptureOwner::new_tracked(
            &plan,
            42,
            1,
            &[ChannelConfig::new(7, 99, 1)],
            &routes,
            tracked(&[10]),
        )
        .unwrap();
        let mut out = Run {
            ingress: vec![],
            turns: vec![],
            drops: vec![],
            written: vec![],
        };
        let mut counts = None;
        owner.scope(|mut scope| {
            let (mut p, a) = scope.next().unwrap();
            let (_, b) = scope.next().unwrap();
            let mut router = Router::new(&plan, vec![a, b], routes).unwrap();
            let mut reader = router.take_observer().unwrap();
            let now = Instant::now();
            router.scope(|mut d, mut outputs| {
                let mut events = [None; 8];
                for step in 0..15u8 {
                    let importance = if step % 2 == 0 {
                        Importance::Important
                    } else {
                        Importance::Normal
                    };
                    for _ in 0..2 {
                        out.ingress.push(match p.try_acquire(RAW, importance) {
                            Ok(mut loan) => {
                                loan.payload_mut().fill(step);
                                match p.try_record_raw(meta(), loan) {
                                    Ok(RawRecordOutcome::Accepted(r)) => {
                                        format!("raw accepted {}", r.accepted_seq)
                                    }
                                    Ok(other) => format!("raw {other:?}"),
                                    Err(e) => format!("raw submit {:?}", e.reason),
                                }
                            }
                            Err(e) => format!("raw acquire {e:?}"),
                        });
                    }
                    let mut m = meta();
                    m.importance = Some(importance);
                    out.ingress.push(match p.try_record_small(m, &[step]) {
                        Ok(RecordOutcome::Accepted(r)) => {
                            format!("small accepted {}", r.accepted_seq)
                        }
                        Ok(other) => format!("small {other:?}"),
                        Err(e) => format!("small {e:?}"),
                    });
                    let r = d.turn(now, &mut events).unwrap();
                    out.turns
                        .push((r.records, r.reclaimed, r.events, r.backpressured));
                    out.drops.extend(
                        events[..r.events]
                            .iter()
                            .flatten()
                            .filter(|e| e.outcome != DispatchOutcome::Enqueued)
                            .map(|e| e.outcome),
                    );
                    if step % 3 == 2 {
                        if let Some(Ok(item)) = outputs[0].try_next(now) {
                            out.written.push(item.payload()[0]);
                            item.report(Update::Confirmed(Boundary::Written)).unwrap();
                        }
                    }
                    if drain_reader {
                        drain(&mut reader);
                    }
                }
                counts = d.observer_counts();
            });
        });
        (out, counts.unwrap())
    }
    let (running, with_reader) = run(true);
    let (stopped, without_reader) = run(false);
    assert!(
        with_reader.copied.records > without_reader.copied.records
            && without_reader.ring_full.records > 0,
        "the reader state must change the ring side: {with_reader:?} / {without_reader:?}"
    );
    assert!(
        running.ingress.iter().any(|r| r.ends_with("Capacity")),
        "the scenario must reach RT Capacity: {:?}",
        running.ingress
    );
    assert_eq!(running, stopped);
}

// --------------------------------------------------------- REV-085 fixes

/// RV-280: the observer must agree across the registry, the config banks and
/// the router; a mismatch fails at start, never later as a silent drop.
#[test]
fn observer_must_agree_across_registry_config_banks_and_router() {
    let plan = plan();
    let channels = [ChannelConfig::new(7, 99, 1)];
    let without = config(vec![route(7, vec![10], None)], None);
    let with = config(vec![route(7, vec![10], None)], Some(observer(8, 1024, 128)));
    // registry without observer, config banks with one
    let mut owner =
        CaptureOwner::new_tracked(&plan, 42, 1, &channels, &without, tracked(&[10])).unwrap();
    assert_eq!(
        owner.enable_config_updates(&with),
        Err(ConfigUpdateError::Untracked)
    );
    owner.scope(|scope| {
        // router with an observer the registry does not have
        assert!(matches!(
            Router::new(&plan, scope.map(|(_, c)| c).collect(), with.clone()),
            Err(RoutingError::InputsMismatch)
        ));
    });
    // RV-290: same observer ID, but a route names another one
    let observed = config(
        vec![route(7, vec![10], Some(OBS))],
        Some(observer(8, 1024, 128)),
    );
    let wrong_route = config(
        vec![route(7, vec![10], Some(OBS + 1))],
        Some(observer(8, 1024, 128)),
    );
    let mut owner =
        CaptureOwner::new_tracked(&plan, 42, 1, &channels, &observed, tracked(&[10])).unwrap();
    assert_eq!(
        owner.enable_config_updates(&wrong_route),
        Err(ConfigUpdateError::Untracked)
    );
    // registry with observer, router without
    let mut owner =
        CaptureOwner::new_tracked(&plan, 42, 1, &channels, &with, tracked(&[10])).unwrap();
    owner.enable_config_updates(&with).unwrap();
    owner.scope(|scope| {
        assert!(matches!(
            Router::new(&plan, scope.map(|(_, c)| c).collect(), without),
            Err(RoutingError::InputsMismatch)
        ));
    });
}

/// RV-281: the ring reservation is returned when both ends are gone,
/// whichever goes last.
#[test]
fn the_reservation_lives_until_both_ring_ends_are_gone() {
    let plan = plan();
    for reader_last in [true, false] {
        let budget = QueryBudget::new(&plan);
        let mut obs = observer(8, 4096, 128);
        obs.budget = budget.clone();
        let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
        let reader = owner.scope(|scope| {
            let mut router = Router::new(
                &plan,
                scope.map(|(_, c)| c).collect(),
                config(vec![route(7, vec![10], Some(OBS))], Some(obs)),
            )
            .unwrap();
            let reader = router.take_observer().unwrap();
            if reader_last {
                drop(router);
                assert!(budget.used_bytes() >= 4096, "the reader keeps the ring");
                Some(reader)
            } else {
                drop(reader);
                assert!(budget.used_bytes() >= 4096, "the router keeps the ring");
                drop(router);
                None
            }
        });
        if reader_last {
            assert!(budget.used_bytes() >= 4096);
            drop(reader);
        }
        assert_eq!(budget.used_bytes(), 0, "reader_last={reader_last}");
    }
}

/// RV-282: a ledger from another plan is refused.
#[test]
fn a_ledger_from_another_plan_is_refused() {
    let plan = plan();
    let mut other = support::plan().config().clone();
    other.memory.external_bytes = 2 * EXTERNAL;
    other.memory.total_bytes += 2 * EXTERNAL;
    let other = dot_logger::config::SessionBuilder::new(other)
        .validate(&dot_logger::platform::PlatformCapabilities::default())
        .unwrap();
    let mut obs = observer(8, 1024, 128);
    obs.budget = QueryBudget::new(&other);
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|scope| {
        assert!(matches!(
            Router::new(
                &plan,
                scope.map(|(_, c)| c).collect(),
                config(vec![route(7, vec![10], Some(OBS))], Some(obs))
            ),
            Err(RoutingError::InvalidConfig)
        ));
    });
}

/// RV-286: with only zero-byte records the entry area alone limits the
/// ring: `ring_records` entries, the control slots stay free.
#[test]
fn the_entry_area_keeps_its_control_slots() {
    let plan = plan();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    owner.scope(|mut scope| {
        let (mut p, a) = scope.next().unwrap();
        let (_, b) = scope.next().unwrap();
        let mut router = Router::new(
            &plan,
            vec![a, b],
            config(
                vec![route(7, vec![10], Some(OBS))],
                Some(observer(2, 1024, 128)),
            ),
        )
        .unwrap();
        let reader = router.take_observer().unwrap();
        router.scope(|mut d, _| {
            for _ in 0..3 {
                p.try_record_small(meta(), &[]).unwrap();
            }
            d.turn(Instant::now(), &mut [None; 8]).unwrap();
            let c = d.observer_counts().unwrap();
            assert_eq!((c.copied, c.ring_full), (vol(2, 0), vol(1, 0)));
        });
        assert_eq!(reader.backlog(), vol(2, 0));
    });
}

/// RV-284·286·289·291: a reader on another thread drains while the
/// dispatcher wraps a small payload area: entries arrive in order with
/// intact contents, records split across the ring end are read whole, and
/// every concurrent snapshot is conserved. Saturation and reader progress
/// are driven by signals with time limits, not by scheduling, so the test
/// holds on one CPU too.
#[test]
fn a_concurrent_reader_sees_ordered_intact_records_and_conserved_snapshots() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    const RING: usize = 67; // the largest record is 64 B
    const LIMIT: Duration = Duration::from_secs(10);
    let plan = plan();
    let mut owner = CaptureOwner::new(&plan, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    /// Sets `done` when dropped, on success and on a producer panic alike,
    /// so the reader always ends and `thread::scope` returns (RV-292).
    struct DoneOnDrop<'a>(&'a AtomicBool);
    impl Drop for DoneOnDrop<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let go = AtomicBool::new(false);
    let done = AtomicBool::new(false);
    let consumed = AtomicU64::new(0);
    owner.scope(|mut scope| {
        let (mut p, a) = scope.next().unwrap();
        let (_, b) = scope.next().unwrap();
        let mut router = Router::new(
            &plan,
            vec![a, b],
            config(
                vec![route(7, vec![10], Some(OBS))],
                Some(observer(4, RING, 128)),
            ),
        )
        .unwrap();
        let mut reader = router.take_observer().unwrap();
        std::thread::scope(|threads| {
            let consumer = threads.spawn(|| {
                let mut buf = [0u8; 16];
                let (mut got, mut last_seq, mut snapshots) = (0u64, 0u64, 0u64);
                // byte offset in the payload ring; FIFO bytes, so it tracks the producer's
                let (mut offset, mut splits) = (0usize, 0u64);
                let mut check = |e: dot_logger::routing::ObservedRecord, buf: &[u8]| {
                    let payload = &buf[..e.len];
                    let b0 = payload[0];
                    assert_eq!(e.len, usize::from(b0 % 16) + 1);
                    assert!(payload.iter().all(|x| *x == b0), "intact payload");
                    assert!(e.record.receipt.accepted_seq > last_seq, "FIFO");
                    last_seq = e.record.receipt.accepted_seq;
                    if offset % RING + e.len > RING {
                        splits += 1;
                    }
                    offset += e.len;
                    got += 1;
                    consumed.fetch_add(1, Ordering::Release);
                };
                let started = Instant::now();
                while !go.load(Ordering::Acquire) {
                    assert!(started.elapsed() < LIMIT, "never started");
                    std::thread::yield_now();
                }
                let draining = Instant::now();
                loop {
                    assert!(draining.elapsed() < 2 * LIMIT, "the reader never ended");
                    let c = reader.counts();
                    assert!(c.is_conserved(), "{c:?}");
                    snapshots += 1;
                    match reader.try_next(&mut buf).unwrap() {
                        Some(e) => check(record_of(e), &buf),
                        None if done.load(Ordering::Acquire) => {
                            // the last entries after `done` are checked alike
                            while let Some(e) = reader.try_next(&mut buf).unwrap() {
                                check(record_of(e), &buf);
                            }
                            break;
                        }
                        None => std::thread::yield_now(),
                    }
                }
                (got, snapshots, splits, reader.counts())
            });
            router.scope(|mut d, mut outputs| {
                let finish = DoneOnDrop(&done);
                let now = Instant::now();
                let mut events = [None; 16];
                let mut n = 0u8;
                let mut step = |d: &mut dot_logger::routing::Dispatcher<'_, '_>| {
                    let len = usize::from(n % 16) + 1;
                    if p.try_record_small(meta(), &vec![n; len]).is_ok() {
                        n = n.wrapping_add(1);
                    }
                    d.turn(now, &mut events).unwrap();
                    while let Some(Ok(item)) = outputs[0].try_next(now) {
                        drop(item);
                    }
                };
                // phase 1: the reader waits, so the ring fills deterministically
                let mut steps = 0;
                while d.observer_counts().unwrap().ring_full.records == 0 {
                    step(&mut d);
                    steps += 1;
                    assert!(steps < 1000, "the ring never filled");
                }
                go.store(true, Ordering::Release);
                // phase 2: until the copied bytes went round the ring several
                // times; whenever the ring is full, wait for reader progress
                let started = Instant::now();
                while d.observer_counts().unwrap().copied.bytes < 8 * RING as u64 {
                    assert!(started.elapsed() < LIMIT, "no progress");
                    let before = (
                        d.observer_counts().unwrap().ring_full.records,
                        consumed.load(Ordering::Acquire),
                    );
                    step(&mut d);
                    if d.observer_counts().unwrap().ring_full.records > before.0 {
                        while consumed.load(Ordering::Acquire) == before.1 {
                            assert!(started.elapsed() < LIMIT, "the reader made no progress");
                            std::thread::yield_now();
                        }
                    }
                }
                drop(finish);
                let exact = d.observer_counts().unwrap();
                let (got, snapshots, splits, last) = consumer.join().unwrap();
                assert!(snapshots >= 1);
                assert_eq!(
                    got, exact.copied.records,
                    "every copied record arrives once"
                );
                assert!(exact.ring_full.records > 0);
                assert!(exact.copied.bytes >= 8 * RING as u64, "{exact:?}");
                assert!(splits >= 1, "a record was split across the ring end");
                assert_eq!(last, exact, "a quiet ring gives the exact counts");
            });
        });
    });
}
