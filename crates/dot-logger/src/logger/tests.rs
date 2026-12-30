//! GAP-009 / TC-013 F5: worker panics injected through a crate-private test
//! flag. No public or feature-gated hook exists (REV-046 RV-094).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{
    Budget, Failure, HealthState, LogError, Logger, Retention, Shutdown, ShutdownError, WriterQuota,
};

const MIB: usize = 1024 * 1024;

/// Held by tests that briefly keep other tests' files open, and by the one
/// that watches a close: a child process has a copy of every open file until
/// it runs its program, and reading `/proc/self/fd` refers to each of them.
pub(super) static OPEN_FILES: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) struct Temp(pub(super) PathBuf);
impl Temp {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // Miri runs its seeds side by side in one process: they share the process
        // number and each counts from 0, so a name can be taken already.
        let path = loop {
            let path = std::env::temp_dir().join(format!(
                "dot-logger-gap009-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("{}: {error}", path.display()),
            }
        };
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start(temp: &Temp) -> Logger {
    builder(temp).start().unwrap()
}

fn builder(temp: &Temp) -> super::LoggerBuilder {
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
}

/// Retry `try_log` until the logger rejects with `Closing`, within `limit`.
fn until_closing(writer: &mut super::Writer, channel: super::Channel<[u8]>, limit: Duration) {
    let start = Instant::now();
    loop {
        match writer.try_log(channel, &[1, 2, 3][..]) {
            Err(LogError::Closing) => return,
            Ok(_) | Err(LogError::Capacity) => {}
            Err(other) => panic!("unexpected rejection {other:?}"),
        }
        assert!(start.elapsed() < limit, "admission never closed");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
// Real files, threads and the wall clock: outside Miri's isolation.
#[cfg_attr(miri, ignore)]
fn io_worker_panic_closes_admission_and_is_reported_as_failure() {
    let temp = Temp::new();
    let logger = start(&temp);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    for _ in 0..10 {
        while writer.try_log(blob, &[0u8; 8][..]).is_err() {
            std::thread::yield_now();
        }
    }
    logger.shared.inject.store(2, Ordering::Release);
    until_closing(&mut writer, blob, Duration::from_secs(5));
    assert!(logger.worker_failed());
    assert_eq!(
        logger.health().state,
        HealthState::Failed(Failure::WorkerFailed)
    );
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("a failed IO worker must still let shutdown close");
    };
    assert!(report.worker_failed, "{report:?}");
    assert!(report.io_failed);
    assert!(!report.is_success());
    // The writer outlived shutdown; the host reaper still owns the release.
    assert_eq!(report.writers_outstanding, 1);
    assert_eq!(writer.try_log(blob, &[0][..]), Err(LogError::Closing));
    drop(writer);
}

#[test]
// Real files, threads and the wall clock: outside Miri's isolation.
#[cfg_attr(miri, ignore)]
fn host_panic_fails_fast_and_the_reaper_still_owns_every_release() {
    let temp = Temp::new();
    let logger = start(&temp);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    logger.shared.inject.store(1, Ordering::Release);
    until_closing(&mut writer, blob, Duration::from_secs(5));
    assert!(logger.worker_failed());
    let begun = Instant::now();
    // A deadline far beyond the slowest runner; "not awaited" is finishing well
    // inside it.
    let result = logger.shutdown(Duration::from_secs(30));
    assert!(
        matches!(result, Err(ShutdownError::WorkerFailed)),
        "{result:?}"
    );
    assert!(
        begun.elapsed() < Duration::from_secs(10),
        "a dead host must not be awaited until the deadline"
    );
    // Dropping the writer afterwards only moves its state to the mailbox.
    drop(writer);
}

/// REV-051 RV-120: the reaper may only release a writer's mailbox after the
/// writer dropped its producer. A pushed-but-still-alive producer means the
/// RT thread is still running `Writer`'s drop glue; releasing first would make
/// that thread the second dropper and so the one that frees the ring.
#[test]
fn reaper_waits_until_the_writer_dropped_its_mailbox_producer() {
    let (mut producer, consumer) = rtrb::RingBuffer::<u8>::new(1);
    let mailboxes = [consumer];
    assert!(!super::host::writers_returned(&mailboxes));
    assert_eq!(super::host::writers_outstanding(&mailboxes), 1);
    // `Writer::drop` body has run: state pushed, fields not yet dropped.
    producer.push(7).unwrap();
    assert!(
        !super::host::writers_returned(&mailboxes),
        "state pushed but producer alive: the RT thread is still dropping fields"
    );
    assert_eq!(super::host::writers_outstanding(&mailboxes), 1);
    drop(producer);
    assert!(super::host::writers_returned(&mailboxes));
    assert_eq!(super::host::writers_outstanding(&mailboxes), 0);
}

/// REV-051 RV-121: with nothing held, an idle IO thread sleeps `idle_wait`
/// whatever `batch_wait` is; a held batch shortens the sleep to its remainder.
#[test]
fn idle_io_sleep_ignores_batch_wait_until_a_batch_is_held() {
    let idle = Duration::from_millis(2);
    let now = Instant::now();
    assert_eq!(super::host::idle_sleep(idle, Duration::ZERO, [], now), idle);
    assert_eq!(
        super::host::idle_sleep(idle, Duration::from_micros(100), [], now),
        idle
    );
    let held = now.checked_sub(Duration::from_micros(300)).unwrap();
    assert_eq!(
        super::host::idle_sleep(idle, Duration::from_millis(1), [held], now),
        Duration::from_micros(700)
    );
    assert_eq!(
        super::host::idle_sleep(idle, Duration::from_millis(10), [held], now),
        idle
    );
}

/// REV-051 RV-125: a full retention is not an IO fault, but a failing flush of
/// the written prefix is, and then the whole tail fails as IO.
#[test]
fn settle_promotes_a_failed_prefix_flush_to_io_failure() {
    use super::host::tail_reason;
    use crate::completion::FailureReason::{AdapterFailure, IoFailure};
    use crate::storage::{RetentionError, StorageError};
    assert_eq!(tail_reason(AdapterFailure, None), AdapterFailure);
    assert_eq!(
        tail_reason(AdapterFailure, Some(&RetentionError::Poisoned)),
        IoFailure
    );
    assert_eq!(
        tail_reason(
            AdapterFailure,
            Some(&RetentionError::Storage(StorageError::Poisoned))
        ),
        IoFailure
    );
    assert_eq!(tail_reason(IoFailure, None), IoFailure);
}

/// TASK-023 S2b finding ⑦: a completion report that meets Busy while another
/// thread briefly holds the slot must not give up after a fixed number of
/// yields; under CPU contention that turned written records into Unknown.
#[test]
fn busy_reports_are_retried_for_the_patience_not_a_yield_count() {
    use crate::completion::CompletionError;
    let mut calls = 0_u32;
    let result = super::host::dispatched::retry_busy(
        || {
            calls += 1;
            if calls < 5000 {
                Err(CompletionError::Busy)
            } else {
                Ok(())
            }
        },
        // Generous: Miri's clock advances with interpretation time.
        Duration::from_secs(3600),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(calls, 5000);
    // A slot that never frees ends as Busy once the patience is spent.
    let started = Instant::now();
    let stuck = super::host::dispatched::retry_busy(
        || Err(CompletionError::Busy),
        Duration::from_millis(20),
    );
    assert_eq!(stuck, Err(CompletionError::Busy));
    assert!(started.elapsed() >= Duration::from_millis(20));
    // Other outcomes return at once.
    let mut once = 0;
    let other = super::host::dispatched::retry_busy(
        || {
            once += 1;
            Err(CompletionError::Expired)
        },
        Duration::from_secs(5),
    );
    assert_eq!((other, once), (Err(CompletionError::Expired), 1));
}

/// TASK-023 S2d finding ⑨: the dispatcher reconciled the whole completion
/// table (window × writers slots) on every turn and every shutdown poll. With
/// 32 writers that is 262,144 slots per turn (≈3 ms), so 100k small records/s
/// fell behind, and the backlog outlived the periodic sync deadline. A turn
/// now covers one writer's window; the table is swept over `writers` turns.
#[test]
fn a_dispatcher_turn_reconciles_one_writer_window_not_the_whole_table() {
    use crate::capture::ChannelConfig;
    use crate::storage::StorageChannel;
    let budget = Budget::new()
        .memory_bytes(2048 * MIB)
        .sync_every(Duration::from_secs(1))
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(4096, 256));
    let channels = [StorageChannel {
        channel: ChannelConfig::new(1, 7, 1),
        topic: "t".into(),
        payload_encoding: "opaque".into(),
        schema: None,
    }];
    let derived = super::budget::derive(
        &budget,
        &[None; 32],
        &channels,
        &[crate::logger::output::Selection::files(vec![1])],
        &[Retention::ring(256 * MIB as u64)],
        super::budget::Extra::default(),
    )
    .unwrap();
    let window = derived.completion.window_records;
    assert_eq!(window, 8192);
    assert_eq!(derived.completion.reconcile_per_turn, window);
}

/// TASK-033 S3: health derivation on fixed inputs — a late first sync is
/// `SyncOverdue`, telemetry is Observed, Stale after two seconds, missing
/// before the first sample or after a poisoned lock, and a remote thread's
/// placement result is reported.
#[test]
fn health_reports_overdue_sync_telemetry_age_and_remote_placement() {
    use super::health::Shared;
    use super::{Degradation, OutputHealth};
    use crate::telemetry::{Observation, Sample, Unavailable};
    const S: u64 = 1_000_000_000;
    let overdue = Duration::from_secs(1);
    let shared = Shared::new(
        1,
        true,
        Duration::from_secs(1),
        crate::logger::WritePath::Dispatched,
        None,
    );
    let health = shared.health(S / 2, overdue);
    assert_eq!(health.state, HealthState::Running);
    assert_eq!(
        health.telemetry,
        Some(Observation::Unavailable(Unavailable::IncompleteWindow))
    );
    assert_eq!(health.affinity, None);

    // Never synced: lateness counts from session start.
    let health = shared.health(2 * S, overdue);
    assert_eq!(
        health.state,
        HealthState::Degraded(Degradation::SyncOverdue)
    );
    assert_eq!(
        health.outputs,
        [OutputHealth {
            since_sync: None,
            failed_records: 0,
            failed: false
        }]
    );
    shared.outputs[0].synced(2 * S);
    assert_eq!(shared.health(2 * S, overdue).state, HealthState::Running);

    let sample = Sample {
        session_id: 1,
        revision: 1,
        at_ns: 10 * S,
        epoch: 0,
        capture: Observation::Unavailable(Unavailable::IncompleteWindow),
        outputs: Observation::Unavailable(Unavailable::IncompleteWindow),
        required_outputs: Observation::Unavailable(Unavailable::IncompleteWindow),
    };
    let latest = shared.telemetry.as_ref().unwrap();
    *latest.lock().unwrap() = Some(sample);
    shared.outputs[0].synced(12 * S);
    assert_eq!(
        shared.health(12 * S, overdue).telemetry,
        Some(Observation::Observed(sample))
    );
    shared.outputs[0].synced(12 * S + 1);
    assert_eq!(
        shared.health(12 * S + 1, overdue).telemetry,
        Some(Observation::Stale(sample))
    );
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = latest.lock().unwrap();
        panic!("inject a poisoned telemetry lock");
    }));
    assert_eq!(
        shared.health(12 * S + 1, overdue).telemetry,
        Some(Observation::Unavailable(Unavailable::HistoryUnavailable))
    );

    #[cfg(feature = "remote")]
    {
        shared.placed(None);
        assert_eq!(shared.health(12 * S, overdue).affinity, None);
        shared.placed(Some(true));
        assert_eq!(shared.health(12 * S, overdue).affinity, Some(true));
        // A failed placement is not hidden by another thread's success.
        shared.placed(Some(false));
        shared.placed(Some(true));
        assert_eq!(shared.health(12 * S, overdue).affinity, Some(false));
    }
}

/// RV-137: a dead output must not stop rollback on later live outputs.
#[test]
#[cfg_attr(miri, ignore)]
fn event_rollback_reaches_live_outputs_after_a_disconnected_output() {
    use super::EventError;
    use super::event::EventWork;
    use std::sync::mpsc;
    let temp = Temp::new();
    let mut logger = start(&temp);
    logger.overdue = Duration::from_secs(5);
    let (dead, gone) = mpsc::channel();
    drop(gone);
    let (live, requests) = mpsc::channel();
    logger.events = vec![dead, live];
    let worker = std::thread::spawn(move || {
        let mut marks = Vec::new();
        while let Ok(request) = requests.recv_timeout(Duration::from_secs(5)) {
            match request {
                EventWork::Mark { reply, .. } => {
                    marks.push("mark");
                    let _ = reply.send(Ok(()));
                }
                EventWork::Release { reply, .. } => {
                    marks.push("release");
                    let _ = reply.send(Ok(()));
                    break;
                }
            }
        }
        marks
    });
    assert_eq!(logger.mark_event(), Err(EventError::Closing));
    assert_eq!(worker.join().unwrap(), ["mark", "release"]);
}

/// A failure reported before a dropped reply outranks Closing.
#[test]
#[cfg_attr(miri, ignore)]
fn event_failed_answer_outranks_a_disconnected_reply() {
    use super::EventError;
    use super::event::EventWork;
    use std::sync::mpsc;
    let temp = Temp::new();
    let mut logger = start(&temp);
    let (a, first) = mpsc::channel();
    let (b, second) = mpsc::channel();
    logger.events = vec![a, b];
    let worker = std::thread::spawn(move || {
        if let EventWork::Mark { reply, .. } = first.recv().unwrap() {
            reply.send(Err(EventError::Failed)).unwrap();
        }
        drop(second.recv().unwrap());
    });
    assert_eq!(
        logger.ask(|reply| EventWork::Mark {
            id: 1,
            at: 0,
            reply
        }),
        Err(EventError::Failed)
    );
    worker.join().unwrap();
}

/// Rollback is cleanup and must run even after a worker failure is observed.
#[test]
#[cfg_attr(miri, ignore)]
fn event_rollback_still_runs_after_the_worker_failed_flag() {
    use super::EventError;
    use super::event::EventWork;
    use std::sync::mpsc;
    let temp = Temp::new();
    let mut logger = start(&temp);
    logger.overdue = Duration::from_secs(5);
    let (sender, requests) = mpsc::channel();
    logger.events = vec![sender];
    let shared = logger.shared.clone();
    let worker = std::thread::spawn(move || {
        if let EventWork::Mark { reply, .. } = requests.recv().unwrap() {
            shared.worker_failed.store(true, Ordering::Release);
            reply.send(Err(EventError::Quota)).unwrap();
        }
        match requests.recv_timeout(Duration::from_secs(5)) {
            Ok(EventWork::Release { reply, .. }) => {
                let _ = reply.send(Ok(()));
                true
            }
            _ => false,
        }
    });
    assert_eq!(logger.mark_event(), Err(EventError::Quota));
    assert!(
        worker.join().unwrap(),
        "rollback skipped after worker failure"
    );
}

/// TASK-034 S2 (§22.2): `set_channel` once admission closed. `shutdown`
/// consumes the `Logger`, so the reachable closed state is a failed IO worker
/// (admission closed, host still answering): `Closing`. A dead host answers
/// nothing: `Failed`, without waiting for the deadline.
#[test]
// Real files, threads and the wall clock: outside Miri's isolation.
#[cfg_attr(miri, ignore)]
fn set_channel_reports_closing_after_an_io_failure_and_failed_without_a_host() {
    use super::{ConfigError, Level};
    let temp = Temp::new();
    let logger = start(&temp);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    assert_eq!(logger.set_channel(blob, Level::Warn, 1), Ok(2));
    logger.shared.inject.store(2, Ordering::Release);
    until_closing(&mut writer, blob, Duration::from_secs(5));
    assert_eq!(
        logger.set_channel(blob, Level::Error, 1),
        Err(ConfigError::Closing)
    );
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10));

    let temp = Temp::new();
    // A 30 s drop deadline (the bound on waiting for a host answer, plus the
    // report grace): "not awaited" is returning well inside it.
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(30))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .start()
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    logger.shared.inject.store(1, Ordering::Release);
    until_closing(&mut writer, blob, Duration::from_secs(5));
    // The host thread may still be unwinding; it never answers either way.
    let begun = Instant::now();
    assert_eq!(
        logger.set_channel(blob, Level::Error, 1),
        Err(ConfigError::Failed)
    );
    assert!(begun.elapsed() < Duration::from_secs(10));
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10));
}

#[test]
#[cfg_attr(miri, ignore)]
fn configuration_does_not_wait_for_the_held_writer_mutex() {
    let temp = Temp::new();
    let logger = start(&temp);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let held = logger.held.clone();
    let lock = held.writers.lock().unwrap();
    let result = std::thread::scope(|scope| {
        let (send, receive) = std::sync::mpsc::channel();
        let logger = &logger;
        scope.spawn(move || {
            let _ = send.send(logger.set_channel(blob, super::Level::Warn, 1));
        });
        // The call returns at once; ten seconds only bounds a failure (a mutex wait).
        let result = receive.recv_timeout(Duration::from_secs(10));
        drop(lock);
        result
    });
    assert_eq!(result.unwrap(), Ok(2));
    logger.shutdown(Duration::from_secs(5)).unwrap();
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_waiting_configuration_is_retained_and_additional_requests_are_busy() {
    for direct in [true, false] {
        use super::{Command, ConfigError, Level};
        use crate::control::config_update::ChannelPatch;
        let temp = Temp::new();
        let logger = builder(&temp).write_directly(direct).start().unwrap();
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let mut writer = logger.take_writer("control").unwrap();
        assert_eq!(logger.set_channel(blob, Level::Warn, 1), Ok(2));
        let request = |minimum_level| {
            let (reply, answer) = std::sync::mpsc::channel();
            logger
                .commands
                .as_ref()
                .unwrap()
                .send(Command::Configure {
                    channel: ChannelPatch {
                        channel_id: 1,
                        minimum_level,
                        sample_every: 1,
                    },
                    deadline: Instant::now() + Duration::from_secs(5),
                    reply,
                })
                .unwrap();
            answer
        };
        let first = request(Level::Error);
        let second = request(Level::Info);
        assert_eq!(
            second.recv_timeout(Duration::from_secs(1)).unwrap(),
            Err(ConfigError::Busy)
        );
        assert_eq!(writer.refresh(), 2);
        assert_eq!(first.recv_timeout(Duration::from_secs(1)).unwrap(), Ok(3));
        assert_eq!(writer.refresh(), 3);
        // An already expired queued request must never be posted later.
        let (reply, answer) = std::sync::mpsc::channel();
        logger
            .commands
            .as_ref()
            .unwrap()
            .send(Command::Configure {
                channel: ChannelPatch {
                    channel_id: 1,
                    minimum_level: Level::Trace,
                    sample_every: 1,
                },
                deadline: Instant::now() - Duration::from_secs(1),
                reply,
            })
            .unwrap();
        assert_eq!(
            answer.recv_timeout(Duration::from_secs(1)).unwrap(),
            Err(ConfigError::Busy)
        );
        assert_eq!(logger.set_channel(blob, Level::Error, 1), Ok(3));
        drop(writer);
        logger.shutdown(Duration::from_secs(5)).unwrap();
    }
}

/// H5 default path and the routes `resolve` derives (API §25.2, TASK-050
/// S1): without a selection a channel goes to every file output, or to the
/// network output when there is no file output; `outputs_named` can add the
/// network output, `outputs` cannot; the tracing channel follows the default.
#[cfg(feature = "remote")]
#[test]
fn routes_follow_the_default_path_and_named_selection() {
    use super::{ChannelOptions, NetworkOutput};
    use crate::adapters::remote::ServerConfig;
    use crate::routing::Route;

    struct Pose;
    impl super::Record for Pose {
        const SCHEMA: super::Schema = super::Schema::new(1, 1, "opaque");
        fn encode(&self, _: &mut [u8]) -> Result<usize, super::EncodeError> {
            Ok(0)
        }
    }
    let network = || {
        NetworkOutput::new(ServerConfig {
            enabled: true,
            ..Default::default()
        })
    };
    let budget = || {
        Budget::new()
            .memory_bytes(64 * MIB)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64))
    };
    let routes = |builder: super::LoggerBuilder| -> Vec<(Vec<u32>, Option<u32>)> {
        let resolved = builder.resolve().unwrap();
        let routing = &resolved.derived.routing;
        assert_eq!(
            routing.observer.as_ref().map(|o| o.id),
            Some(super::budget::NETWORK_OBSERVER)
        );
        routing
            .routes
            .iter()
            .map(
                |Route {
                     targets, observe, ..
                 }| (targets.clone(), *observe),
            )
            .collect()
    };
    let ring = Retention::ring(256 * MIB as u64);
    let dir = std::env::temp_dir();
    let mixed = Logger::builder()
        .budget(budget())
        .file_output_named("a", &dir, ring)
        .network_output("n", network())
        .file_output(&dir, ring)
        .channel::<Pose>("default")
        .channel_with::<Pose>("net", ChannelOptions::new().outputs_named(&["n"]))
        .channel_with::<Pose>("b+n", ChannelOptions::new().outputs_named(&["n", "a"]))
        .channel_with::<Pose>("index", ChannelOptions::new().outputs(&[1]))
        .writer("w");
    #[cfg(feature = "tracing-adapter")]
    let mixed = mixed.tracing("trace", ::tracing::Level::INFO, WriterQuota::small(8, 64));
    let mut expected = vec![
        (vec![1, 2], None),
        (vec![], Some(0)),
        (vec![1], Some(0)),
        (vec![2], None),
    ];
    if cfg!(feature = "tracing-adapter") {
        expected.push((vec![1, 2], None));
    }
    assert_eq!(routes(mixed), expected);

    let only = Logger::builder()
        .budget(budget())
        .network_output("n", network())
        .channel::<Pose>("default")
        .writer("w");
    assert_eq!(routes(only), vec![(vec![], Some(0))]);
}

/// TASK-050 S2 (MS-013 §5.4): a network output thread that dies is that
/// output's failure only. The host stops copying (later records count
/// `output_failed`), seals the hub so the item the thread took is
/// `abandoned`, reports `Degraded(OutputLosing)`, and files keep recording.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_network_thread_degrades_only_that_output() {
    use super::{ChannelOptions, Degradation, NetworkOutput};
    use crate::adapters::remote::ServerConfig;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(16, 64)),
        )
        .file_output_named("f", &temp.0, Retention::ring(256 * MIB as u64))
        .network_output(
            "n",
            NetworkOutput::new(ServerConfig {
                enabled: true,
                ..Default::default()
            }),
        )
        .channel_with::<[u8]>("both", ChannelOptions::new().outputs_named(&["f", "n"]))
        .writer("w")
        .start()
        .unwrap();
    let both = logger.channel::<[u8]>("both").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let mut send = |n: usize| {
        for _ in 0..n {
            while writer.try_log(both, &[7u8; 4][..]).is_err() {
                std::thread::yield_now();
            }
        }
    };
    let until = |what: &str, ok: &dyn Fn(&super::Health) -> bool| {
        let begun = Instant::now();
        loop {
            let health = logger.health();
            if ok(&health) {
                return health;
            }
            assert!(
                begun.elapsed() < Duration::from_secs(5),
                "{what}: {health:?}"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    send(1);
    until("first item taken", &|h| {
        h.network.as_ref().unwrap().ring.no_subscriber.records == 1
    });
    logger.shared.network_fault.store(true, Ordering::Release);
    send(1);
    let failed = until("output losing", &|h| {
        h.state == HealthState::Degraded(Degradation::OutputLosing)
            && h.network
                .as_ref()
                .is_some_and(|n| !n.stale && n.failed && n.ring.abandoned.records == 1)
    });
    let network = failed.network.unwrap();
    assert!(network.ring.is_conserved(), "{network:?}");
    assert_eq!(network.ring.ring_pending.records, 0);
    send(3);
    let later = until("output failed", &|h| {
        h.network.as_ref().unwrap().observed.output_failed.records == 3
    });
    assert!(later.outputs.iter().all(|o| !o.failed), "{later:?}");
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("files close")
    };
    // RV-263: failed while running, settled by the host, joined at once.
    assert!(report.is_success(), "{report:?}");
    let network = report.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed, "{network:?}");
    assert!(network.counts.ring.is_conserved());
    let loss = report.network_loss().unwrap();
    assert!(
        loss.records >= 1 + 1 + 3,
        "no_subscriber, abandoned, output_failed: {loss:?}"
    );
    assert!(!report.is_lossless());
}

// ---- TASK-050 S4 (MS-013 §5.9): shutdown verdicts from the publication
// cells, the deadline report, and the Closed condition per mode. Holds are
// per-logger test flags (deterministic hooks); every wait is bounded.

/// Shutdown deadline the held tests never wait out (TASK-052 S2-T): each
/// sets the real deadline with `expire_at` once the steps it does not hold
/// have ended, so no verdict depends on how fast the machine runs. Before,
/// a 3 s deadline assumed those steps (drain, last sync, `finish`) ended
/// within it, which loaded CI runners broke (runs `46424170470`·
/// `46431221064`·`48088465160`).
const LONG: Duration = Duration::from_secs(60);
/// Bound for waiting on a readiness condition or a report after the set
/// deadline; only a hang reaches it.
const BOUND: Duration = Duration::from_secs(30);

/// Once `ready` holds, make the shutdown deadline "now": a helper thread
/// waits for it (bounded) and returns the instant it set.
fn expire_when(
    shared: &std::sync::Arc<super::health::Shared>,
    ready: impl Fn(&super::health::Shared) -> bool + Send + 'static,
) -> std::thread::JoinHandle<Instant> {
    let shared = std::sync::Arc::clone(shared);
    std::thread::spawn(move || {
        let begun = Instant::now();
        while !ready(&shared) {
            assert!(begun.elapsed() < BOUND, "never ready");
            std::thread::sleep(Duration::from_millis(1));
        }
        let at = Instant::now();
        *shared.expire_at.lock().unwrap() = Some(at);
        at
    })
}
/// The report `arrived` after the deadline the test set `at`, and not at
/// the long one (REV-094 RV-375): recorded before joining the helper.
fn came_at_the_set_deadline(at: Instant, arrived: Instant) {
    assert!(arrived > at, "a report before the set deadline");
    assert!(
        arrived.saturating_duration_since(at) < BOUND,
        "the report waited for the long deadline"
    );
}
fn bits(a: &AtomicU64, mask: u64) -> bool {
    a.load(Ordering::Acquire) & mask == mask
}

/// Log a few records, then shut down while `hold` is set; the deadline
/// comes once `ready` holds. Release the hold once the first report
/// arrived and wait for `Closed`.
fn shutdown_held(
    logger: Logger,
    hold: impl Fn(&super::health::Shared, bool),
    ready: impl Fn(&super::health::Shared) -> bool + Send + 'static,
) -> (super::FacadeReport, super::FacadeReport) {
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    for _ in 0..8 {
        while writer.try_log(blob, &[7u8; 8][..]).is_err() {
            std::thread::yield_now();
        }
    }
    drop(writer);
    let shared = std::sync::Arc::clone(&logger.shared);
    hold(&shared, true);
    let expirer = expire_when(&shared, ready);
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    let at = expirer.join().unwrap();
    hold(&shared, false);
    let Ok(super::Shutdown::Incomplete { report, pending }) = first else {
        panic!("a held shutdown reports Incomplete first: {first:?}");
    };
    came_at_the_set_deadline(at, arrived);
    let Ok(super::Shutdown::Closed(last)) = pending.wait(BOUND) else {
        panic!("released, the shutdown closes");
    };
    (report, last)
}

/// RV-262: `finish` returned and its time was read, but the IO thread has
/// not written its cell at the deadline: the file verdict is unknown
/// (`files_late = None`, not settled), never a guessed failure. Released,
/// the publication time is before the deadline, so the final report
/// succeeds.
#[test]
#[cfg_attr(miri, ignore)]
fn a_cell_not_yet_written_at_the_deadline_leaves_the_verdict_open() {
    let temp = Temp::new();
    let (deadline_report, last) = shutdown_held(
        start(&temp),
        |s, on| {
            s.hold_io_cell
                .store(if on { u64::MAX } else { 0 }, Ordering::Release)
        },
        |s| bits(&s.io_reached, 1),
    );
    assert_eq!(deadline_report.files_late, None, "{deadline_report:?}");
    assert!(!deadline_report.files_settled());
    assert!(!deadline_report.files_complete());
    assert_eq!(last.files_late, Some(false), "{last:?}");
    assert!(last.files_settled() && last.is_success(), "{last:?}");
    assert!(last.files_closed_at.is_some());
}

/// RV-265: the cell is published before the deadline but the IO thread has
/// not ended: the deadline report already settles success (reclaiming is
/// separate), and `Closed` waits only for the join.
#[test]
#[cfg_attr(miri, ignore)]
fn a_published_cell_settles_success_before_the_thread_is_joined() {
    let temp = Temp::new();
    let (deadline_report, last) = shutdown_held(
        start(&temp),
        |s, on| s.hold_io_exit.store(on, Ordering::Release),
        |s| bits(&s.io_published, 1),
    );
    assert!(deadline_report.files_settled(), "{deadline_report:?}");
    assert!(deadline_report.files_complete(), "{deadline_report:?}");
    assert_eq!(deadline_report.files_late, Some(false));
    assert!(last.is_success(), "{last:?}");
}

/// RV-258/262: the core closed before the deadline but the last `finish`
/// returned after it: the final `Closed` is not a success (`files_late =
/// Some(true)`), and the deadline report left it open.
#[test]
#[cfg_attr(miri, ignore)]
fn a_publication_after_the_deadline_is_late_even_when_closed() {
    let temp = Temp::new();
    let (deadline_report, last) = shutdown_held(
        start(&temp),
        |s, on| s.hold_io_finish.store(on, Ordering::Release),
        |s| s.core_closed.load(Ordering::Acquire),
    );
    assert_eq!(deadline_report.files_late, None);
    assert!(!deadline_report.files_settled());
    assert_eq!(last.files_late, Some(true), "{last:?}");
    assert!(last.files_settled());
    assert!(!last.is_success() && !last.files_complete());
    assert!(last.core.is_success(), "the core itself closed in time");
}

/// The host stalls after the core closed (its turn is late): the deadline
/// passes while it is held, after the cell was published. Order checked
/// (REV-094 RV-375): the host is at its hold, the cell published, then the
/// deadline is set; no report comes before the host is released. Whatever
/// report the late turn sends first, it judges by the cell's publication
/// time, not by when it arrived.
#[test]
#[cfg_attr(miri, ignore)]
fn a_late_host_turn_does_not_change_the_verdict() {
    let temp = Temp::new();
    let logger = start(&temp);
    let shared = std::sync::Arc::clone(&logger.shared);
    shared.hold_host.store(true, Ordering::Release);
    let caller = std::thread::spawn(move || {
        let first = logger.shutdown(LONG);
        (first, Instant::now())
    });
    let expirer = expire_when(&shared, |s| {
        s.host_held.load(Ordering::Acquire) && bits(&s.io_published, 1)
    });
    let at = expirer.join().unwrap();
    assert!(!caller.is_finished(), "no report while the host is held");
    let released = Instant::now();
    shared.hold_host.store(false, Ordering::Release);
    let (first, arrived) = caller.join().unwrap();
    assert!(arrived > released && released > at);
    let report = match first {
        Ok(super::Shutdown::Closed(report)) => report,
        Ok(super::Shutdown::Incomplete { report, pending }) => {
            assert_eq!(report.files_late, Some(false), "{report:?}");
            let Ok(super::Shutdown::Closed(last)) = pending.wait(BOUND) else {
                panic!("closes");
            };
            last
        }
        other => panic!("{other:?}"),
    };
    assert!(report.is_success(), "{report:?}");
    assert_eq!(report.files_late, Some(false));
}

/// RV-265: an IO panic before `finish` fails its cell; the shutdown still
/// closes after the IO thread is joined, with the failure settled.
#[test]
#[cfg_attr(miri, ignore)]
fn an_io_panic_before_finish_settles_failure_and_still_closes() {
    let temp = Temp::new();
    let logger = start(&temp);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    logger.shared.inject.store(2, Ordering::Release);
    until_closing(&mut writer, blob, Duration::from_secs(5));
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes after the IO thread is joined");
    };
    assert!(report.io_failed && report.files_settled(), "{report:?}");
    assert_eq!(report.files_late, None);
    assert!(!report.files_complete() && !report.is_success());
}

/// RV-266 file-only mode: no network report, lossless = files complete.
#[test]
#[cfg_attr(miri, ignore)]
fn a_file_only_report_has_no_network_side() {
    let temp = Temp::new();
    let Shutdown::Closed(report) = start(&temp).shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes");
    };
    assert!(report.is_success() && report.files_settled());
    assert_eq!(report.files_late, Some(false));
    assert!(report.files_closed_at.is_some());
    assert_eq!(report.is_lossless(), report.files_complete());
    #[cfg(feature = "remote")]
    {
        assert!(report.network.is_none());
        assert!(report.network_loss().is_none());
    }
}

#[cfg(feature = "remote")]
fn network_only() -> Logger {
    use super::NetworkOutput;
    use crate::adapters::remote::ServerConfig;
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .network_output(
            "n",
            NetworkOutput::new(ServerConfig {
                enabled: true,
                ..Default::default()
            }),
        )
        .channel::<[u8]>("blob")
        .writer("control")
        .start()
        .unwrap()
}

/// RV-270 at shutdown: the network thread ended but the host cannot take
/// the hub's lock to seal. The deadline report says `finalized = false`; the
/// host retries every turn and closes once the lock is free.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_seal_that_cannot_take_the_lock_is_retried_after_the_deadline_report() {
    let logger = network_only();
    let hub = logger.shared.network.get().unwrap().hub.clone();
    let held = hub.shared.ledger_for_test();
    // The deadline comes once the host tried to seal and could not (REV-094
    // RV-376), not at a 300 ms the rest of the shutdown was assumed to fit.
    let expirer = expire_when(&logger.shared, |s| {
        s.core_closed.load(Ordering::Acquire)
            && s.network_seal_tries.load(Ordering::Acquire) >= 1
            && !s.network_sealed.load(Ordering::Acquire)
    });
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    came_at_the_set_deadline(expirer.join().unwrap(), arrived);
    let Ok(super::Shutdown::Incomplete { report, pending }) = first else {
        panic!("{first:?}");
    };
    let network = report.network.as_ref().unwrap();
    assert!(!network.finalized, "{network:?}");
    drop(held);
    let Ok(super::Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("closes once sealed");
    };
    let network = last.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed);
}

/// RV-263: the counts are final at the deadline but the network thread has
/// not ended. The deadline report is `finalized` and not `reclaimed`; until
/// it ends `wait` is `Unresponsive` (not a second Incomplete); then Closed.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_network_thread_not_yet_ended_keeps_the_shutdown_open_after_final_counts() {
    let logger = network_only();
    let shared = std::sync::Arc::clone(&logger.shared);
    shared.hold_network_exit.store(true, Ordering::Release);
    // The deadline comes once the network thread finished its work (TASK-052
    // S2-T), not after a 300 ms it was assumed to fit in; the host seals at
    // the deadline because the thread is held at its exit.
    let expirer = expire_when(&shared, |s| s.network_at_exit.load(Ordering::Acquire));
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    came_at_the_set_deadline(expirer.join().unwrap(), arrived);
    let Ok(super::Shutdown::Incomplete { report, pending }) = first else {
        panic!("{first:?}");
    };
    let network = report.network.as_ref().unwrap();
    assert!(network.finalized && !network.reclaimed, "{network:?}");
    let pending = match pending.wait(Duration::from_millis(200)) {
        Err(ShutdownError::Unresponsive(pending)) => pending,
        other => panic!("still reclaiming: {other:?}"),
    };
    shared.hold_network_exit.store(false, Ordering::Release);
    let Ok(super::Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("closes after the join");
    };
    let network = last.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed);
}

/// RV-258: a host that reports nothing within the deadline plus the report
/// grace returns `Unresponsive` at that bound; a later `wait` still gets the
/// result. (About six seconds: the deadline is one, the grace five.) This is
/// a timing contract, so the deadline is real; the host is made silent
/// wherever it is (TASK-052 S2-T): no deadline report (`hold_report`), and
/// once the core closed no turn (`hold_host`).
#[test]
#[cfg_attr(miri, ignore)]
fn an_unresponsive_host_returns_at_the_deadline_plus_the_grace() {
    let temp = Temp::new();
    let logger = start(&temp);
    let shared = std::sync::Arc::clone(&logger.shared);
    shared.hold_report.store(true, Ordering::Release);
    shared.hold_host.store(true, Ordering::Release);
    let deadline = Duration::from_secs(1);
    let begun = Instant::now();
    let pending = match logger.shutdown(deadline) {
        Err(ShutdownError::Unresponsive(pending)) => pending,
        other => panic!("{other:?}"),
    };
    let waited = begun.elapsed();
    let bound = deadline + super::REPORT_GRACE;
    // REV-094 RV-374: the channel receive itself was bounded by exactly the
    // deadline plus the grace (seen by the receiver injected at that call,
    // not by the clock), and the call really waited it out.
    assert_eq!(*shared.report_receive.bound.lock().unwrap(), Some(bound));
    assert!(waited >= bound, "{waited:?}");
    // Still silent about the deadline; once it runs, it closes.
    shared.hold_host.store(false, Ordering::Release);
    let Ok(super::Shutdown::Closed(last)) = pending.wait(BOUND) else {
        panic!("closes once the host runs");
    };
    assert!(last.core.is_success() && last.files_settled(), "{last:?}");
}

/// REV-094 RV-374: the report receive is bounded by the deadline plus the
/// grace, and a receive that times out becomes `Unresponsive`; without real
/// time: the injected receiver records the bound it was given and times out
/// at once. The returned handle's real receive is the unresponsive-host
/// test's (RV-377).
#[test]
#[cfg_attr(miri, ignore)]
fn a_report_receive_that_times_out_returns_unresponsive() {
    let temp = Temp::new();
    let logger = start(&temp);
    let shared = std::sync::Arc::clone(&logger.shared);
    shared
        .report_receive
        .time_out
        .store(true, Ordering::Release);
    let deadline = Duration::from_secs(7);
    let pending = match logger.shutdown(deadline) {
        Err(ShutdownError::Unresponsive(pending)) => pending,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        *shared.report_receive.bound.lock().unwrap(),
        Some(deadline + super::REPORT_GRACE)
    );
    // Cleanup, not a check (RV-377): finish the shutdown before the
    // directory goes. A thread delayed past the deadline gets `Incomplete`
    // first, so either report is waited through.
    shared
        .report_receive
        .time_out
        .store(false, Ordering::Release);
    let mut pending = pending;
    loop {
        match pending.wait(BOUND) {
            Ok(super::Shutdown::Closed(_)) => break,
            Ok(super::Shutdown::Incomplete { pending: rest, .. }) => pending = rest,
            Err(error) => panic!("{error:?}"),
        }
    }
}

/// Two file outputs on two IO threads (RV-265).
fn start_two(temp: &Temp) -> Logger {
    let a = temp.0.join("a");
    let b = temp.0.join("b");
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64))
                .io_threads(2),
        )
        .file_output(&a, Retention::ring(256 * MIB as u64))
        .file_output(&b, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .start()
        .unwrap()
}

/// RV-265: of two IO threads one has not written its cell at the deadline:
/// the verdict stays open (`None`), even though the other published.
#[test]
#[cfg_attr(miri, ignore)]
fn one_late_io_thread_of_two_leaves_the_verdict_open() {
    let temp = Temp::new();
    let (deadline_report, last) = shutdown_held(
        start_two(&temp),
        |s, on| {
            s.hold_io_cell
                .store(if on { 0b10 } else { 0 }, Ordering::Release)
        },
        |s| bits(&s.io_reached, 0b10) && bits(&s.io_published, 0b01),
    );
    assert_eq!(deadline_report.files_late, None, "{deadline_report:?}");
    assert!(!deadline_report.files_settled());
    assert!(last.is_success() && last.files_settled(), "{last:?}");
}

/// RV-265: one of an IO thread's outputs fails its final publication: that
/// thread's cell fails, the file side fails, and the shutdown still closes.
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_publication_of_one_output_fails_the_files_side() {
    let temp = Temp::new();
    let logger = start_two(&temp);
    logger.shared.fail_finish.store(2, Ordering::Release);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes");
    };
    assert!(report.io_failed && report.files_settled(), "{report:?}");
    assert_eq!(report.files_late, None);
    assert!(report.files_closed_at.is_none());
    assert!(!report.is_success() && !report.is_lossless());
}

/// RV-600: at the deadline every record is synchronized and the last file is
/// not published. A report that says the file side failed names the records;
/// one that only waits for the publication names none on the direct path.
#[test]
#[cfg_attr(miri, ignore)]
fn a_deadline_report_names_records_by_the_failure_it_says() {
    for (direct, fails) in [(false, false), (false, true), (true, false), (true, true)] {
        let temp = Temp::new();
        let logger = builder(&temp).write_directly(direct).start().unwrap();
        logger
            .shared
            .fail_finish
            .store(u64::from(fails), Ordering::Release);
        let (report, last) = shutdown_held(
            logger,
            |s, on| {
                if fails {
                    s.hold_io_cell.store(u64::from(on), Ordering::Release);
                } else {
                    s.hold_io_finish.store(on, Ordering::Release);
                }
            },
            move |s| match fails {
                true => bits(&s.io_reached, 1),
                false => s.core_closed.load(Ordering::Acquire),
            },
        );
        let all = [crate::completion::ProducerRange {
            producer_id: 0,
            first: 1,
            last: 8,
        }];
        assert_eq!((report.io_failed, last.io_failed), (fails, fails));
        assert!(!report.core.sync_failed, "{report:?}");
        assert_eq!(report.files_settled(), fails, "{report:?}");
        let named = if direct && !fails {
            &all[..0]
        } else {
            &all[..]
        };
        assert_eq!(report.unconfirmed, named, "direct {direct}, fails {fails}");
        // Published after the deadline is no success either.
        assert!(!last.is_success() && last.files_settled(), "{last:?}");
        assert_eq!(last.unconfirmed, named, "direct {direct}, fails {fails}");
    }
}

/// RV-301: of two IO threads, one ends without writing its cell (the host's
/// backup CAS makes it `Failed`) while the other's cell is held. One failed
/// cell settles the file side as failed at the deadline, the held one
/// notwithstanding.
#[test]
#[cfg_attr(miri, ignore)]
fn a_backup_failed_cell_settles_failure_while_another_is_pending() {
    let temp = Temp::new();
    let logger = start_two(&temp);
    logger.shared.skip_io_cell.store(0b01, Ordering::Release);
    let (deadline_report, last) = shutdown_held(
        logger,
        |s, on| {
            s.hold_io_cell
                .store(if on { 0b10 } else { 0 }, Ordering::Release)
        },
        |s| bits(&s.io_backup, 0b01) && bits(&s.io_reached, 0b10),
    );
    assert!(deadline_report.files_settled(), "{deadline_report:?}");
    assert!(deadline_report.io_failed && !deadline_report.is_success());
    assert!(
        last.io_failed && last.files_settled() && !last.is_success(),
        "{last:?}"
    );
}

/// RV-301: a panic in the IO thread's cleanup after its last `finish`
/// (releasing event windows) still ends in a `Failed` cell: the shutdown
/// closes with the file side failed instead of the worker failing.
#[test]
#[cfg_attr(miri, ignore)]
fn a_panic_in_the_io_cleanup_fails_the_files_and_still_closes() {
    let temp = Temp::new();
    let logger = start(&temp);
    logger.shared.inject.store(3, Ordering::Release);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("closes");
    };
    assert!(report.io_failed && report.worker_failed, "{report:?}");
    assert!(report.files_settled() && !report.is_success());
}

/// RV-294: a listener holding the hub's lock cannot keep the host from its
/// deadline report. With a `remote()` tap the host stops the listener after
/// the files closed; the streams are ended once the lock is free.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_listener_holding_the_hub_lock_does_not_delay_the_deadline_report() {
    use crate::adapters::remote::ServerConfig;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote(ServerConfig {
            enabled: true,
            ..Default::default()
        })
        .start()
        .unwrap();
    let hub = logger.shared.listener_hub.get().unwrap().clone();
    let held = hub.shared.ledger_for_test();
    // The deadline comes once the files are published (TASK-052 S2-T).
    let expirer = expire_when(&logger.shared, |s| bits(&s.io_published, 1));
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    let Ok(Shutdown::Incomplete { report, pending }) = first else {
        panic!("the deadline report, not Unresponsive: {first:?}");
    };
    // Blocked on the lock it would wait out the long deadline instead.
    came_at_the_set_deadline(expirer.join().unwrap(), arrived);
    assert!(
        report.files_settled() && report.files_complete(),
        "{report:?}"
    );
    drop(held);
    let Ok(Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("closes once the lock is free");
    };
    assert!(last.is_success(), "{last:?}");
}

/// RV-294 (follow-up): a thread holding only the hub's stream registry (a
/// lookup) cannot keep the host from its deadline report either — neither
/// when it stops a `remote()` tap nor when it seals a network output.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_held_stream_registry_does_not_delay_the_deadline_report() {
    use crate::adapters::remote::ServerConfig;
    let temp = Temp::new();
    let tap = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote(ServerConfig {
            enabled: true,
            ..Default::default()
        })
        .start()
        .unwrap();
    for (logger, network) in [(tap, false), (network_only(), true)] {
        let hub = logger.shared.listener_hub.get().unwrap().clone();
        let held = hub.shared.registry_for_test();
        // The deadline comes once the core closed and any file published.
        let files = if network { 0 } else { 1 };
        let expirer = expire_when(&logger.shared, move |s| {
            s.core_closed.load(Ordering::Acquire) && bits(&s.io_published, files)
        });
        let first = logger.shutdown(LONG);
        let arrived = Instant::now();
        came_at_the_set_deadline(expirer.join().unwrap(), arrived);
        let Ok(Shutdown::Incomplete { report, pending }) = first else {
            panic!("the deadline report, not Unresponsive: {first:?}");
        };
        if network {
            assert!(!report.network.as_ref().unwrap().finalized, "{report:?}");
        }
        drop(held);
        let Ok(Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
            panic!("closes once the registry is free");
        };
        assert!(last.is_success(), "{last:?}");
    }
}

/// RV-299: the network thread fails while waiting for the subscribers'
/// ACKs after the stop request. The final report says the output failed.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_network_failure_while_finishing_is_reported() {
    use crate::adapters::remote::{OverflowPolicy, SubscriptionFilter};
    let logger = network_only();
    let hub = logger.shared.listener_hub.get().unwrap().clone();
    // A subscriber that never reads: its copies stay queued.
    let silent = hub
        .subscribe(
            "127.0.0.1:9".parse().unwrap(),
            SubscriptionFilter {
                channel: None,
                minimum_level: crate::capture::Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            4,
            4096,
            Duration::from_secs(10),
            false,
        )
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    while writer.try_log(blob, &[7u8; 8][..]).is_err() {
        std::thread::yield_now();
    }
    drop(writer);
    let begun = Instant::now();
    while hub.counts().totals.in_queue.records == 0 {
        assert!(begun.elapsed() < Duration::from_secs(10), "never queued");
        std::thread::sleep(Duration::from_millis(1));
    }
    // Idle with an empty ring, the fault fires only in the ACK wait.
    logger.shared.network_fault.store(true, Ordering::Release);
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    let Shutdown::Closed(report) = shutdown else {
        panic!("closes: {shutdown:?}");
    };
    let network = report.network.as_ref().unwrap();
    assert!(network.counts.failed, "{report:?}");
    assert!(network.finalized && network.reclaimed);
    assert_eq!(network.counts.subscriptions.cut.records, 1, "{report:?}");
    assert!(!report.is_lossless());
    drop(silent);
}

// ---- TASK-050 S5: the loss file (MS-013 C1, Human option A).

#[cfg(feature = "remote")]
fn with_loss_file(path: &std::path::Path, max_bytes: u64) -> super::LoggerBuilder {
    use super::NetworkOutput;
    use crate::adapters::remote::ServerConfig;
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .network_output(
            "n",
            NetworkOutput::new(ServerConfig {
                enabled: true,
                ..Default::default()
            })
            .loss_file(path, max_bytes),
        )
        .channel::<[u8]>("blob")
        .writer("control")
}

#[cfg(feature = "remote")]
fn log_spread(logger: &Logger, records: usize, every: Duration) {
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    for _ in 0..records {
        while writer.try_log(blob, &[1u8; 8][..]).is_err() {
            std::thread::yield_now();
        }
        std::thread::sleep(every);
    }
}

#[cfg(feature = "remote")]
fn lines(path: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[cfg(feature = "remote")]
fn field(line: &str, name: &str) -> u64 {
    let key = format!("\"{name}\":");
    let at = line.find(&key).unwrap() + key.len();
    line[at..]
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// The loss file holds the header and time intervals whose records add up
/// to the report's loss of that cause (here `no_subscriber`: no one
/// subscribed); nothing was merged or dropped.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn the_loss_file_sums_to_the_reported_loss() {
    let temp = Temp::new();
    let path = temp.0.join("loss.jsonl");
    let logger = with_loss_file(&path, 1 << 20).start().unwrap();
    assert!(
        logger.directories().is_empty(),
        "the loss file is not an output"
    );
    log_spread(&logger, 40, Duration::from_millis(5));
    let health = logger.health().network.unwrap();
    assert_eq!(health.loss_file_coarsened, Some(0));
    assert_eq!(health.loss_file_dropped, Some(0));
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes");
    };
    let network = report.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed);
    let lost = network.counts.ring.no_subscriber.records;
    assert_eq!(lost, 40);
    let lines = lines(&path);
    assert!(
        lines[0].contains("\"format\":\"dot-logger.loss.v1\""),
        "{lines:?}"
    );
    let intervals = &lines[1..];
    assert!(!intervals.is_empty());
    assert!(
        intervals
            .iter()
            .all(|l| l.contains("\"cause\":\"no_subscriber\""))
    );
    let sum: u64 = intervals.iter().map(|l| field(l, "records")).sum();
    assert_eq!(sum, lost, "{intervals:?}");
    for l in intervals {
        assert!(field(l, "end_unix_ns") >= field(l, "start_unix_ns"));
    }
}

/// A write error stops the summary and degrades only that output: Health
/// reports `OutputLosing` and the intervals as dropped; the logger runs on.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_loss_file_write_error_degrades_the_output() {
    use super::Degradation;
    let temp = Temp::new();
    let logger = with_loss_file(&temp.0.join("loss.jsonl"), 1 << 20)
        .start()
        .unwrap();
    logger.shared.loss_hooks.fail.store(true, Ordering::Release);
    log_spread(&logger, 20, Duration::from_millis(5));
    let begun = Instant::now();
    loop {
        let h = logger.health();
        if h.state == HealthState::Degraded(Degradation::OutputLosing) {
            assert!(h.network.unwrap().loss_file_dropped.unwrap() > 0);
            break;
        }
        assert!(begun.elapsed() < Duration::from_secs(5), "{h:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes");
    };
    assert!(report.is_success(), "no file output to fail: {report:?}");
}

/// A writer stuck on its disk keeps the network side unreclaimed: the
/// deadline report is Incomplete (`finalized`, not `reclaimed`), and the
/// shutdown closes once the writer runs (MS-013 §5.9 `loss_file` 막힘).
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_stuck_loss_file_writer_delays_only_reclaiming() {
    let temp = Temp::new();
    let logger = with_loss_file(&temp.0.join("loss.jsonl"), 1 << 20)
        .start()
        .unwrap();
    log_spread(&logger, 5, Duration::from_millis(5));
    let shared = std::sync::Arc::clone(&logger.shared);
    shared.loss_hooks.hold.store(true, Ordering::Release);
    // The deadline comes once the counts are final (hub sealed) and only the
    // held writer's reclaiming is left (REV-094 RV-376).
    let expirer = expire_when(&shared, |s| s.network_sealed.load(Ordering::Acquire));
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    came_at_the_set_deadline(expirer.join().unwrap(), arrived);
    let Ok(Shutdown::Incomplete { report, pending }) = first else {
        panic!("{first:?}");
    };
    let network = report.network.as_ref().unwrap();
    assert!(network.finalized && !network.reclaimed, "{network:?}");
    shared.loss_hooks.hold.store(false, Ordering::Release);
    let Ok(Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("closes once the writer ends");
    };
    assert!(last.network.as_ref().unwrap().reclaimed);
}

/// MS-013 §5.10: the loss file adds its buffers to the control partition
/// and its writer's stack to the worker partition; a `max_bytes` below the
/// minimum is an invalid budget and an uncreatable file fails `start()`.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn the_loss_file_is_planned_and_validated() {
    use super::{NetworkOutput, StartError};
    use crate::adapters::remote::ServerConfig;
    let temp = Temp::new();
    let path = temp.0.join("loss.jsonl");
    let with = with_loss_file(&path, 1 << 20).plan().unwrap();
    let without = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .network_output(
            "n",
            NetworkOutput::new(ServerConfig {
                enabled: true,
                ..Default::default()
            }),
        )
        .channel::<[u8]>("blob")
        .writer("control")
        .plan()
        .unwrap();
    assert_eq!(
        with.memory.worker_bytes - without.memory.worker_bytes,
        super::budget::STACK_BYTES
    );
    assert!(with.memory.control_bytes > without.memory.control_bytes);
    assert!(matches!(
        with_loss_file(&path, 1023).plan(),
        Err(StartError::InvalidBudget)
    ));
    assert!(matches!(
        with_loss_file(&temp.0.join("missing").join("loss.jsonl"), 1 << 20).start(),
        Err(StartError::Io(_))
    ));
    assert!(!path.exists(), "plan() writes nothing");
}

// ---- TASK-052 S1 (MS-013 §5.6, API §25.4): the transmit switch on the real
// host. The command table itself is covered in `switch_tests.rs`.

#[cfg(feature = "remote")]
fn switched(enabled: bool, file: Option<&Temp>) -> Logger {
    use super::{ChannelOptions, NetworkOutput};
    use crate::adapters::remote::ServerConfig;
    let mut builder = Logger::builder().budget(
        Budget::new()
            .memory_bytes(64 * MIB)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64)),
    );
    if let Some(temp) = file {
        builder = builder.file_output_named("f", &temp.0, Retention::ring(256 * MIB as u64));
    }
    builder
        .network_output(
            "n",
            NetworkOutput::new(ServerConfig {
                enabled: true,
                ..Default::default()
            })
            .enabled(enabled),
        )
        .channel_with::<[u8]>("blob", ChannelOptions::new().outputs_named(&["n"]))
        .writer("control")
        .start()
        .unwrap()
}

#[cfg(feature = "remote")]
fn until_health(logger: &Logger, what: &str, ok: impl Fn(&super::Health) -> bool) {
    let begun = Instant::now();
    loop {
        let health = logger.health();
        if ok(&health) {
            return;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "{what}: {health:?}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(feature = "remote")]
fn quiet_switch_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !info.to_string().contains("injected switch host panic") {
                previous(info);
            }
        }));
    });
}

/// Off copies nothing (`switched_off`); on copies from the receipt's
/// boundary: the records taken before it were all switched off, the first
/// record after it is at least the boundary. Same-state requests answer
/// with the current epoch and change nothing.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn the_switch_copies_from_its_boundary_and_counts_switched_off() {
    use super::Logged;
    let logger = switched(false, None);
    let start = logger.output_state("n").unwrap();
    assert_eq!(
        (
            start.epoch,
            start.enabled,
            start.subscribers,
            start.producers
        ),
        (0, false, 0, 1),
        "one writer, one producer"
    );
    assert_eq!((start.late_returns, start.max_late), (0, Duration::ZERO));
    // A zero deadline makes no command (RV-363).
    assert_eq!(
        logger.set_output_enabled("n", false, Duration::ZERO, &mut []),
        Err(super::SwitchError::Timeout)
    );
    assert_eq!(logger.output_state("n").unwrap().epoch, 0);
    let mut on_boundary = vec![0; start.producers];
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    let mut log = || loop {
        if let Ok(Logged::Accepted(receipt)) = writer.try_log(blob, &[3u8; 8][..]) {
            return receipt;
        }
        std::thread::yield_now();
    };
    for _ in 0..5 {
        log();
    }
    let observed = |h: &super::Health| h.network.as_ref().unwrap().observed;
    until_health(&logger, "five off", |h| {
        observed(h).switched_off.records == 5
    });

    let on = logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut on_boundary)
        .unwrap();
    assert_eq!((on.epoch, on.changed), (1, true));
    let producer = log();
    let p = producer.producer_id as usize;
    assert_eq!(on_boundary[p], 6, "records 1..=5 were taken while off");
    assert!(producer.accepted_seq >= on_boundary[p]);
    for _ in 0..2 {
        log();
    }
    until_health(&logger, "three copied", |h| observed(h).copied.records == 3);

    let same = logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut [])
        .unwrap();
    assert_eq!((same.epoch, same.changed), (1, false));
    let mut off_boundary = vec![0; start.producers];
    let off = logger
        .set_output_enabled("n", false, Duration::from_secs(5), &mut off_boundary)
        .unwrap();
    assert_eq!((off.epoch, off.changed), (2, true));
    assert!(off.at_ns > on.at_ns, "monotonic since the logger started");
    assert_eq!(off_boundary[p], 9);
    for _ in 0..2 {
        log();
    }
    until_health(&logger, "two more off", |h| {
        let o = observed(h);
        o.switched_off.records == 7 && o.copied.records == 3 && o.is_conserved()
    });
    let state = logger.output_state("n").unwrap();
    assert_eq!((state.epoch, state.enabled), (2, false));
    drop(writer);
    logger.shutdown(Duration::from_secs(5)).unwrap();
}

/// Only the network output has a switch: file output names, unknown names,
/// file-only loggers and the `remote()` tap answer `NotFound` / `None`.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn names_other_than_the_network_output_have_no_switch() {
    use super::SwitchError;
    use crate::adapters::remote::ServerConfig;
    let temp = Temp::new();
    let mixed = switched(true, Some(&temp));
    for name in ["f", "x", ""] {
        assert_eq!(
            mixed.set_output_enabled(name, false, Duration::from_secs(1), &mut []),
            Err(SwitchError::NotFound),
            "{name:?}"
        );
        assert_eq!(mixed.output_state(name), None);
    }
    assert!(mixed.output_state("n").is_some_and(|s| s.enabled));
    mixed.shutdown(Duration::from_secs(5)).unwrap();

    let files = Temp::new();
    let tap = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&files.0, Retention::ring(256 * MIB as u64))
        .remote(ServerConfig {
            enabled: true,
            ..Default::default()
        })
        .channel::<[u8]>("blob")
        .writer("control")
        .start()
        .unwrap();
    for logger in [tap, start(&files)] {
        assert_eq!(
            logger.set_output_enabled("file#1", false, Duration::from_secs(1), &mut []),
            Err(SwitchError::NotFound)
        );
        assert_eq!(logger.output_state("file#1"), None);
        logger.shutdown(Duration::from_secs(5)).unwrap();
    }
}

/// A host stalled right after committing: the caller gets `Committed` at
/// the deadline plus the grace, the host resumes and applies it once, and
/// `switch_status` reports the receipt.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_committed_command_is_applied_once_when_the_host_resumes() {
    use super::switch::{Act, At};
    use super::{SwitchError, SwitchStatus};
    let logger = switched(true, None);
    let switch = logger.shared.switch.get().unwrap();
    switch.arm(At::AfterCommit, Act::Pause);
    // A 30 s deadline that the test makes pass once the host is known to be
    // stalled after its commit (the caller's clock moves 30 s ahead), so the
    // host's commit does not race a short real deadline. The grace is then
    // waited in real time: the call began at least that long before it
    // returned (a lower bound; there is no upper one to miss on a slow runner).
    let (result, elapsed) = std::thread::scope(|scope| {
        let caller = scope.spawn(|| {
            let begun = Instant::now();
            let result = logger.set_output_enabled("n", false, Duration::from_secs(30), &mut []);
            (result, begun.elapsed())
        });
        switch.wait_paused();
        switch.hooks.ahead.store(
            u64::try_from(Duration::from_secs(30).as_nanos()).unwrap(),
            Ordering::Relaxed,
        );
        caller.join().unwrap()
    });
    switch.hooks.ahead.store(0, Ordering::Relaxed);
    let Err(SwitchError::Committed { id, epoch: 1 }) = result else {
        panic!("{result:?}")
    };
    assert!(elapsed >= super::switch::GRACE, "{elapsed:?}");
    assert_eq!(
        logger.switch_status(id, &mut []).unwrap(),
        SwitchStatus::Committed
    );
    assert_eq!(logger.output_state("n").unwrap().epoch, 0);
    // RV-339: the receipt's time is when the change took effect, after the
    // stall, not when the host decided.
    let released_ns = logger.take_writer("control").unwrap().now_ns();
    switch.release(false);
    let begun = Instant::now();
    let receipt = loop {
        if let SwitchStatus::Applied(r) = logger.switch_status(id, &mut []).unwrap() {
            break r;
        }
        assert!(begun.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!((receipt.epoch, receipt.changed), (1, true));
    assert!(
        receipt.at_ns >= released_ns,
        "{} < {released_ns}",
        receipt.at_ns
    );
    let state = logger.output_state("n").unwrap();
    assert_eq!((state.epoch, state.enabled), (1, false));
    logger.shutdown(Duration::from_secs(5)).unwrap();
}

/// The host dies after committing and before publishing the epoch:
/// `HostFailed { id, epoch }`, the epoch stays below it, the logger reports
/// the worker failure, and later commands fail without effect.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_host_that_dies_before_publishing_reports_host_failed() {
    use super::switch::{Act, At};
    use super::{SwitchError, SwitchStatus};
    quiet_switch_panics();
    let logger = switched(true, None);
    logger
        .shared
        .switch
        .get()
        .unwrap()
        .arm(At::BeforeEpoch, Act::Panic);
    let begun = Instant::now();
    // A 30 s deadline; "no wait for it" is returning inside ten seconds.
    let result = logger.set_output_enabled("n", false, Duration::from_secs(30), &mut []);
    let Err(SwitchError::HostFailed { id, epoch: 1 }) = result else {
        panic!("{result:?}")
    };
    assert!(
        begun.elapsed() < Duration::from_secs(10),
        "no wait for the deadline"
    );
    assert!(logger.worker_failed());
    assert_eq!(
        logger.switch_status(id, &mut []).unwrap(),
        SwitchStatus::HostFailed
    );
    assert_eq!(logger.output_state("n").unwrap().epoch, 0);
    let begun = Instant::now();
    assert_eq!(
        logger.set_output_enabled("n", true, Duration::from_secs(30), &mut []),
        Err(SwitchError::WorkerFailed)
    );
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(matches!(
        logger.shutdown(Duration::from_secs(5)),
        Err(ShutdownError::WorkerFailed)
    ));
}

/// An IO thread panic sets only `worker_failed`; the host lives on, so a
/// command the host already committed is applied, and new ones are
/// `Closing` (RV-261).
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn after_an_io_failure_new_commands_are_closing_and_a_committed_one_applies() {
    use super::SwitchError;
    use super::switch::{Act, At};
    let temp = Temp::new();
    let logger = switched(true, Some(&temp));
    let switch = logger.shared.switch.get().unwrap();
    switch.arm(At::AfterCommit, Act::Pause);
    std::thread::scope(|scope| {
        let caller =
            scope.spawn(|| logger.set_output_enabled("n", false, Duration::from_secs(5), &mut []));
        switch.wait_paused();
        logger.shared.inject.store(2, Ordering::Release);
        let begun = Instant::now();
        while !logger.worker_failed() {
            assert!(begun.elapsed() < Duration::from_secs(5), "IO thread panic");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(30));
        switch.release(false);
        let receipt = caller.join().unwrap().unwrap();
        assert_eq!((receipt.epoch, receipt.changed), (1, true));
    });
    assert_eq!(
        logger.set_output_enabled("n", true, Duration::from_secs(5), &mut []),
        Err(SwitchError::Closing)
    );
    assert_eq!(logger.output_state("n").unwrap().epoch, 1);
    drop(logger);
}

/// TASK-052 S2: a change's marker goes through the real ring and network
/// thread to a marker stream: in its place among the records (an OFF
/// marker after the last record copied before it, an ON marker before the
/// first after it), with the receipt's epoch, time and boundary. A stream
/// joining later starts from the ring position (MS-013 §5.6).
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_switch_marker_reaches_a_marker_stream_in_its_place() {
    use crate::adapters::remote::{Event, OverflowPolicy, Subscription, SubscriptionFilter};
    /// `Ok((epoch, enabled, at_ns, boundary))` for a marker, `Err(first
    /// payload byte)` for a record; waits for the network thread.
    fn take(s: &Subscription) -> Result<(u64, bool, u64, Vec<u64>), u8> {
        let begun = Instant::now();
        loop {
            match s.next(std::task::Waker::noop()).unwrap() {
                Some(Event::Marker {
                    epoch,
                    enabled,
                    at_ns,
                    boundary,
                    ..
                }) => {
                    return Ok((
                        epoch,
                        enabled,
                        at_ns,
                        crate::adapters::remote::unpack_boundary(&boundary),
                    ));
                }
                Some(Event::Chunk(c)) => return Err(c.data[0]),
                Some(_) => {}
                None => {
                    assert!(begun.elapsed() < Duration::from_secs(10), "nothing came");
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    let logger = switched(true, None);
    let hub = logger.shared.listener_hub.get().unwrap().clone();
    let join = || {
        hub.subscribe(
            "127.0.0.1:9".parse().unwrap(),
            SubscriptionFilter {
                channel: None,
                minimum_level: crate::capture::Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            16,
            4096,
            Duration::from_secs(10),
            true,
        )
        .unwrap()
    };
    let stream = join();
    let producers = logger.output_state("n").unwrap().producers;
    assert_eq!(
        take(&stream),
        Ok((0, true, 0, vec![0; producers])),
        "start state"
    );
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    // A refusing ingress fails the test in finite time (RV-370).
    let mut log = |byte: u8| {
        let begun = Instant::now();
        while writer.try_log(blob, &[byte; 4][..]).is_err() {
            assert!(begun.elapsed() < Duration::from_secs(10), "ingress refused");
            std::thread::yield_now();
        }
    };
    // The cutoff is the dispatcher's copy (MS-013 §5.6): record 1 is seen
    // copied before the switch, so it is on the ON side for sure.
    log(1);
    assert_eq!(take(&stream), Err(1));
    let wakes = || logger.shared.network_wakes.load(Ordering::Relaxed);
    let before = wakes();
    let mut off_boundary = vec![0; producers];
    let off = logger
        .set_output_enabled("n", false, Duration::from_secs(5), &mut off_boundary)
        .unwrap();
    // RV-368: the OFF marker alone wakes the network thread; no record
    // follows it yet, so no copy could.
    let begun = Instant::now();
    while wakes() == before {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "the marker woke nothing"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    log(2);
    // Dispatched while off: not copied (and not after the ON below).
    until_health(&logger, "record 2 off", |h| {
        h.network.as_ref().unwrap().observed.switched_off.records == 1
    });
    // The stream's one control place: the OFF marker goes out before the
    // next change, or the stream ends with `MarkerOverflow`.
    assert_eq!(
        take(&stream),
        Ok((1, false, off.at_ns, off_boundary)),
        "the OFF marker, after record 1"
    );
    let mut on_boundary = vec![0; producers];
    let on = logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut on_boundary)
        .unwrap();
    log(3);
    assert_eq!(
        take(&stream),
        Ok((2, true, on.at_ns, on_boundary.clone())),
        "the ON marker, before record 3"
    );
    assert_eq!(take(&stream), Err(3), "record 2 was logged while off");
    let late = join();
    assert_eq!(
        take(&late),
        Ok((2, true, on.at_ns, on_boundary)),
        "a later stream starts from the ring position"
    );
    drop(writer);
    drop((stream, late));
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// K11 (TASK-056 S2): a record the host copied wakes the network thread; it
/// is not found by the thread's fallback wait. The fallback wait (one second
/// in a product build) is made effectively endless (`network_no_fallback`),
/// so a record can only be taken if the host woke the thread: a missing wake
/// leaves the record in the ring and the test fails at its bound. Nothing
/// here measures how fast the wake was; the integration test in
/// `dot-logger-client` (`tc_015_network.rs`) keeps the time view.
///
/// The thread's first park may have begun before the hook was set (its old,
/// short fallback), so a first record is taken through either path; every
/// later park reads the hook, so rounds 1..=3 can only be wakes. Each round
/// also counts one more host wake (`network_wakes`).
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn a_copied_record_wakes_the_network_thread_without_its_fallback_wait() {
    let logger = switched(true, None);
    logger
        .shared
        .network_no_fallback
        .store(true, Ordering::Release);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    let taken = |h: &super::Health| h.network.as_ref().unwrap().ring.no_subscriber.records;
    let mut log = |byte: u8| {
        let begun = Instant::now();
        while writer.try_log(blob, &[byte; 4][..]).is_err() {
            assert!(begun.elapsed() < Duration::from_secs(10), "ingress refused");
            std::thread::yield_now();
        }
    };
    // Priming: this record is taken by a wake or by the one fallback park
    // that may have begun before the hook; after it the thread parks again.
    log(0);
    until_health(&logger, "primed", |h| taken(h) == 1);
    let wakes = || logger.shared.network_wakes.load(Ordering::Relaxed);
    let parked = || logger.shared.network_parked.load(Ordering::SeqCst);
    for round in 1..=3_u64 {
        // RV-405: the thread took the last record and is parked again (the
        // flag is cleared before each take), so only a wake can deliver the
        // next one.
        let begun = Instant::now();
        while !parked() {
            assert!(begun.elapsed() < Duration::from_secs(10), "never parked");
            std::thread::sleep(Duration::from_millis(1));
        }
        let before = wakes();
        log(round as u8);
        until_health(&logger, "the record was never taken: no wake", |h| {
            taken(h) == round + 1
        });
        assert!(wakes() > before, "round {round}: the host woke the thread");
    }
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

// ---- TASK-052 S3 (MS-013 §5.6): the marker stream's wire on the facade.

/// MS-013 §5.6 인코딩 상한: at start the worst marker frame for the
/// logger's producers must fit one `message_bytes`. At the smallest
/// message the largest producer count that fits starts; one more writer is
/// `InvalidBudget` before anything runs.
#[cfg(feature = "remote")]
#[test]
fn a_marker_frame_too_long_for_the_message_size_is_an_invalid_budget() {
    use super::{NetworkOutput, StartError};
    use crate::adapters::remote::{RemoteLimits, ServerConfig, marker_frames_fit};
    let limits = RemoteLimits {
        connections: 4,
        subscriptions: 4,
        commands: 4,
        message_bytes: 2048,
        record_bytes: 64,
        subscription_records: 4,
        subscription_bytes: 4096,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(1),
    };
    let fit = (1..1000)
        .take_while(|&p| marker_frames_fit(&limits, p))
        .last()
        .unwrap();
    let plan = |writers: usize| {
        let mut builder = Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(256 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(4, 64)),
            )
            .network_output(
                "n",
                NetworkOutput::new(ServerConfig {
                    enabled: true,
                    ..Default::default()
                })
                .limits(limits.clone()),
            )
            .channel::<[u8]>("blob");
        for w in 0..writers {
            builder = builder.writer(&format!("w{w}"));
        }
        builder.plan()
    };
    assert!(plan(fit).is_ok(), "{fit} producers fit");
    assert!(matches!(plan(fit + 1), Err(StartError::InvalidBudget)));
}

/// MS-013 §5.6 End·ACK·EOF on the real logger, at both sides of the
/// boundary (REV-095 RV-379): once the shutdown drain waits for ACKs (the
/// ring is empty after the stop request) the stream is still open and a
/// valid ACK is taken. Then either the last ACK ends the drain at once —
/// `End{Shutdown, 0, 0}` — or the deadline comes first and the seal ends
/// the stream with the copy still out as `unacked`; that copy's late ACK is
/// `Gone` and changes neither the End nor the hub's count.
#[cfg(feature = "remote")]
#[test]
#[cfg_attr(miri, ignore)]
fn the_shutdown_drain_takes_acks_until_the_end_and_refuses_them_after() {
    use crate::adapters::remote::{
        Ack, EndCause, Event, OverflowPolicy, RemoteError, Subscription, SubscriptionFilter,
    };
    let peer: std::net::SocketAddr = "127.0.0.1:9".parse().unwrap();
    /// The next event; waits (bounded) for the network thread.
    fn next(s: &Subscription) -> Event {
        let begun = Instant::now();
        loop {
            if let Some(e) = s.next(std::task::Waker::noop()).unwrap() {
                return e;
            }
            assert!(begun.elapsed() < BOUND, "nothing came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    for all_acknowledged in [true, false] {
        let logger = switched(true, None);
        let shared = std::sync::Arc::clone(&logger.shared);
        let hub = shared.listener_hub.get().unwrap().clone();
        let stream = hub
            .subscribe(
                peer,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: crate::capture::Level::Trace,
                    originals: true,
                    overflow: OverflowPolicy::Gap,
                },
                16,
                4096,
                Duration::from_secs(10),
                true,
            )
            .unwrap();
        assert!(matches!(next(&stream), Event::Marker { .. }), "initial");
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let mut writer = logger.take_writer("control").unwrap();
        let mut acks = Vec::new();
        for byte in [1u8, 2] {
            let begun = Instant::now();
            while writer.try_log(blob, &[byte; 4][..]).is_err() {
                assert!(begun.elapsed() < BOUND, "ingress refused");
                std::thread::yield_now();
            }
            let Event::Chunk(c) = next(&stream) else {
                panic!("expected record {byte}");
            };
            acks.push(Ack {
                subscription: c.subscription,
                transfer: c.transfer,
                generation: c.generation,
                receipt: c.record.receipt,
            });
        }
        drop(writer);
        let closing = std::thread::spawn(move || logger.shutdown(LONG));
        let begun = Instant::now();
        while !shared.network_draining.load(Ordering::Acquire) {
            assert!(begun.elapsed() < BOUND, "the drain never waited for ACKs");
            std::thread::sleep(Duration::from_millis(1));
        }
        // The shutdown started and the drain waits: the ACK window is open.
        assert_eq!(stream.ended_by(), None, "open while the drain waits");
        hub.ack_batch(vec![acks[0]], peer).unwrap(); // an ACK during the drain is taken
        assert_eq!(stream.ended_by(), None, "one copy is still out");
        if all_acknowledged {
            hub.ack_batch(vec![acks[1]], peer).unwrap();
        } else {
            *shared.expire_at.lock().unwrap() = Some(Instant::now());
        }
        let Event::End { end, .. } = next(&stream) else {
            panic!("expected the End");
        };
        let unacked = if all_acknowledged { 0 } else { 1 };
        assert_eq!(
            (end.cause, end.cut, end.unacked),
            (EndCause::Shutdown, 0, unacked)
        );
        let counted = |hub: &crate::adapters::remote::RemoteHub| {
            hub.counts()
                .subscriptions
                .iter()
                .find(|e| e.0 == stream.id)
                .map(|e| (e.2.acked.records, e.2.unacked.records))
        };
        let before = counted(&hub);
        assert_eq!(before, Some((2 - unacked, unacked)));
        if !all_acknowledged {
            assert_eq!(
                hub.ack_batch(vec![acks[1]], peer),
                Err(RemoteError::Gone),
                "after the End the window is closed"
            );
            assert_eq!(counted(&hub), before, "the late ACK changed no count");
        }
        assert_eq!(
            stream.next(std::task::Waker::noop()).err(),
            Some(RemoteError::Gone)
        );
        let _ = closing.join().unwrap().unwrap();
    }
}

/// TASK-058 derivation (API §18.11, REV-105 RV-426): every derived
/// subscription admits at least 128 records and min(128 x the largest slot,
/// 8 MiB), more when the slots hold more, never less than one record, and
/// saturates instead of panicking before the budget check rejects a quota.
#[cfg(feature = "remote")]
#[test]
fn default_limits_admit_128_records_up_to_8_mib() {
    use super::budget::WriterQuota;
    use super::remote::default_limits;
    const MIB: usize = 1024 * 1024;
    let window = |quotas: &[WriterQuota]| {
        let l = default_limits(quotas);
        (l.record_bytes, l.subscription_records, l.subscription_bytes)
    };
    // Small slots below both floors rise to 128 records of the largest slot.
    assert_eq!(
        window(&[WriterQuota::small(10, 1024)]),
        (1024, 128, 128 * 1024)
    );
    // One 64 KiB raw slot: 128 x 64 KiB = 8 MiB.
    assert_eq!(
        window(&[WriterQuota::small(4, 256).with_raw(1, 64 * 1024)]),
        (64 * 1024, 128, 8 * MIB)
    );
    // 1 MiB records: the byte cap holds 8 of them (128 records requested of
    // 1 MiB would exceed 8 MiB and be refused).
    assert_eq!(
        window(&[WriterQuota::small(4, 256).with_raw(4, MIB)]),
        (MIB, 128, 8 * MIB)
    );
    // A record above the cap still fits one.
    assert_eq!(
        window(&[WriterQuota::small(4, 256).with_raw(2, 12 * MIB)]),
        (12 * MIB, 128, 12 * MIB)
    );
    // Many slots keep their count; their bytes are capped.
    assert_eq!(
        window(&[WriterQuota::small(16_384, 4096)]),
        (4096, 16_384, 8 * MIB)
    );
    // Slots across writers add up (both floors already exceeded).
    assert_eq!(
        window(&[WriterQuota::small(1250, 256), WriterQuota::small(100, 256)]),
        (256, 1350, 1350 * 256)
    );
    // Overflowing quotas saturate (the budget check rejects them later).
    let huge = WriterQuota::small(usize::MAX, usize::MAX).with_raw(usize::MAX, usize::MAX);
    assert_eq!(window(&[huge, huge]), (usize::MAX, usize::MAX, usize::MAX));
}

/// `outputs` rings of two 8 MiB segments with one 1 MiB raw stream: the third
/// segment deletes the first.
fn ring(temp: &Temp, outputs: usize) -> Logger {
    ring_synced_every(temp, outputs, Duration::from_millis(20))
}
fn ring_synced_every(temp: &Temp, outputs: usize, sync: Duration) -> Logger {
    let mut builder = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(sync)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(8, 64).with_raw(4, MIB)),
        )
        .channel::<[u8]>("blob")
        .writer("control");
    for _ in 0..outputs {
        builder = builder.file_output(&temp.0, Retention::ring(16 * MIB as u64));
    }
    builder.start().unwrap()
}

/// A `ring` syncs ahead on Linux whether asked or not; `health()` answers only
/// who asked.
#[test]
#[cfg_attr(miri, ignore)]
fn a_ring_reports_sync_ahead_only_when_asked() {
    let linux = cfg!(target_os = "linux");
    for (asked, reported) in [(None, None), (Some(false), None), (Some(true), Some(linux))] {
        let temp = Temp::new();
        let mut budget = Budget::new()
            .memory_bytes(64 * MIB)
            .sync_every(LONG)
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(8, 64).with_raw(4, MIB));
        if let Some(on) = asked {
            budget = budget.sync_ahead(on);
        }
        let logger = Logger::builder()
            .budget(budget)
            .channel::<[u8]>("blob")
            .writer("control")
            .file_output(&temp.0, Retention::ring(16 * MIB as u64))
            .start()
            .unwrap();
        assert_eq!(logger.health().sync_ahead, reported);
        let mut writer = logger.take_writer("control").unwrap();
        log_frames(&logger, &mut writer, |n| n == 4);
        let begun = Instant::now();
        while linux && logger.shared.disk_thread.ahead.load(Ordering::Acquire) == 0 {
            assert!(begun.elapsed() < BOUND, "nothing was synced ahead");
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(writer);
        let ended = logger.shutdown(BOUND).unwrap();
        assert!(matches!(ended, Shutdown::Closed(report) if report.is_success()));
    }
}

/// Log 1 MiB raw records until `enough`; every record must get a slot and be
/// accepted within `BOUND`. A free slot can come with a `CompletionCapacity`
/// refusal while the host thread is paused marking an earlier record
/// synchronized (EV-190), which a small window and a busy machine make likely.
fn log_frames(logger: &Logger, writer: &mut super::Writer, mut enough: impl FnMut(u64) -> bool) {
    use crate::capture::{CaptureError, Importance};
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut logged = 0;
    while !enough(logged) {
        let metadata = blob.metadata(writer.now_ns(), 0);
        let begun = Instant::now();
        let mut producer = writer.producer();
        let mut loan = loop {
            match producer.try_acquire(MIB, Importance::Normal) {
                Ok(loan) => break loan,
                Err(CaptureError::Capacity) => assert!(
                    begun.elapsed() < BOUND,
                    "no raw slot came back for record {logged}"
                ),
                Err(e) => panic!("{e:?}"),
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        loan.payload_mut().fill(logged as u8);
        while let Err(e) = producer.try_record_raw(metadata, loan) {
            assert_eq!(e.reason, CaptureError::CompletionCapacity);
            assert!(
                begun.elapsed() < BOUND,
                "record {logged} was never accepted"
            );
            loan = e.loan;
            std::thread::sleep(Duration::from_millis(1));
        }
        logged += 1;
    }
}

/// Log past the ring's first deletion, then wait for the disk thread to
/// reach its hold, which the caller has set. On Linux it stops there at the
/// first full file it publishes, with the deleted files behind that one.
fn log_until_a_deletion_is_held(logger: &Logger, writer: &mut super::Writer) {
    log_frames(logger, writer, |n| n == 24);
    let begun = Instant::now();
    while !logger.shared.disk_thread.held.load(Ordering::Acquire) {
        assert!(begun.elapsed() < BOUND, "the ring never deleted a file");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A full file that the other thread cannot publish fails its output at once,
/// with no further record, file or synchronization that would notice it.
#[test]
#[cfg(target_os = "linux")]
#[cfg_attr(miri, ignore)]
fn a_failed_publication_shows_in_a_quiet_logger() {
    let temp = Temp::new();
    let logger = ring_synced_every(&temp, 1, LONG);
    let disk_thread = std::sync::Arc::clone(&logger.shared.disk_thread);
    let mut writer = logger.take_writer("control").unwrap();
    // The final name of the first file is taken.
    std::fs::write(logger.directories()[0].join("0.mcap"), []).unwrap();
    disk_thread.hold.store(true, Ordering::Release);
    // Enough for one full file, not for two: the ring deletes at the second.
    log_frames(&logger, &mut writer, |n| n == 9);
    let begun = Instant::now();
    while !disk_thread.held.load(Ordering::Acquire) {
        assert!(begun.elapsed() < BOUND, "no file became full");
        std::thread::sleep(Duration::from_millis(1));
    }
    // All raw slots are back: every record is written, nothing else follows.
    let mut producer = writer.producer();
    let mut slots = Vec::new();
    let begun = Instant::now();
    while slots.len() < 4 {
        slots.extend(producer.try_acquire(MIB, crate::capture::Importance::Normal));
        assert!(begun.elapsed() < BOUND, "a record is still outstanding");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(slots);
    assert!(!logger.health().outputs[0].failed, "still being published");
    disk_thread.hold.store(false, Ordering::Release);
    let begun = Instant::now();
    while !logger.health().outputs[0].failed {
        assert!(begun.elapsed() < BOUND, "the failure never showed");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(writer);
    match logger.shutdown(BOUND) {
        Ok(Shutdown::Closed(report)) => assert!(!report.is_success(), "{report:?}"),
        other => panic!("closes: {other:?}"),
    }
}

fn segments(directory: &std::path::Path) -> Vec<u64> {
    let mut found: Vec<u64> = std::fs::read_dir(directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "mcap"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().parse().unwrap())
        .collect();
    found.sort_unstable();
    found
}

/// Releasing a deleted file's contents takes tens of milliseconds for a full
/// segment. While that is held, the file thread goes on writing and returns
/// raw slots, across further rotations and deletions of both outputs.
#[test]
#[cfg_attr(miri, ignore)]
fn a_held_deletion_does_not_stop_the_file_thread() {
    let temp = Temp::new();
    let logger = ring(&temp, 2);
    let shared = std::sync::Arc::clone(&logger.shared);
    let directories = logger.directories().to_vec();
    let mut writer = logger.take_writer("control").unwrap();
    shared.disk_thread.hold.store(true, Ordering::Release);
    log_until_a_deletion_is_held(&logger, &mut writer);
    // Three more segments, so further files are deleted meanwhile.
    log_frames(&logger, &mut writer, |n| n == 24);
    drop(writer);
    shared.disk_thread.hold.store(false, Ordering::Release);
    let Shutdown::Closed(report) = logger.shutdown(BOUND).unwrap() else {
        panic!("closes");
    };
    assert!(report.is_success(), "{report:?}");
    for directory in &directories {
        let left = segments(directory);
        assert!(left.len() <= 2, "the ring keeps two segments: {left:?}");
        assert!(left[0] >= 3, "older files were deleted: {left:?}");
    }
}

/// A deletion still running at the deadline keeps the shutdown `Incomplete`,
/// with the files side already settled as a success; `Closed` comes once the
/// deleted file is closed.
#[test]
#[cfg_attr(miri, ignore)]
fn a_held_deletion_delays_closed_but_not_the_file_verdict() {
    let temp = Temp::new();
    let logger = ring(&temp, 1);
    let shared = std::sync::Arc::clone(&logger.shared);
    let mut writer = logger.take_writer("control").unwrap();
    shared.disk_thread.hold.store(true, Ordering::Release);
    log_until_a_deletion_is_held(&logger, &mut writer);
    drop(writer);
    let expirer = expire_when(&shared, |s| bits(&s.io_published, 1));
    let first = logger.shutdown(LONG);
    let arrived = Instant::now();
    let at = expirer.join().unwrap();
    shared.disk_thread.hold.store(false, Ordering::Release);
    let Ok(Shutdown::Incomplete { report, pending }) = first else {
        panic!("an unfinished deletion is not Closed: {first:?}");
    };
    came_at_the_set_deadline(at, arrived);
    assert!(report.files_complete(), "{report:?}");
    assert_eq!(report.files_late, Some(false));
    let Ok(Shutdown::Closed(last)) = pending.wait(BOUND) else {
        panic!("released, the shutdown closes");
    };
    assert!(last.is_success(), "{last:?}");
}

/// A start that fails after the disk thread was spawned returns its
/// error: nothing else would end that thread, because the outputs keep their
/// end of its queue.
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_io_start_returns_its_error_and_leaves_no_files() {
    for direct in [true, false] {
        let temp = Temp::new();
        let base = temp.0.clone();
        let (done, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            super::host::FAIL_IO_START.set(true);
            let result = Logger::builder()
                .write_directly(direct)
                .budget(
                    Budget::new()
                        .memory_bytes(64 * MIB)
                        .sync_every(Duration::from_millis(20))
                        .drop_deadline(Duration::from_secs(3))
                        .writer_quota(WriterQuota::small(64, 64)),
                )
                .file_output(&base, Retention::ring(256 * MIB as u64))
                .channel::<[u8]>("blob")
                .writer("control")
                .start();
            done.send(result.map(|_| ())).unwrap();
        });
        let result = started.recv_timeout(BOUND).expect("start() never returned");
        assert!(
            matches!(result, Err(super::StartError::WorkerFailed)),
            "{result:?}"
        );
        assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
    }
}

/// A process killed between the two parts of a deletion: the deleted name
/// does not come back, and nothing keeps its directory from being removed.
#[test]
#[cfg_attr(miri, ignore)]
fn a_process_killed_during_a_deletion_leaves_nothing_open() {
    const CHILD: &str = "DOT_LOGGER_KILLED_DELETION_DIR";
    /// Ends the child whichever way the parent leaves.
    struct Kill(std::process::Child);
    impl Drop for Kill {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let name = "logger::tests::a_process_killed_during_a_deletion_leaves_nothing_open";
    if let Some(directory) = std::env::var_os(CHILD) {
        // The parent owns and removes the directory.
        let temp = std::mem::ManuallyDrop::new(Temp(directory.into()));
        let logger = ring(&temp, 1);
        let shared = std::sync::Arc::clone(&logger.shared);
        let mut writer = logger.take_writer("control").unwrap();
        shared.disk_thread.hold.store(true, Ordering::Release);
        log_until_a_deletion_is_held(&logger, &mut writer);
        std::fs::write(temp.0.join("held"), []).unwrap();
        // Killed here; the bound only ends an orphan.
        std::thread::sleep(BOUND);
        std::process::exit(1);
    }
    let temp = Temp::new();
    let starting = OPEN_FILES.lock();
    let mut child = Kill(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture"])
            .env(CHILD, &temp.0)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    drop(starting);
    let begun = Instant::now();
    let held = loop {
        if temp.0.join("held").exists() {
            break true;
        }
        if child.0.try_wait().unwrap().is_some() || begun.elapsed() > BOUND {
            break false;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    drop(child);
    assert!(held, "the child never reached a deletion");
    let session = std::fs::read_dir(&temp.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .unwrap();
    assert!(
        !segments(&session.join("1")).contains(&0),
        "the deleted name came back"
    );
    std::fs::remove_dir_all(&session).unwrap();
}

/// Every record under `dir` on the topic `blob`: its payload and Unix time.
pub(super) fn stored(dir: &std::path::Path, all: &mut Vec<(Vec<u8>, u64)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            stored(&path, all);
        } else if path.extension().is_some_and(|e| e == "mcap") {
            let bytes = std::fs::read(path).unwrap();
            for message in mcap::MessageStream::new(&bytes).unwrap() {
                let message = message.unwrap();
                if message.channel.topic == "blob" {
                    all.push((message.data.to_vec(), message.log_time));
                }
            }
        }
    }
}

/// An idle host sleeps `idle_wait`, but not past the next check of the wall
/// clock: records accepted meanwhile would keep a wrong time for that long.
#[test]
#[cfg_attr(miri, ignore)]
fn a_long_idle_wait_does_not_delay_the_wall_clock_check() {
    for direct in [true, false] {
        const HOUR: i64 = 3_600_000_000_000;
        let temp = Temp::new();
        let logger = Logger::builder()
            .write_directly(direct)
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .sync_every(Duration::from_secs(60))
                    .drop_deadline(Duration::from_secs(3))
                    .idle_wait(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<[u8]>("blob")
            .writer("control")
            .start()
            .unwrap();
        let writer = logger.take_writer("control").unwrap();
        let core = writer.core();
        let right = core.wall().real_ns(0);
        // The host is idle by the second round at the latest.
        for _ in 0..2 {
            core.wall().shift(-HOUR);
            let waited = Instant::now();
            while right - core.wall().real_ns(0) > HOUR / 2 {
                assert!(
                    waited.elapsed() < Duration::from_millis(2500),
                    "slept past it"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        drop((writer, core));
        drop(logger);
    }
}

/// TASK-065 S1: `try_log` reads one clock. A record carries the wall-clock
/// offset the host keeps, and the host corrects a wrong one.
#[test]
#[cfg_attr(miri, ignore)]
fn records_carry_the_wall_clock_the_host_keeps_right() {
    for direct in [true, false] {
        const HOUR: i64 = 3_600_000_000_000;
        let unix = || {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            i64::try_from(now.as_nanos()).unwrap()
        };
        let temp = Temp::new();
        let logger = builder(&temp).write_directly(direct).start().unwrap();
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let mut writer = logger.take_writer("control").unwrap();
        let core = writer.core();
        let begun = unix();
        writer.try_log(blob, &[0][..]).unwrap();
        // As if the wall clock had been set an hour ahead since the last check. A
        // check between the two lines undoes it early: then try again.
        let mut tries = 0..100u8;
        let shifted = loop {
            let round = tries.next().expect("the host checks far too often");
            core.wall().shift(-HOUR);
            writer.try_log(blob, &[1, round][..]).unwrap();
            if unix() - core.wall().real_ns(writer.now_ns()) > HOUR / 2 {
                break round;
            }
        };
        let waited = Instant::now();
        while unix() - core.wall().real_ns(writer.now_ns()) > HOUR / 2 {
            assert!(waited.elapsed() < Duration::from_secs(10), "never checked");
            std::thread::sleep(Duration::from_millis(1));
        }
        writer.try_log(blob, &[2][..]).unwrap();
        let ended = unix();
        drop((writer, core));
        assert!(matches!(
            logger.shutdown(Duration::from_secs(10)),
            Ok(Shutdown::Closed(_))
        ));
        let mut records = Vec::new();
        stored(&temp.0, &mut records);
        let at = |payload: &[u8]| {
            let found = records.iter().find(|(data, _)| data == payload);
            i64::try_from(found.expect("stored").1).unwrap()
        };
        // The host may measure the offset a little off when it loses its CPU; half
        // the shift tells the right time from the wrong one.
        let near = begun - HOUR / 2..=ended + HOUR / 2;
        assert!(near.contains(&at(&[0])));
        assert!(
            near.contains(&(at(&[1, shifted]) + HOUR)),
            "one clock per record"
        );
        assert!(near.contains(&at(&[2])));
    }
}
