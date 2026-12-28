//! TC-013 TASK-027: facade builder, owned writers, default worker and shutdown.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(any(unix, windows))]

use dot_logger::logger::{
    Budget, Channel, ChannelOptions, EncodeError, Level, Logged, Logger, LookupError, Missing,
    Record, Retention, Schema, Shutdown, StartError, Writer, WriterQuota,
};
// Tests compare stored importance; facade users only call methods.
use dot_logger::capture::Importance;
use dot_logger::storage::NativeReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MIB: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    x: i32,
    y: i32,
}

impl Record for Pose {
    const SCHEMA: Schema = Schema::new(0x504f_5345, 1, "le-i32x2");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let bytes = out.get_mut(..8).ok_or(EncodeError)?;
        bytes[..4].copy_from_slice(&self.x.to_le_bytes());
        bytes[4..].copy_from_slice(&self.y.to_le_bytes());
        Ok(8)
    }
}

struct Other;
impl Record for Other {
    const SCHEMA: Schema = Schema::new(0x4f54_4852, 1, "opaque");
    fn encode(&self, _: &mut [u8]) -> Result<usize, EncodeError> {
        Ok(0)
    }
}

/// Owned unique directory, removed on drop even after a failed assertion.
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dot-logger-tc013-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .sync_every(Duration::from_millis(20))
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(64, 64))
}

/// Every closed segment below one output directory, in sequence order.
fn closed_files(dir: &Path) -> (Vec<PathBuf>, usize) {
    let mut closed = Vec::new();
    let mut active = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        match path.extension().and_then(|e| e.to_str()) {
            Some("mcap") => closed.push(path),
            Some("active") => active += 1,
            _ => {}
        }
    }
    closed.sort_by_key(|p| {
        p.file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u64>().ok())
    });
    (closed, active)
}

fn stored_poses(dir: &Path) -> Vec<Pose> {
    let (files, active) = closed_files(dir);
    assert_eq!(active, 0, "no active segment may remain after Closed");
    let mut poses = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, 64, 4096).unwrap() {
            let stored = message.unwrap();
            assert_eq!(stored.record.metadata.schema_id, Pose::SCHEMA.id());
            let p = &stored.payload;
            poses.push(Pose {
                x: i32::from_le_bytes(p[..4].try_into().unwrap()),
                y: i32::from_le_bytes(p[4..8].try_into().unwrap()),
            });
        }
    }
    poses
}

#[test]
fn f1_builder_start_try_log_shutdown_syncs_every_record_without_support_code() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    // A plain 'static thread: no scope, lifetime parameter or support module.
    let rt = std::thread::spawn(move || {
        let mut sent = Vec::new();
        for i in 0..200 {
            let msg = Pose { x: i, y: -i };
            loop {
                match writer.try_log(pose, &msg) {
                    Ok(Logged::Accepted(_)) => break,
                    Ok(Logged::Skipped) => panic!("default Info channel never skips"),
                    // RT admission never waits; this test retries off the RT path.
                    Err(e) if e.is_capacity() => std::thread::yield_now(),
                    Err(e) => panic!("unexpected rejection {e:?}"),
                }
            }
            sent.push(msg);
        }
        sent
    });
    let sent = rt.join().unwrap();
    let directories = logger.directories().to_vec();
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    // TASK-029 (API §20.3): one call judges the whole shutdown.
    assert!(shutdown.is_success(), "{shutdown:?}");
    let Shutdown::Closed(report) = shutdown else {
        panic!("shutdown did not close within its deadline");
    };
    assert!(report.is_success(), "{report:?}");
    assert_eq!(report.writers_outstanding, 0);
    assert!(!report.worker_failed);
    assert_eq!(report.core.required.complete, 200);
    assert_eq!(directories.len(), 1);
    assert_eq!(stored_poses(&directories[0]), sent);
}

#[test]
fn f6_missing_loss_values_are_listed_and_nothing_starts() {
    let temp = Temp::new();
    let error = Logger::builder()
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .expect_err("missing budget must be rejected");
    assert!(matches!(&error, StartError::Missing(m) if m.contains(&Missing::Budget)));

    let partial = Budget::new()
        .memory_bytes(64 * MIB)
        .writer_quota(WriterQuota::small(64, 64));
    let StartError::Missing(missing) = Logger::builder()
        .budget(partial)
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .expect_err("missing loss values must be rejected")
    else {
        panic!("expected a missing-value list");
    };
    assert!(missing.contains(&Missing::SyncEvery));
    assert!(missing.contains(&Missing::DropDeadline));
    assert!(!missing.contains(&Missing::Memory));
    // Rejection happens before any session namespace is created.
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

#[test]
fn f6_memory_shortfall_names_the_resource_and_amount() {
    let temp = Temp::new();
    let error = Logger::builder()
        .budget(budget().memory_bytes(4096))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .expect_err("an undersized budget must be rejected");
    let StartError::Budget {
        required,
        available,
        ..
    } = error
    else {
        panic!("expected a budget shortfall, got {error:?}");
    };
    assert!(required > available);
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

#[test]
fn f8_lookup_errors_are_explicit() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap();
    assert!(matches!(
        logger.channel::<Pose>("robot/missing"),
        Err(LookupError::Unknown)
    ));
    assert!(matches!(
        logger.channel::<Other>("robot/pose"),
        Err(LookupError::SchemaMismatch)
    ));
    assert!(matches!(
        logger.take_writer("missing"),
        Err(LookupError::Unknown)
    ));
    let first = logger.take_writer("control").unwrap();
    assert!(matches!(
        logger.take_writer("control"),
        Err(LookupError::AlreadyTaken)
    ));
    drop(first);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("idle shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
}

/// TASK-033 coverage gap: a `Channel` is bound to the logger that issued it,
/// even when another logger registered the same topic and schema.
#[test]
fn f8_channel_from_another_logger_is_rejected_and_never_stored() {
    let (temp_a, temp_b) = (Temp::new(), Temp::new());
    let (a, b) = (start(&temp_a), start(&temp_b));
    let foreign = a.channel::<Pose>("robot/pose").unwrap();
    let mut writer = b.take_writer("control").unwrap();
    assert!(matches!(
        writer.try_log(foreign, &Pose { x: 1, y: 2 }),
        Err(dot_logger::logger::LogError::InvalidInput)
    ));
    drop(writer);
    for (logger, temp) in [(a, &temp_a), (b, &temp_b)] {
        assert!(
            logger
                .shutdown(Duration::from_secs(10))
                .unwrap()
                .is_success()
        );
        assert!(stored_poses(&temp.0).is_empty());
    }
}

fn start(temp: &Temp) -> Logger {
    Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap()
}

/// Log `count` poses on this thread, retrying capacity off the RT path.
fn log_poses(logger: &Logger, count: i32) -> Vec<Pose> {
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    let mut sent = Vec::new();
    for i in 0..count {
        let msg = Pose { x: i, y: 2 * i };
        while let Err(e) = writer.try_log(pose, &msg) {
            assert!(e.is_capacity(), "{e:?}");
            std::thread::yield_now();
        }
        sent.push(msg);
    }
    sent
}

#[test]
fn f4_expired_deadline_reports_incomplete_then_closes_without_forced_release() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let sent = log_poses(&logger, 100);
    let shutdown = logger.shutdown(Duration::ZERO).unwrap();
    assert!(!shutdown.is_success(), "Incomplete is never success");
    let Shutdown::Incomplete { report, pending } = shutdown else {
        panic!("an already expired deadline cannot close on time");
    };
    assert!(report.core.deadline_elapsed);
    assert!(!report.is_success());
    // REV-071 RV-176: an unsuccessful report names what it did not confirm. The
    // writing thread can have synchronized every record by the time the host
    // reports: then only the publication of the file is missing.
    if report.unconfirmed.is_empty() {
        assert_eq!(report.core.totals.complete, 100, "{report:?}");
        assert_eq!(report.files_late, None, "{report:?}");
    }
    // The worker keeps draining after the deadline; nothing was force-released.
    let Shutdown::Closed(last) = pending.wait(Duration::from_secs(10)).unwrap() else {
        panic!("cleanup must finish after the deadline");
    };
    assert!(!last.is_success(), "a missed deadline is never success");
    assert!(last.core.deadline_elapsed);
    assert!(!last.worker_failed);
    // Records were still written and published; only their timing failed.
    assert_eq!(stored_poses(&directory), sent);
}

#[test]
fn f5_file_failure_is_reported_and_never_success() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let _ = log_poses(&logger, 10);
    // The namespace vanishes underneath the writer: directory sync and the
    // final publication fail even though the open file still accepts writes.
    std::fs::remove_dir_all(&directory).unwrap();
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    assert!(!shutdown.is_success(), "a Closed failure is not success");
    let Shutdown::Closed(report) = shutdown else {
        panic!("a failed file must still settle to Closed");
    };
    assert!(report.io_failed, "{report:?}");
    assert!(!report.worker_failed);
    assert!(!report.is_success());
    assert!(!report.unconfirmed.is_empty(), "{report:?}");
}

#[test]
fn f7_drop_without_shutdown_syncs_and_publishes_within_its_deadline() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let sent = log_poses(&logger, 100);
    drop(logger);
    assert_eq!(stored_poses(&directory), sent);
}

/// Poll `health()` until `ready` holds or `limit` passes; returns the last value.
fn health_until(
    logger: &Logger,
    limit: Duration,
    ready: impl Fn(&dot_logger::logger::Health) -> bool,
) -> dot_logger::logger::Health {
    let start = std::time::Instant::now();
    loop {
        let health = logger.health();
        if ready(&health) || start.elapsed() > limit {
            return health;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Like `health_until`, for a condition that compares a health sample with the
/// time since `origin`. The elapsed time is read just before each sample, so a
/// preemption between the two can only make the judgement stricter. Returns the
/// sample and whether it satisfied `ready`, so the caller asserts that verdict
/// and never re-compares an old sample with a later clock.
fn health_until_since(
    logger: &Logger,
    limit: Duration,
    origin: std::time::Instant,
    ready: impl Fn(&dot_logger::logger::Health, Duration) -> bool,
) -> (dot_logger::logger::Health, bool) {
    let start = std::time::Instant::now();
    loop {
        let at = origin.elapsed();
        let health = logger.health();
        let ok = ready(&health, at);
        if ok || start.elapsed() > limit {
            return (health, ok);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn f9_health_is_running_and_tracks_periodic_sync_per_output() {
    use dot_logger::logger::HealthState;
    let temp = Temp::new();
    let logger = start(&temp);
    let first = logger.health();
    assert_eq!(first.state, HealthState::Running);
    assert_eq!(first.outputs.len(), 1);
    assert_eq!(first.affinity, None, "no CPU list was requested");
    assert!(first.telemetry.is_none(), "telemetry is opt-in");
    let _ = log_poses(&logger, 20);
    let synced = health_until(&logger, Duration::from_secs(3), |h| {
        h.outputs[0].since_sync.is_some()
    });
    assert!(
        synced.outputs[0].since_sync.is_some(),
        "a 20 ms periodic barrier must succeed within 3 s: {synced:?}"
    );
    assert_eq!(synced.state, HealthState::Running);
    assert_eq!(synced.outputs[0].failed_records, 0);
    assert!(!synced.outputs[0].failed);
    // Idle past the overdue bound (4 × 20 ms + 1 s): barriers keep succeeding
    // without new records, so an idle logger is never reported as late.
    let idle = std::time::Instant::now();
    std::thread::sleep(Duration::from_millis(1500));
    // A barrier completes after the idle period began and the logger is
    // Running: if barriers stopped, the last sync would stay as old as the
    // idle period and this times out. The test judges progress, not how recent
    // the newest sync is: one slow barrier on a loaded runner (Windows CI, run
    // 47122013354) can leave the newest sync older than any fixed age, or
    // briefly past the overdue bound, while the next one is already running
    // (REV-088 RV-323). A sync younger than the time since 0.5 s into the
    // idle period completed after that point, whatever the flush time.
    let (resumed, progressed) =
        health_until_since(&logger, Duration::from_secs(20), idle, |h, at| {
            h.state == HealthState::Running
                && h.outputs[0]
                    .since_sync
                    .is_some_and(|age| age < at.saturating_sub(Duration::from_millis(500)))
        });
    assert!(progressed, "an idle logger must keep syncing: {resumed:?}");
    assert_eq!(resumed.state, HealthState::Running, "{resumed:?}");
    // Lateness is not failure: nothing failed while idle.
    assert!(!resumed.outputs[0].failed, "{resumed:?}");
    assert_eq!(resumed.outputs[0].failed_records, 0, "{resumed:?}");
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown did not close");
    };
    assert!(report.is_success(), "{report:?}");
}

// The fault is a failing directory sync; Windows does not sync directories
// (it relies on NTFS journaling, REV-072 RV-194), so it never sees it.
#[cfg(unix)]
#[test]
fn f9_health_reports_a_poisoned_output_as_failed() {
    use dot_logger::logger::{Failure, HealthState};
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let _ = log_poses(&logger, 10);
    // Periodic directory sync fails once the namespace disappears (as in F5).
    std::fs::remove_dir_all(&directory).unwrap();
    let health = health_until(&logger, Duration::from_secs(5), |h| {
        h.state != HealthState::Running
    });
    assert_eq!(
        health.state,
        HealthState::Failed(Failure::IoPoisoned),
        "{health:?}"
    );
    assert!(health.outputs[0].failed);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("a failed file must still settle to Closed");
    };
    assert!(!report.is_success());
}

#[test]
fn f9_health_reports_records_failed_when_continuous_retention_is_full() {
    use dot_logger::logger::{Degradation, HealthState};
    let temp = Temp::new();
    let big = 64 * 1024;
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(16, big)),
        )
        // Smallest valid retention for 64 KiB records; 12 MiB cannot fit.
        .file_output(&temp.0, Retention::continuous(8 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .start()
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    let payload = vec![7u8; big];
    for _ in 0..192 {
        while let Err(e) = writer.try_log(blob, &payload[..]) {
            assert!(e.is_capacity(), "{e:?}");
            std::thread::yield_now();
        }
    }
    let health = health_until(&logger, Duration::from_secs(5), |h| {
        h.outputs[0].failed_records > 0
    });
    assert!(health.outputs[0].failed_records > 0, "{health:?}");
    assert!(
        !health.outputs[0].failed,
        "a full retention is not an IO fault"
    );
    assert_eq!(
        health.state,
        HealthState::Degraded(Degradation::RecordsFailed)
    );
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown did not close");
    };
    assert!(!report.is_success(), "lost records are never success");
    // REV-051 RV-125: the report agrees with health — no IO fault.
    assert!(!report.io_failed, "{report:?}");
}

#[test]
fn f10_opt_in_telemetry_samples_capture_counts_once_per_second() {
    use dot_logger::telemetry::Observation;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .telemetry()
        .start()
        .unwrap();
    let _ = log_poses(&logger, 30);
    let health = health_until(&logger, Duration::from_secs(4), |h| {
        matches!(
            h.telemetry,
            Some(Observation::Observed(s))
                if matches!(s.capture, Observation::Observed(c) if c.accepted >= 30)
        )
    });
    let Some(Observation::Observed(sample)) = health.telemetry else {
        panic!("no fresh sample within 4 s: {health:?}");
    };
    let Observation::Observed(counts) = sample.capture else {
        panic!("capture counts unavailable: {sample:?}");
    };
    assert_eq!(counts.accepted, 30);
    assert_eq!(counts.rejected_contract, 0);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown did not close");
    };
    assert!(report.is_success(), "{report:?}");
}

// Worker CPU placement exists only on Linux; elsewhere an Optional request
// is reported as not applied instead of validated (tc_013_affinity).
#[cfg(target_os = "linux")]
#[test]
fn f11_unknown_worker_cpu_is_rejected_before_anything_starts() {
    use dot_logger::platform::Requirement;
    let temp = Temp::new();
    let error = Logger::builder()
        .budget(budget().worker_cpus(&[usize::MAX], Requirement::Optional))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap_err();
    assert!(
        matches!(
            error,
            StartError::Config(dot_logger::config::ConfigError::InvalidCpu { .. })
        ),
        "{error:?}"
    );
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

/// Start once with too little memory and return the reported requirement.
fn reported_requirement(make: &dyn Fn(usize) -> dot_logger::logger::LoggerBuilder) -> usize {
    match make(4096).start() {
        Err(StartError::Budget { required, .. }) => required,
        other => panic!("expected a budget shortfall, got {other:?}"),
    }
}

#[test]
fn f14_reported_memory_requirement_is_exact_and_sufficient() {
    let temp = Temp::new();
    // Several shapes: writers, raw pools, outputs, channels and telemetry all
    // change the control/output partitions the facade must reserve.
    let shapes: Vec<Box<dyn Fn(usize) -> dot_logger::logger::LoggerBuilder>> = vec![
        Box::new(|memory| {
            Logger::builder()
                .budget(budget().memory_bytes(memory))
                .file_output(&temp.0, Retention::ring(256 * MIB as u64))
                .channel::<Pose>("robot/pose")
                .writer("control")
        }),
        Box::new(|memory| {
            Logger::builder()
                .budget(
                    budget()
                        .memory_bytes(memory)
                        .writer_quota(WriterQuota::small(512, 256).with_raw(4, MIB)),
                )
                .file_output(&temp.0, Retention::ring(256 * MIB as u64))
                .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
                .channel::<Pose>("robot/pose")
                .channel::<[u8]>("camera")
                .writer("a")
                .writer("b")
                .writer("c")
                .telemetry()
        }),
    ];
    for make in &shapes {
        let required = reported_requirement(make.as_ref());
        // One byte short is still rejected with the same requirement.
        match make(required - 1).start() {
            Err(StartError::Budget {
                required: again, ..
            }) => assert_eq!(again, required),
            other => panic!("one byte short must fail: {other:?}"),
        }
        // Exactly the requirement starts and closes successfully.
        let logger = make(required)
            .start()
            .unwrap_or_else(|e| panic!("the reported {required} bytes must be sufficient: {e:?}"));
        let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
            panic!("shutdown did not close");
        };
        assert!(report.is_success(), "{report:?}");
    }
}

/// TASK-023 S2b findings ② and ④: an unpaced writer is held back by RT
/// `Capacity`, never by required-target drops, and the periodic sync keeps
/// happening under that continuous load instead of waiting for an empty
/// queue that never comes and then expiring (Human 2026-11-07: readiness is
/// "every record up to the cutoff routed here was written").
#[test]
fn f17_continuous_load_keeps_periodic_syncs_and_drops_nothing() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(50))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(16, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let payload = [5u8; 64];
    let started = std::time::Instant::now();
    // When, measured from the start of the load, the latest sync seen so far
    // completed.
    let mut latest_sync = None;
    // Keep the writer saturated for at least 1.5 s and watch the last
    // successful sync while the load continues. One sync's duration is the
    // disk's flush time for what was written since the previous sync (about
    // 0.5 s on a shared CI runner, more on a slower one), so the test asserts
    // that syncs keep completing, not how fast or how often, nor how old the
    // newest one is: the load goes on, up to 20 s, until a sync completed after
    // the first 0.5 s (`first`) and a later one completed after that (a sync
    // period is at least 50 ms, so 25 ms tells a new completion from jitter in
    // the sample times). One sync alone would pass a logger that then starved.
    let mut first: Option<Duration> = None;
    let progressed = |first: Option<Duration>, latest: Option<Duration>| {
        first.is_some_and(|f| latest.is_some_and(|t| t > f + Duration::from_millis(25)))
    };
    while started.elapsed() < Duration::from_millis(1500)
        || (!progressed(first, latest_sync) && started.elapsed() < Duration::from_secs(20))
    {
        for _ in 0..256 {
            loop {
                match writer.try_log(blob, &payload[..]) {
                    Ok(_) => break,
                    Err(e) if e.is_capacity() => std::hint::spin_loop(),
                    Err(e) => panic!("{e:?}"),
                }
            }
        }
        let at = started.elapsed();
        let since = logger.health().outputs[0].since_sync;
        if let Some(since) = since {
            latest_sync = latest_sync.max(at.checked_sub(since));
        }
        if first.is_none() && latest_sync.is_some_and(|t| t > Duration::from_millis(500)) {
            first = latest_sync;
        }
    }
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(30)).unwrap() else {
        panic!("shutdown must close");
    };
    // A sync completed after the first 0.5 s of continuous load, and another
    // one after it.
    assert!(
        progressed(first, latest_sync),
        "syncs did not keep completing under load: first {first:?}, latest {latest_sync:?}"
    );
    assert_eq!(report.core.totals.dropped, 0, "{report:?}");
    assert!(!report.core.sync_failed, "{report:?}");
    assert!(report.is_success(), "{report:?}");
}

/// TASK-023 S2b finding ⑥ (Human 2026-11-07, recommended option): small
/// records rotate after 16,384 records, far below the segment byte limit, so
/// the segment-count limit must follow that smallest segment. Before, a
/// 64 MiB continuous output allowed 10 segments and failed records although
/// most of its bytes were unused.
#[test]
fn f18_small_record_segments_still_fill_the_configured_retention() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(200))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(4096, 8)),
        )
        .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
        .channel::<[u8]>("tick")
        .writer("w")
        .start()
        .unwrap();
    let tick = logger.channel::<[u8]>("tick").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for i in 0..200_000_u64 {
        while writer.try_log(tick, &i.to_le_bytes()[..]).is_err() {
            std::hint::spin_loop();
        }
    }
    drop(writer);
    let directory = logger.directories()[0].clone();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(30)).unwrap() else {
        panic!("shutdown must close");
    };
    assert_eq!(report.core.totals.failed, 0, "{report:?}");
    assert!(report.is_success(), "{report:?}");
    let (files, _) = closed_files(&directory);
    // More segments than the old byte-derived limit of 64 MiB / 8 MiB + 2.
    assert!(files.len() > 10, "{}", files.len());
}

/// TASK-023 S2c (Human 2026-11-08 「메타데이터 헬퍼」): a facade channel
/// gives the metadata the advanced raw path needs, so a zero-copy loan from
/// `Writer::producer()` lands in that channel's file like `try_log` does.
#[test]
fn f19_raw_loans_through_the_producer_view_use_the_channel_metadata() {
    use dot_logger::capture::Importance;
    use dot_logger::pool::RawRecordOutcome;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget().writer_quota(WriterQuota::small(64, 64).with_raw(2, MIB)))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .channel::<[u8]>("camera")
        .writer("w")
        .start()
        .unwrap();
    let camera = logger.channel::<[u8]>("camera").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let frames: Vec<Vec<u8>> = (0..3_u8).map(|i| vec![i + 1; MIB - 7]).collect();
    for frame in &frames {
        let metadata = camera.metadata(writer.now_ns(), 1_700_000_000_000_000_000);
        assert_eq!(metadata.schema_id, <[u8] as Record>::SCHEMA.id());
        let mut producer = writer.producer();
        let mut loan = loop {
            match producer.try_acquire(frame.len(), Importance::Normal) {
                Ok(loan) => break loan,
                Err(dot_logger::capture::CaptureError::Capacity) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => panic!("{e:?}"),
            }
        };
        loan.payload_mut().copy_from_slice(frame);
        match producer.try_record_raw(metadata, loan) {
            Ok(RawRecordOutcome::Accepted(_)) => {}
            Ok(RawRecordOutcome::Skipped(_)) => panic!("skipped"),
            Err(e) => panic!("{:?}", e.reason),
        }
    }
    drop(writer);
    let directory = logger.directories()[0].clone();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
    let (files, active) = closed_files(&directory);
    assert_eq!(active, 0);
    let mut stored = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, MIB, 4096).unwrap() {
            let record = message.unwrap();
            assert_eq!(record.record.metadata.channel_id, 2);
            stored.push(record.payload.to_vec());
        }
    }
    assert_eq!(stored, frames);
}

/// TASK-033 S3 (UC-16): a facade ring output small enough to wrap deletes
/// its oldest closed segment files, stays within the configured bytes and
/// keeps the newest records readable. A ring needs room for the rotating
/// segment's bound plus the next segment (2 × 8 MiB here), so 17 MiB
/// retains about 1 MiB of closed files; 30,000 poses write about 4 MiB.
#[test]
fn f20_small_ring_retention_deletes_the_oldest_segment_files() {
    const RING: u64 = 17 * MIB as u64;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(RING))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap();
    let directory = logger.directories()[0].clone();
    let sent = log_poses(&logger, 30_000);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    // A ring never rejects for space; it deletes instead.
    assert_eq!(report.core.totals.failed, 0, "{report:?}");
    assert!(report.is_success(), "{report:?}");
    let (files, _) = closed_files(&directory);
    let sequences: Vec<u64> = files
        .iter()
        .map(|f| f.file_stem().unwrap().to_str().unwrap().parse().unwrap())
        .collect();
    assert!(sequences.len() >= 2, "{sequences:?}");
    // Segment 0 and its successors were deleted; the survivors are the
    // newest, contiguous run of segments.
    assert!(sequences[0] > 0, "the oldest segment file must be deleted");
    assert!(
        sequences.windows(2).all(|w| w[1] == w[0] + 1),
        "{sequences:?}"
    );
    let total: u64 = files
        .iter()
        .map(|f| std::fs::metadata(f).unwrap().len())
        .sum();
    assert!(total <= RING, "{total} > {RING}");
    // The newest records survive in order, the oldest are gone.
    let stored = stored_poses(&directory);
    assert!(!stored.is_empty() && stored.len() < sent.len());
    assert_eq!(stored, sent[sent.len() - stored.len()..]);
}

/// TASK-033 S3 (UC-16): `Retention::reserve` is the free-space floor of the
/// real filesystem probe. A floor no filesystem can satisfy (4 EiB) is
/// rejected before anything starts and leaves nothing on disk, while a small
/// floor on the same output starts and stores records. The probe is not
/// injectable through the facade, so the runtime case (free space shrinking
/// while recording) is not tested here.
#[test]
fn f21_retention_reserve_is_enforced_against_the_free_space_probe() {
    let temp = Temp::new();
    let build = |reserve: u64| {
        Logger::builder()
            .budget(budget())
            .file_output(&temp.0, Retention::ring(256 * MIB as u64).reserve(reserve))
            .channel::<Pose>("robot/pose")
            .writer("control")
    };
    match build(1 << 62).start() {
        Err(StartError::Storage(dot_logger::storage::RetentionError::Capacity)) => {}
        Err(e) => panic!("unexpected error {e:?}"),
        Ok(_) => panic!("an unsatisfiable free-space floor must not start"),
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);

    let logger = build(4096).start().unwrap();
    let directory = logger.directories()[0].clone();
    let sent = log_poses(&logger, 10);
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    assert_eq!(stored_poses(&directory), sent);
}

/// TASK-033 S3 (UC-11): `try_log_at` stores exactly the caller-supplied
/// session monotonic and wall-clock times (log time = wall time) instead of
/// reading a clock.
#[test]
fn f22_try_log_at_stores_the_caller_supplied_times() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    let times: Vec<(u64, i64)> = (0..5_u64)
        .map(|i| {
            (
                1_000 + i * 1_000_000_007,
                1_234_567_890_123_456_789 + 3 * i as i64,
            )
        })
        .collect();
    for (i, &(mono, real)) in times.iter().enumerate() {
        let msg = Pose { x: i as i32, y: 0 };
        while let Err(e) = writer.try_log_at(pose, &msg, mono, real) {
            assert!(e.is_capacity(), "{e:?}");
            std::thread::yield_now();
        }
    }
    drop(writer);
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    let (files, _) = closed_files(&directory);
    let mut stored = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, 64, 4096).unwrap() {
            let record = message.unwrap();
            let m = record.record.metadata;
            stored.push((m.mono_ns, m.real_ns));
        }
    }
    assert_eq!(stored, times);
}

/// TASK-033 S3 (builder validation): a missing output directory, or a path
/// that is not a directory, is `Io(NotFound)` from the up-front check (the
/// namespace creation would report `NotADirectory` for the file), and a
/// duplicate or empty writer name is `Duplicate`; in every case nothing
/// starts and nothing is created on disk.
#[test]
fn f23_missing_directory_and_bad_writer_names_are_rejected_before_start() {
    let temp = Temp::new();
    let missing = temp.0.join("missing");
    let file = temp.0.join("file");
    std::fs::write(&file, b"").unwrap();
    let builder = |dir: &Path, writers: &[&str]| {
        writers.iter().fold(
            Logger::builder()
                .budget(budget())
                .file_output(dir, Retention::ring(256 * MIB as u64))
                .channel::<Pose>("robot/pose"),
            |b, name| b.writer(name),
        )
    };
    match builder(&missing, &["control"]).start() {
        Err(StartError::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        Err(e) => panic!("unexpected error {e:?}"),
        Ok(_) => panic!("a missing output directory must not start"),
    }
    assert!(
        !missing.exists(),
        "the missing directory must not be created"
    );
    match builder(&file, &["control"]).start() {
        Err(StartError::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        Err(e) => panic!("unexpected error {e:?}"),
        Ok(_) => panic!("a file as output directory must not start"),
    }
    assert!(file.is_file());
    std::fs::remove_file(&file).unwrap();
    for writers in [&["a", "b", "a"][..], &[""], &["a", ""]] {
        match builder(&temp.0, writers).start() {
            Err(StartError::Duplicate) => {}
            Err(e) => panic!("{writers:?}: unexpected error {e:?}"),
            Ok(_) => panic!("{writers:?} must not start"),
        }
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

/// TASK-033 S3 (UC-16) defect: a ring smaller than two segments can never
/// rotate (the room for the closing segment plus the next one never fits), so
/// almost every record failed at the file stage after a successful start.
/// Start must refuse it with the required size instead. A continuous output
/// of the same size stays valid (it stops when full by design).
#[test]
fn f24_a_ring_below_two_segments_is_rejected_before_start() {
    let temp = Temp::new();
    let start = |retention: Retention| {
        Logger::builder()
            .budget(budget())
            .file_output(&temp.0, retention)
            .channel::<Pose>("robot/pose")
            .writer("control")
            .start()
    };
    match start(Retention::ring(15 * MIB as u64)) {
        Err(StartError::Retention {
            required,
            available,
        }) => {
            assert_eq!(available, 15 * MIB as u64);
            assert_eq!(required, 16 * MIB as u64, "two 8 MiB segments");
        }
        other => panic!("a ring that cannot rotate must not start: {other:?}"),
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
    let logger = start(Retention::continuous(15 * MIB as u64)).unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
    let logger = start(Retention::ring(16 * MIB as u64)).unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
}

/// Every stored record of one output as (pose x, level, resolved importance).
fn stored_importance(dir: &Path) -> Vec<(i32, Level, Option<Importance>)> {
    let (files, active) = closed_files(dir);
    assert_eq!(active, 0, "no active segment may remain after Closed");
    let mut stored = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, 64, 4096).unwrap() {
            let record = message.unwrap();
            let m = record.record.metadata;
            let x = i32::from_le_bytes(record.payload[..4].try_into().unwrap());
            stored.push((x, m.level, m.importance));
        }
    }
    stored.sort_by_key(|(x, ..)| *x);
    stored
}

/// Log one pose per (channel, x) on this thread, retrying capacity off the
/// RT path, then shut down successfully.
fn log_each_and_close(logger: Logger, mut w: Writer, records: &[(Channel<Pose>, i32)]) {
    for &(channel, x) in records {
        loop {
            match w.try_log(channel, &Pose { x, y: 0 }) {
                Ok(Logged::Accepted(_)) => break,
                Ok(Logged::Skipped) => panic!("record {x} skipped"),
                Err(e) if e.is_capacity() => std::thread::yield_now(),
                Err(e) => panic!("record {x}: {e:?}"),
            }
        }
    }
    drop(w);
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    assert!(shutdown.is_success(), "{shutdown:?}");
}

/// TASK-034 S2 (§22.4): `Channel::important` marks one record Important
/// without changing the channel; the plain channel stays Normal. The core
/// stores the resolved importance with every record.
#[test]
fn f25_channel_important_marks_only_that_record_important() {
    use Importance::{Important, Normal};
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let records = [
        (pose, 0),
        (pose.important(), 1),
        (pose.at(Level::Warn).important(), 2),
        (pose.important().at(Level::Debug), 3),
        (pose, 4),
    ];
    let writer = logger.take_writer("control").unwrap();
    log_each_and_close(logger, writer, &records);
    assert_eq!(
        stored_importance(&directory),
        [
            (0, Level::Info, Some(Normal)),
            (1, Level::Info, Some(Important)),
            (2, Level::Warn, Some(Important)),
            (3, Level::Debug, Some(Important)),
            (4, Level::Info, Some(Normal)),
        ]
    );
}

/// TASK-034 S2 (§22.4): `Channel::metadata` carries the `.important()` mark
/// for the advanced raw path, and only that mark: a plain channel leaves the
/// importance to the channel mapping (`None`).
#[test]
fn f26_channel_metadata_carries_the_important_mark() {
    let temp = Temp::new();
    let logger = start(&temp);
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    assert_eq!(pose.metadata(5, 6).importance, None);
    let important = pose.at(Level::Error).important();
    let metadata = important.metadata(5, 6);
    assert_eq!(metadata.importance, Some(Importance::Important));
    assert_eq!(metadata.level, Level::Error);
    assert_eq!((metadata.mono_ns, metadata.real_ns), (5, 6));
    // The mark lives in the copy; the original tag is unchanged.
    assert_eq!(pose.metadata(5, 6).importance, None);
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
}

/// TASK-034 S2 (§22.4): `important_from(Warn)` classifies Info as Normal and
/// Warn/Error as Important (core `ByLevel`), while a channel without it stays
/// Normal at every level. An explicit record importance wins over the
/// mapping in both directions: `.important()` lifts an Info record, and a
/// Normal override through the advanced producer view lowers an Error one.
#[test]
fn f27_important_from_classifies_by_level_and_the_record_override_wins() {
    use Importance::{Important, Normal};
    use dot_logger::capture::RecordOutcome;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel_with::<Pose>(
            "robot/status",
            ChannelOptions::new().important_from(Level::Warn),
        )
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap();
    let directory = logger.directories()[0].clone();
    let status = logger.channel::<Pose>("robot/status").unwrap();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    // The advanced path: an Error record explicitly marked Normal.
    let mut writer = logger.take_writer("control").unwrap();
    let mut metadata = status.at(Level::Error).metadata(writer.now_ns(), 0);
    metadata.importance = Some(Importance::Normal);
    let payload = [9, 0, 0, 0, 0, 0, 0, 0];
    let outcome = writer.producer().try_record_small(metadata, &payload);
    assert!(
        matches!(outcome, Ok(RecordOutcome::Accepted(_))),
        "{outcome:?}"
    );
    let records = [
        (status, 0),
        (status.at(Level::Warn), 1),
        (status.at(Level::Error), 2),
        (status.important(), 3),
        (pose.at(Level::Error), 4),
        (pose.at(Level::Fatal), 5),
    ];
    log_each_and_close(logger, writer, &records);
    assert_eq!(
        stored_importance(&directory),
        [
            (0, Level::Info, Some(Normal)),
            (1, Level::Warn, Some(Important)),
            (2, Level::Error, Some(Important)),
            (3, Level::Info, Some(Important)),
            (4, Level::Error, Some(Normal)),
            (5, Level::Fatal, Some(Normal)),
            (9, Level::Error, Some(Normal)),
        ]
    );
}

/// TASK-034 S2 (§22.4): a writer's Important reserve admits Important records
/// at the moment Normal admission is saturated. Deterministic without holding
/// the worker back: when a Normal record is rejected, the Normal records in
/// this writer's ingress are at most `slots - reserve` and the completion
/// window kept `reserve` free slots after the last accepted sequence. Only
/// this writer can fill either, and the worker can only free space, so the
/// next `reserve` Important records fit whenever the worker runs. (Without a
/// reserve, whether they fit depends on the worker draining in between.)
#[test]
fn f28_important_reserve_admits_important_records_once_normal_ones_are_rejected() {
    const SLOTS: usize = 8;
    const RESERVE: usize = 3;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer_with("control", WriterQuota::small(SLOTS, 64).important(RESERVE))
        .start()
        .unwrap();
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    // Saturate Normal admission. The worker drains concurrently, so how many
    // records this takes varies; the first rejection ends it.
    let mut normal = 0;
    for attempt in 0.. {
        assert!(attempt < 10_000_000, "Normal admission never saturated");
        match writer.try_log(pose, &Pose { x: normal, y: 0 }) {
            Ok(Logged::Accepted(_)) => normal += 1,
            Err(e) if e.is_capacity() => break,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(normal >= (SLOTS - RESERVE) as i32, "{normal}");
    // Right after the rejection, without any retry, the reserve admits them.
    for i in 0..RESERVE as i32 {
        let x = 1_000_000 + i;
        let logged = writer.try_log(pose.important(), &Pose { x, y: 0 });
        assert!(matches!(logged, Ok(Logged::Accepted(_))), "{i}: {logged:?}");
    }
    drop(writer);
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    assert!(shutdown.is_success(), "{shutdown:?}");
    let stored = stored_importance(&directory);
    let expected: Vec<_> = (0..normal)
        .map(|x| (x, Level::Info, Some(Importance::Normal)))
        .chain(
            (0..RESERVE as i32).map(|i| (1_000_000 + i, Level::Info, Some(Importance::Important))),
        )
        .collect();
    assert_eq!(stored, expected);
}

/// TASK-034 S2 (§22.4): a reserve must leave at least one Normal small slot,
/// otherwise every Normal record would be rejected. `plan()` and `start()`
/// refuse it with `InvalidBudget` (like other inconsistent quota values),
/// for a writer's own quota and for the budget default, before anything is
/// created on disk. One slot below the limit is valid and visible in the plan.
#[test]
fn f29_an_important_reserve_must_leave_a_normal_slot() {
    let temp = Temp::new();
    let own = |quota: WriterQuota| {
        Logger::builder()
            .budget(budget())
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<Pose>("robot/pose")
            .writer_with("control", quota)
    };
    let default = |quota: WriterQuota| {
        Logger::builder()
            .budget(budget().writer_quota(quota))
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<Pose>("robot/pose")
            .writer("control")
    };
    for reserve in [8, 9, usize::MAX] {
        let quota = WriterQuota::small(8, 64).important(reserve);
        for builder in [own(quota), default(quota)] {
            assert!(
                matches!(builder.plan(), Err(StartError::InvalidBudget)),
                "{reserve}"
            );
            match builder.start() {
                Err(StartError::InvalidBudget) => {}
                other => panic!("reserve {reserve} must not start: {other:?}"),
            }
        }
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
    // The reserve survives `with_raw` in either order.
    let quota = WriterQuota::small(8, 64).with_raw(2, 1024).important(7);
    assert_eq!(
        quota,
        WriterQuota::small(8, 64).important(7).with_raw(2, 1024)
    );
    let plan = default(quota).plan().unwrap();
    assert_eq!(plan.writer_quota.unwrap().important_slots, 7);
    let logger = own(quota).start().unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
}

/// TASK-034 S2 (§22.4, D3): a channel classified by `important_from` while
/// every writer's Important reserve is 0 is a plan warning, not an error.
/// One writer with a reserve clears it, and so does having no such channel;
/// per-record `.important()` cannot be seen by the plan.
#[test]
fn f30_plan_warns_when_level_importance_has_no_reserve() {
    use dot_logger::logger::{ChannelOptions, PlanWarning};
    let temp = Temp::new();
    let build = |classified: bool, second: WriterQuota| {
        let options = if classified {
            ChannelOptions::new().important_from(Level::Error)
        } else {
            ChannelOptions::new()
        };
        Logger::builder()
            .budget(budget())
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<Pose>("robot/pose")
            .channel_with::<Pose>("robot/status", options)
            .writer("first")
            .writer_with("second", second)
    };
    let warned = |classified, second| {
        build(classified, second)
            .plan()
            .unwrap()
            .warnings
            .contains(&PlanWarning::NoImportantReserve)
    };
    assert!(warned(true, WriterQuota::small(64, 64)));
    assert!(warned(true, WriterQuota::small(64, 64).important(0)));
    assert!(!warned(true, WriterQuota::small(64, 64).important(1)));
    assert!(!warned(false, WriterQuota::small(64, 64)));
    // A warning never blocks start.
    let logger = build(true, WriterQuota::small(64, 64)).start().unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
}

/// TASK-034 S2 (§22.2, 2026-11-15 Human decision): a channel's minimum level
/// is fixed at start with `ChannelOptions::minimum`. Records below it return
/// `Logged::Skipped` on the RT path and are never stored; records at or above
/// it are stored. A channel without the option still admits every level.
#[test]
fn f31_start_time_minimum_level_skips_lower_records() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel_with::<Pose>("robot/pose", ChannelOptions::new().minimum(Level::Warn))
        .channel::<Pose>("robot/all")
        .writer("control")
        .start()
        .unwrap();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let all = logger.channel::<Pose>("robot/all").unwrap();
    let mut w = logger.take_writer("control").unwrap();
    let mut send = |channel: Channel<Pose>, x: i32| loop {
        match w.try_log(channel, &Pose { x, y: 0 }) {
            Err(e) if e.is_capacity() => std::thread::yield_now(),
            other => break other.unwrap(),
        }
    };
    assert_eq!(send(pose.at(Level::Info), 1), Logged::Skipped);
    assert_eq!(send(pose.at(Level::Debug), 2), Logged::Skipped);
    assert!(matches!(send(pose.at(Level::Warn), 3), Logged::Accepted(_)));
    assert!(matches!(
        send(pose.at(Level::Error), 4),
        Logged::Accepted(_)
    ));
    assert!(
        matches!(send(pose, 5), Logged::Skipped),
        "default Info is below Warn"
    );
    assert!(matches!(send(all.at(Level::Trace), 6), Logged::Accepted(_)));
    drop(w);
    let directory = logger.directories()[0].clone();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    let mut stored: Vec<i32> = stored_importance(&directory).iter().map(|r| r.0).collect();
    stored.sort_unstable();
    assert_eq!(stored, [3, 4, 6]);
}

/// Event-window tests (§22.3): one pose channel and one writer on `outputs`.
fn event_logger(outputs: &[(&Path, Retention)]) -> Logger {
    let mut builder = Logger::builder().budget(budget());
    for &(dir, retention) in outputs {
        builder = builder.file_output(dir, retention);
    }
    builder
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()
        .unwrap()
}

/// Log pose `x` at session monotonic `mono`, retrying capacity off the RT path.
/// `Logger::mark_event`, asked again while it fails only because the IO
/// thread did not answer within `4 × sync_every + 1 s` — documented as
/// `Failed` with the output still healthy. On a shared Windows CI disk one
/// sync can take that long (run 45610049980, f32). A failed output, any
/// other error and a persistent timeout are returned as they are.
fn mark_event(
    logger: &Logger,
) -> Result<dot_logger::logger::EventMark, dot_logger::logger::EventError> {
    use dot_logger::logger::EventError;
    for _ in 0..4 {
        match logger.mark_event() {
            Err(EventError::Failed) if !logger.health().outputs.iter().any(|o| o.failed) => {}
            other => return other,
        }
    }
    logger.mark_event()
}

fn log_at(w: &mut Writer, pose: Channel<Pose>, x: i32, mono: u64) {
    loop {
        match w.try_log_at(pose, &Pose { x, y: 0 }, mono, 0) {
            Ok(Logged::Accepted(_)) => return,
            Err(e) if e.is_capacity() => std::thread::yield_now(),
            other => panic!("record {x}: {other:?}"),
        }
    }
}

/// Every stored pose x of one closed output, sorted.
fn stored_xs(dir: &Path) -> Vec<i32> {
    let mut xs: Vec<i32> = stored_poses(dir).iter().map(|p| p.x).collect();
    xs.sort_unstable();
    xs
}

/// Total bytes of the closed segment files of one output.
fn stored_bytes(dir: &Path) -> u64 {
    closed_files(dir)
        .0
        .iter()
        .map(|f| std::fs::metadata(f).unwrap().len())
        .sum()
}

/// Wait until every record admitted before this call is written: a periodic
/// sync that completed after this call was requested after the previous one
/// retired, so its cutoff covers every earlier record.
fn wait_written(logger: &Logger) {
    for _ in 0..2 {
        let since = std::time::Instant::now();
        let (health, synced) =
            health_until_since(logger, Duration::from_secs(5), since, |h, at| {
                h.outputs
                    .iter()
                    .all(|o| o.since_sync.is_some_and(|s| s < at))
            });
        assert!(synced, "no periodic sync within 5 s: {health:?}");
    }
}

const PRE: Duration = Duration::from_millis(100);
const POST: Duration = Duration::from_secs(1);
const HOLD: Duration = Duration::from_secs(3600);

/// Window ids of the event tests: history records `P_*`, future records
/// `B_*`, records before the window `A_*` and after it `C_*`.
const A_BASE: i32 = 0;
const P_BASE: i32 = 1_000_000;
const B_BASE: i32 = 2_000_000;
const C_BASE: i32 = 3_000_000;

/// Log the records of one marked window: 10 history records at
/// `at - PRE / 2` and 10 future records at `at + POST / 2`, then `after`
/// records past the window end. The window times are chosen relative to the
/// mark, so which records it covers does not depend on scheduling.
fn log_window(w: &mut Writer, pose: Channel<Pose>, at: u64, after: i32, c_from: i32) {
    let pre = PRE.as_nanos() as u64;
    let post = POST.as_nanos() as u64;
    for i in 0..10 {
        log_at(w, pose, P_BASE + i, at - pre / 2);
        log_at(w, pose, B_BASE + i, at + post / 2);
    }
    for i in c_from..c_from + after {
        log_at(w, pose, C_BASE + i, at + post + 1 + i as u64);
    }
}

/// TASK-034 S2 (§22.3): a marked window survives ring deletion. A 32 MiB ring
/// (8 MiB segments) may protect 16 MiB. 10,000 records are logged, then the
/// test sleeps longer than the history (`PRE`), so all of them are older
/// than the window. After the mark, 10 history and 10 future records are
/// logged inside the window (times relative to the mark) and 150,000 records
/// after it (about 21 MiB of files), which wraps the ring. Records in the
/// window are all stored; the oldest unprotected records were deleted; the
/// files stay within the ring.
#[test]
fn f32_a_marked_event_window_survives_ring_deletion() {
    use dot_logger::logger::EventWindow;
    const RING: u64 = 32 * MIB as u64;
    let temp = Temp::new();
    let window = EventWindow::new(PRE, POST)
        .hold(HOLD)
        .limits(4, 16 * MIB as u64);
    let logger = event_logger(&[(&temp.0, Retention::ring(RING).events(window))]);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut w = logger.take_writer("control").unwrap();
    let mut last_a = 0;
    for x in 0..10_000 {
        last_a = w.now_ns();
        log_at(&mut w, pose, A_BASE + x, last_a);
    }
    std::thread::sleep(PRE + Duration::from_millis(50));
    let mark = mark_event(&logger).unwrap();
    assert_eq!(mark.outputs(), 1);
    let at = mark.at_ns();
    assert!(
        at - PRE.as_nanos() as u64 > last_a,
        "A is older than the window"
    );
    log_window(&mut w, pose, at, 150_000, 0);
    drop(w);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert_eq!(report.core.totals.failed, 0, "{report:?}");
    assert!(report.is_success(), "{report:?}");
    let stored = stored_xs(&directory);
    let window: Vec<i32> = (P_BASE..P_BASE + 10).chain(B_BASE..B_BASE + 10).collect();
    let kept: Vec<i32> = stored
        .iter()
        .copied()
        .filter(|x| (P_BASE..C_BASE).contains(x))
        .collect();
    assert_eq!(kept, window, "every record in the window is stored");
    assert!(!stored.contains(&A_BASE), "the oldest record was deleted");
    assert!(
        stored.contains(&(C_BASE + 149_999)),
        "the newest record is stored"
    );
    let c = stored.iter().filter(|x| **x >= C_BASE).count();
    assert!(c < 150_000, "older unprotected records were deleted");
    let total = stored_bytes(&directory);
    assert!(total <= RING, "{total} > {RING}");
}

/// TASK-034 S2 (§22.3): `release_event` lifts the protection, so the ring
/// deletes the marked records like any other. A 24 MiB ring (8 MiB segments,
/// 8 MiB protectable) is marked before any record, so the 20 window records
/// (as in f32) are the first ones of the first file and never span two
/// files. 80,000 records after the window (about 11 MiB) wrap the ring with
/// the window protected (file 0 stays while later files are deleted); then
/// the mark is released (twice: the second
/// release finds nothing and is Ok) and 10,000 more records rotate the ring
/// further, deleting the oldest file first.
#[test]
fn f33_a_released_event_window_is_deleted_like_any_other() {
    use dot_logger::logger::EventWindow;
    let temp = Temp::new();
    let window = EventWindow::new(PRE, POST)
        .hold(HOLD)
        .limits(4, 8 * MIB as u64);
    let logger = event_logger(&[(&temp.0, Retention::ring(24 * MIB as u64).events(window))]);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut w = logger.take_writer("control").unwrap();
    // The history start `at - PRE` is then a session time after the origin.
    std::thread::sleep(PRE);
    let mark = mark_event(&logger).unwrap();
    let at = mark.at_ns();
    log_window(&mut w, pose, at, 80_000, 0);
    wait_written(&logger);
    // The ring wrapped around the protected first file: file 0 is kept,
    // the files after it were deleted.
    let sequences: Vec<u64> = closed_files(&directory)
        .0
        .iter()
        .map(|f| f.file_stem().unwrap().to_str().unwrap().parse().unwrap())
        .collect();
    assert!(
        sequences.len() >= 2 && sequences[0] == 0 && sequences[1] > 1,
        "{sequences:?}"
    );
    logger.release_event(mark).unwrap();
    // Releasing twice (or after expiry) leaves nothing to release.
    logger.release_event(mark).unwrap();
    for i in 80_000..90_000 {
        log_at(
            &mut w,
            pose,
            C_BASE + i,
            at + POST.as_nanos() as u64 + 1 + i as u64,
        );
    }
    drop(w);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert_eq!(report.core.totals.failed, 0, "{report:?}");
    assert!(report.is_success(), "{report:?}");
    let stored = stored_xs(&directory);
    assert!(
        !stored.iter().any(|x| (P_BASE..C_BASE).contains(x)),
        "the released window was deleted"
    );
    assert!(!stored.contains(&C_BASE));
    assert!(stored.contains(&(C_BASE + 89_999)));
}

/// TASK-034 S2 (§22.3): more simultaneous marks than `max_events` are
/// `Quota`, and a release frees the slot. With two event outputs one mark
/// protects both (`outputs() == 2`) and the smaller limit (output 1, one
/// slot) decides. No records are logged, so only the event count limits
/// the marks.
#[test]
fn f34_marks_beyond_max_events_are_quota() {
    use dot_logger::logger::{EventError, EventWindow};
    let (a, b) = (Temp::new(), Temp::new());
    let window = |events| {
        EventWindow::new(PRE, POST)
            .hold(HOLD)
            .limits(events, 8 * MIB as u64)
    };
    let ring = Retention::ring(24 * MIB as u64);
    let logger = event_logger(&[
        (&a.0, ring.events(window(3))),
        (&b.0, ring.events(window(1))),
    ]);
    let first = mark_event(&logger).unwrap();
    assert_eq!(first.outputs(), 2);
    for _ in 0..2 {
        assert_eq!(mark_event(&logger).unwrap_err(), EventError::Quota);
    }
    logger.release_event(first).unwrap();
    let second = mark_event(&logger).unwrap();
    assert_ne!(second, first);
    assert_eq!(second.outputs(), 2);
    assert_eq!(mark_event(&logger).unwrap_err(), EventError::Quota);
    logger.release_event(second).unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
}

/// TASK-034 S2 (§22.3): a mark whose window would protect more than
/// `protected_bytes` is `Quota`, and an output that did protect it releases
/// it again. Output 1 (24 MiB ring, 8 MiB segments, 8 MiB protectable, one
/// hour of history) gets 10,000 records of its own channel (about 1.4 MiB:
/// closed files plus the file being written, which counts a whole segment),
/// so its next window needs more than 8 MiB. Output 0 has no records yet and
/// accepts the same mark, so the mark must be rolled back there. Afterwards
/// output 0 gets 10 records inside that window (30 minutes after the mark,
/// well within its one-hour future) followed by 80,000 records after it
/// (about 11 MiB), which wraps its ring: without the rollback the window
/// records would survive (as in f32); with it they are deleted. Output 1
/// keeps all its records and nothing fails.
#[test]
fn f34_a_window_over_protected_bytes_is_quota_and_rolled_back() {
    use dot_logger::logger::{EventError, EventWindow};
    const HOUR: Duration = Duration::from_secs(3600);
    let (a, b) = (Temp::new(), Temp::new());
    let ring = Retention::ring(24 * MIB as u64);
    let logger = Logger::builder()
        .budget(budget())
        .file_output(
            &a.0,
            ring.events(
                EventWindow::new(PRE, HOUR)
                    .hold(HOLD)
                    .limits(4, 8 * MIB as u64),
            ),
        )
        .file_output(
            &b.0,
            ring.events(
                EventWindow::new(HOUR, Duration::from_millis(1))
                    .hold(HOLD)
                    .limits(4, 8 * MIB as u64),
            ),
        )
        .channel_with::<Pose>("robot/pose", ChannelOptions::new().outputs(&[0]))
        .channel_with::<Pose>("robot/other", ChannelOptions::new().outputs(&[1]))
        .writer("control")
        .start()
        .unwrap();
    let (first, second) = (
        logger.directories()[0].clone(),
        logger.directories()[1].clone(),
    );
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let other = logger.channel::<Pose>("robot/other").unwrap();
    let mut w = logger.take_writer("control").unwrap();
    for x in 0..10_000 {
        let now = w.now_ns();
        log_at(&mut w, other, x, now);
    }
    wait_written(&logger);
    let before = w.now_ns();
    assert_eq!(mark_event(&logger).unwrap_err(), EventError::Quota);
    // The mark's time lies after `before` and within two answer deadlines
    // (about 2.2 s) of it, so this is inside its window on output 0.
    let inside = before + HOUR.as_nanos() as u64 / 2;
    for i in 0..10 {
        log_at(&mut w, pose, B_BASE + i, inside);
    }
    let after = before + 2 * HOUR.as_nanos() as u64;
    for i in 0..80_000 {
        log_at(&mut w, pose, C_BASE + i, after + i as u64);
    }
    drop(w);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert_eq!(report.core.totals.failed, 0, "{report:?}");
    assert!(report.is_success(), "{report:?}");
    let stored = stored_xs(&first);
    assert!(
        !stored.iter().any(|x| (B_BASE..C_BASE).contains(x)),
        "the refused mark protects nothing on output 0"
    );
    assert!(stored.contains(&(C_BASE + 79_999)));
    assert_eq!(stored_xs(&second), (0..10_000).collect::<Vec<_>>());
}

/// TASK-034 S2 (§22.3): event windows are checked before anything starts.
/// `mark_event` without an event output is `NotConfigured`. `events` on a
/// continuous output is `InvalidBudget`; a missing hold or missing limits
/// are loss values listed in `Missing`; zero limits are `InvalidBudget`; a
/// protected size that leaves less than two segments unprotected is
/// `Retention` with the ring size it needs. `plan()` and `start()` agree and
/// nothing is created on disk.
#[test]
fn f35_event_windows_are_validated_before_start() {
    use dot_logger::logger::{EventError, EventWindow};
    let temp = Temp::new();
    let plain = start(&temp);
    assert_eq!(plain.mark_event().unwrap_err(), EventError::NotConfigured);
    assert!(plain.shutdown(Duration::from_secs(5)).unwrap().is_success());
    let empty = Temp::new();
    let build = |retention: Retention| {
        Logger::builder()
            .budget(budget())
            .file_output(&empty.0, retention)
            .channel::<Pose>("robot/pose")
            .writer("control")
    };
    let full = EventWindow::new(PRE, POST)
        .hold(HOLD)
        .limits(4, 16 * MIB as u64);
    let ring = Retention::ring(32 * MIB as u64);
    let rejected = |retention: Retention, check: &dyn Fn(&StartError) -> bool| {
        let planned = build(retention).plan().unwrap_err();
        assert!(check(&planned), "plan: {planned:?}");
        let started = build(retention).start().unwrap_err();
        assert!(check(&started), "start: {started:?}");
    };
    rejected(Retention::continuous(32 * MIB as u64).events(full), &|e| {
        matches!(e, StartError::InvalidBudget)
    });
    let missing = |list: &'static [Missing]| move |e: &StartError| matches!(e, StartError::Missing(m) if m == list);
    rejected(
        ring.events(EventWindow::new(PRE, POST).limits(4, 16 * MIB as u64)),
        &missing(&[Missing::EventHold]),
    );
    rejected(
        ring.events(EventWindow::new(PRE, POST).hold(HOLD)),
        &missing(&[Missing::EventLimits]),
    );
    rejected(
        ring.events(EventWindow::new(PRE, POST)),
        &missing(&[Missing::EventHold, Missing::EventLimits]),
    );
    for (events, bytes) in [(0, 16 * MIB as u64), (4, 0)] {
        rejected(
            ring.events(EventWindow::new(PRE, POST).hold(HOLD).limits(events, bytes)),
            &|e| matches!(e, StartError::InvalidBudget),
        );
    }
    rejected(
        ring.events(
            EventWindow::new(PRE, POST)
                .hold(HOLD)
                .limits(4, 16 * MIB as u64 + 1),
        ),
        &|e| {
            matches!(e, StartError::Retention { required, available }
                if *required == 32 * MIB as u64 + 1 && *available == 32 * MIB as u64)
        },
    );
    // A zero window that also holds for zero time could never be protected.
    rejected(
        ring.events(
            EventWindow::new(PRE, Duration::ZERO)
                .hold(Duration::ZERO)
                .limits(4, 16 * MIB as u64),
        ),
        &|e| matches!(e, StartError::InvalidBudget),
    );
    assert_eq!(std::fs::read_dir(&empty.0).unwrap().count(), 0);
    // Exactly two unprotected segments is valid.
    assert!(build(ring.events(full)).plan().is_ok());
}

/// TASK-034 S2 (§22.3): the memory requirement of an event output is exact
/// (the f14 pattern): the catalog's event slots are counted, one byte short
/// is rejected with the same requirement, the requirement itself starts and
/// closes, and `plan()` reports the same number.
#[test]
fn f36_memory_requirement_with_event_windows_is_exact() {
    use dot_logger::logger::EventWindow;
    let temp = Temp::new();
    let make = |memory: usize, events: Option<usize>| {
        let ring = Retention::ring(32 * MIB as u64);
        let retention = match events {
            Some(n) => ring.events(
                EventWindow::new(PRE, POST)
                    .hold(HOLD)
                    .limits(n, 16 * MIB as u64),
            ),
            None => ring,
        };
        Logger::builder()
            .budget(budget().memory_bytes(memory))
            .file_output(&temp.0, retention)
            .channel::<Pose>("robot/pose")
            .writer("control")
    };
    let plain = reported_requirement(&|m| make(m, None));
    let few = reported_requirement(&|m| make(m, Some(4)));
    let many = reported_requirement(&|m| make(m, Some(1000)));
    assert!(plain < few && few < many, "{plain} {few} {many}");
    for (events, required) in [(4, few), (1000, many)] {
        match make(4096, Some(events)).plan() {
            Err(StartError::Budget {
                required: planned, ..
            }) => assert_eq!(planned, required),
            other => panic!("plan must report the same shortfall: {other:?}"),
        }
        assert_eq!(
            make(required, Some(events)).plan().unwrap().required_bytes,
            required
        );
        match make(required - 1, Some(events)).start() {
            Err(StartError::Budget {
                required: again, ..
            }) => assert_eq!(again, required),
            other => panic!("one byte short must fail: {other:?}"),
        }
        let logger = make(required, Some(events)).start().unwrap();
        assert!(
            logger
                .shutdown(Duration::from_secs(10))
                .unwrap()
                .is_success()
        );
    }
}

/// REV-055 RV-138: expired marks free their quota before a new mark,
/// without waiting for the periodic sweep (deliberately sixty seconds away).
#[test]
fn f37_a_new_mark_reclaims_expired_quota_before_periodic_sync() {
    use dot_logger::logger::EventWindow;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_secs(60))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(
            &temp.0,
            Retention::ring(32 * MIB as u64).events(
                EventWindow::new(Duration::from_nanos(1), Duration::ZERO)
                    .hold(Duration::from_secs(1))
                    .limits(1, 16 * MIB as u64),
            ),
        )
        .channel::<Pose>("pose")
        .writer("control")
        .start()
        .unwrap();
    let mark = mark_event(&logger).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let next = mark_event(&logger).expect("expired slot must be reusable immediately");
    assert_ne!(mark.id(), next.id());
    logger.release_event(mark).unwrap();
    logger.release_event(next).unwrap();
    assert!(
        logger
            .shutdown(Duration::from_secs(5))
            .unwrap()
            .is_success()
    );
}

fn stored_revisions(dir: &Path) -> Vec<(i32, Level, Option<Importance>, u64)> {
    let (files, active) = closed_files(dir);
    assert_eq!(active, 0, "no active segment may remain after Closed");
    let mut stored = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        let reader = NativeReader::new(&bytes, 64, 3).unwrap();
        let revision = reader.info().revision;
        for record in reader {
            let record = record.unwrap();
            assert_eq!(record.record.revision, revision);
            let m = record.record.metadata;
            let x = i32::from_le_bytes(record.payload[..4].try_into().unwrap());
            stored.push((x, m.level, m.importance, record.record.revision));
        }
    }
    stored.sort_by_key(|(x, ..)| *x);
    stored
}

/// Log one pose that must be admitted, retrying capacity off the RT path.
fn accept(writer: &mut Writer, channel: Channel<Pose>, x: i32) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        assert!(std::time::Instant::now() < deadline, "admission deadline");
        match writer.try_log(channel, &Pose { x, y: 0 }) {
            Ok(Logged::Accepted(_)) => return,
            Ok(Logged::Skipped) => panic!("record {x} skipped"),
            Err(e) if e.is_capacity() => std::thread::yield_now(),
            Err(e) => panic!("record {x}: {e:?}"),
        }
    }
}

fn close(logger: Logger) {
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    assert!(shutdown.is_success(), "{shutdown:?}");
}

/// TASK-034 S2 (§22.2): `set_channel` raises a channel's minimum level at
/// runtime and lowers it again. Each change returns the new revision; asking
/// for the policy already in effect returns that revision without posting a
/// new one. Stored records carry the revision they were admitted under.
#[test]
fn f38_set_channel_raises_and_lowers_the_level_at_runtime() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    accept(&mut writer, pose, 0);
    assert_eq!(logger.set_channel(pose, Level::Warn, 1), Ok(2));
    assert_eq!(logger.set_channel(pose, Level::Warn, 1), Ok(2));
    assert_eq!(
        writer.try_log(pose, &Pose { x: 1, y: 0 }),
        Ok(Logged::Skipped)
    );
    accept(&mut writer, pose.at(Level::Warn), 2);
    assert_eq!(logger.set_channel(pose, Level::Trace, 1), Ok(3));
    accept(&mut writer, pose.at(Level::Debug), 3);
    accept(&mut writer, pose, 4);
    drop(writer);
    close(logger);
    let normal = Some(Importance::Normal);
    assert_eq!(
        stored_revisions(&directory),
        [
            (0, Level::Info, normal, 1),
            (2, Level::Warn, normal, 2),
            (3, Level::Debug, normal, 3),
            (4, Level::Info, normal, 3),
        ]
    );
}

/// TASK-034 S2 (§22.2): `sample_every = 3` keeps the first and every third
/// Normal record, while Important records (`.important()`, §22.4) bypass
/// sampling and do not advance its count. Deterministic: 64 slots never fill
/// with these 12 records, so no attempt is retried.
#[test]
fn f39_sampling_keeps_every_third_normal_record_and_every_important_one() {
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    assert_eq!(logger.set_channel(pose, Level::Trace, 3), Ok(2));
    let sequence = [
        (pose, 0, true),
        (pose.important(), 100, true),
        (pose, 1, false),
        (pose, 2, false),
        (pose.important(), 101, true),
        (pose, 3, true),
        (pose, 4, false),
        (pose, 5, false),
        (pose, 6, true),
        (pose.important(), 102, true),
        (pose, 7, false),
        (pose, 8, false),
    ];
    for (channel, x, kept) in sequence {
        let logged = writer.try_log(channel, &Pose { x, y: 0 }).unwrap();
        assert_eq!(
            matches!(logged, Logged::Accepted(_)),
            kept,
            "{x}: {logged:?}"
        );
    }
    drop(writer);
    close(logger);
    let (normal, important) = (Some(Importance::Normal), Some(Importance::Important));
    assert_eq!(
        stored_revisions(&directory),
        [
            (0, Level::Info, normal, 2),
            (3, Level::Info, normal, 2),
            (6, Level::Info, normal, 2),
            (100, Level::Info, important, 2),
            (101, Level::Info, important, 2),
            (102, Level::Info, important, 2),
        ]
    );
}

/// TASK-034 S2 (§22.2, D1): a change needs every producer to have applied the
/// previous one. A taken writer that stays idle makes the next change `Busy`
/// (after the bounded wait, here `drop_deadline` = 3 s) until it calls
/// `Writer::refresh`. Writers the logger still holds (never taken) and
/// writers already dropped never cause `Busy`.
#[test]
fn f40_an_idle_taken_writer_makes_the_next_change_busy_until_it_refreshes() {
    use dot_logger::logger::ConfigError;
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget().drop_deadline(Duration::from_secs(3)))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("active")
        .writer("idle")
        .writer("spare")
        .start()
        .unwrap();
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut active = logger.take_writer("active").unwrap();
    let mut idle = logger.take_writer("idle").unwrap();
    // The first change is always accepted.
    assert_eq!(logger.set_channel(pose, Level::Warn, 1), Ok(2));
    accept(&mut active, pose.at(Level::Warn), 0);
    // `idle` has not applied revision 2 yet.
    assert_eq!(
        logger.set_channel(pose, Level::Error, 1),
        Err(ConfigError::Busy)
    );
    assert_eq!(idle.refresh(), 2);
    assert_eq!(logger.set_channel(pose, Level::Error, 1), Ok(3));
    // A dropped writer is acknowledged by the logger; `active` refreshes.
    assert_eq!(active.refresh(), 3);
    drop(idle);
    assert_eq!(logger.set_channel(pose, Level::Trace, 1), Ok(4));
    accept(&mut active, pose, 1);
    drop(active);
    close(logger);
    let normal = Some(Importance::Normal);
    assert_eq!(
        stored_revisions(&directory),
        [(0, Level::Warn, normal, 2), (1, Level::Info, normal, 4)]
    );
}

/// TASK-034 S2 (§22.2, D1): the tracing connection's internal writer is held
/// by the logger, so consecutive changes succeed even when no event is ever
/// emitted.
#[cfg(feature = "tracing-adapter")]
#[test]
fn f41_the_idle_tracing_writer_never_makes_a_change_busy() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget().drop_deadline(Duration::from_secs(3)))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<Pose>("robot/pose")
        .writer("control")
        .tracing(
            "app/log",
            ::tracing::Level::INFO,
            WriterQuota::small(8, 512),
        )
        .start()
        .unwrap();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    for (expected, level) in [(2, Level::Warn), (3, Level::Error), (4, Level::Info)] {
        assert_eq!(logger.set_channel(pose, level, 1), Ok(expected));
        assert_eq!(writer.refresh(), expected);
    }
    drop(writer);
    close(logger);
}

/// TASK-034 S2 (§22.2): `sample_every = 0` and a channel issued by another
/// logger are `Invalid`; nothing is posted, so the next valid change still
/// gets revision 2.
#[test]
fn f42_invalid_changes_are_rejected_without_posting() {
    use dot_logger::logger::ConfigError;
    let (temp_a, temp_b) = (Temp::new(), Temp::new());
    let (a, b) = (start(&temp_a), start(&temp_b));
    let pose = b.channel::<Pose>("robot/pose").unwrap();
    let foreign = a.channel::<Pose>("robot/pose").unwrap();
    assert_eq!(
        b.set_channel(pose, Level::Warn, 0),
        Err(ConfigError::Invalid)
    );
    assert_eq!(
        b.set_channel(foreign, Level::Warn, 1),
        Err(ConfigError::Invalid)
    );
    assert_eq!(b.set_channel(pose, Level::Warn, 1), Ok(2));
    close(a);
    close(b);
}

#[test]
fn f43_runtime_files_keep_revisions_and_session_cumulative_loss() {
    use dot_logger::loss::{Cause, Scope};
    use dot_logger::storage::LossReader;
    let temp = Temp::new();
    let logger = start(&temp);
    let directory = logger.directories()[0].clone();
    let pose = logger.channel::<Pose>("robot/pose").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    accept(&mut writer, pose, 0);
    assert_eq!(logger.set_channel(pose, Level::Warn, 1), Ok(2));
    for _ in 0..3 {
        assert_eq!(
            writer.try_log(pose, &Pose { x: 1, y: 0 }),
            Ok(Logged::Skipped)
        );
    }
    accept(&mut writer, pose.at(Level::Warn), 2);
    assert_eq!(logger.set_channel(pose, Level::Trace, 3), Ok(3));
    for x in 10..15 {
        writer.try_log(pose, &Pose { x, y: 0 }).unwrap();
    }
    drop(writer);
    close(logger);
    let mut reports = Vec::new();
    let mut session = None;
    let mut revisions = Vec::new();
    for file in closed_files(&directory).0 {
        let bytes = std::fs::read(file).unwrap();
        let info = NativeReader::new(&bytes, 64, 1).unwrap().info();
        assert_eq!(*session.get_or_insert(info.session), info.session);
        revisions.push(info.revision);
        reports.extend(
            LossReader::new(&bytes, 64, 1)
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        );
    }
    assert_eq!(revisions, [1, 2, 3]);
    assert!(
        reports
            .iter()
            .all(|r| r.session == session.unwrap() && r.epoch == 1)
    );
    let deltas = dot_logger::loss::summarize(&reports, 4096).unwrap();
    let row = deltas
        .iter()
        .find(|d| {
            d.counter.scope == Scope::IntentionalSkip
                && d.counter.cause == Cause::Policy
                && d.counter.channel == Some(1)
        })
        .unwrap();
    assert_eq!(
        (row.counter.count, row.delta, row.tail_confirmed),
        (6, Some(6), true)
    );
    assert_eq!(
        stored_revisions(&directory)
            .iter()
            .map(|(x, ..)| *x)
            .collect::<Vec<_>>(),
        [0, 2, 10, 13]
    );
}

#[test]
fn f44_native_control_topic_collisions_fail_before_creating_a_namespace() {
    for topic in [".logger/meta", ".logger/loss"] {
        let temp = Temp::new();
        let result = Logger::builder()
            .budget(budget())
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<Pose>(topic)
            .writer("control")
            .start();
        assert!(result.is_err(), "reserved topic {topic} accepted");
        assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
    }
}

#[test]
fn large_native_loss_checkpoints_fit_facade_storage_limits() {
    let temp = Temp::new();
    // One output still exceeds both legacy limits with this many counter rows.
    let mut builder = Logger::builder()
        .budget(budget().memory_bytes(256 * MIB))
        .file_output(&temp.0, Retention::continuous(2 << 30));
    for channel in 0..128 {
        builder = builder.channel::<Pose>(&format!("perf/{channel:03}"));
    }
    for producer in 0..128 {
        builder = builder.writer(&format!("p{producer:03}"));
    }
    builder.plan().unwrap();
    let logger = builder.start().unwrap();
    let directory = logger.directories()[0].clone();
    let channel = logger.channel::<Pose>("perf/000").unwrap();
    let mut writer = logger.take_writer("p000").unwrap();
    let expected = Pose { x: 51, y: -7 };
    assert!(matches!(
        writer.try_log(channel, &expected),
        Ok(Logged::Accepted(_))
    ));
    drop(writer);
    assert!(
        logger
            .shutdown(Duration::from_secs(20))
            .unwrap()
            .is_success()
    );
    let (files, active) = closed_files(&directory);
    assert_eq!(active, 0);
    let mut payloads = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        let summary = mcap::Summary::read(&bytes).unwrap().unwrap();
        assert!(
            summary
                .channels
                .values()
                .any(|channel| channel.topic == ".logger/loss")
        );
        // Without losses each checkpoint of 346,624 registered rows is one
        // empty version-2 part covering them all (ADR-013 2026-11-21, EV-101).
        let reports = dot_logger::storage::LossReader::new(&bytes, 8, 128)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(reports.len() >= 2);
        for report in &reports {
            let range = report.range.unwrap();
            assert_eq!((report.part, range.end, range.rows), (0, 346_624, 346_624));
            assert!(report.counts.is_empty() && report.parts == 5_416);
        }
        assert!(
            dot_logger::loss::summarize(&reports, 64)
                .unwrap()
                .is_empty()
        );
        for item in NativeReader::new(&bytes, 8, 128).unwrap() {
            payloads.push(item.unwrap().payload.to_vec());
        }
    }
    assert_eq!(payloads, [vec![51, 0, 0, 0, 249, 255, 255, 255]]);
}

/// Write batches never keep a writer's raw pool until `batch_wait`: each
/// writer goes on borrowing originals although the hold is far longer than
/// this test waits, however many writers, outputs or IO threads share the
/// batches, and whatever the other writers' pools hold.
#[test]
fn write_batches_never_hold_a_whole_raw_pool() {
    use dot_logger::capture::{CaptureError, Importance};
    use dot_logger::pool::RawRecordOutcome;
    use std::time::Instant;
    // Raw slots of each writer, outputs, IO threads.
    let shapes: [(&[usize], usize, usize); 5] = [
        (&[8], 1, 1),
        (&[8, 8, 8], 1, 1),
        (&[8, 64], 1, 1),
        (&[8], 2, 2),
        (&[8], 3, 1),
    ];
    for shape in shapes {
        let (pools, outputs, io_threads) = shape;
        let temp = Temp::new();
        // Only the raw rule can end a hold: no periodic sync, and a batch
        // limit (half of all slots) above the smallest raw pool.
        let mut builder = Logger::builder().budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_secs(600))
                .drop_deadline(Duration::from_secs(3))
                .io_threads(io_threads)
                .batching(256, Duration::from_secs(600))
                .writer_quota(WriterQuota::small(64, 64)),
        );
        for output in 0..outputs {
            builder = builder
                .file_output(&temp.0, Retention::ring(64 * MIB as u64))
                .channel_with::<[u8]>(
                    &format!("camera{output}"),
                    ChannelOptions::new().outputs(&[output]),
                );
        }
        for (w, slots) in pools.iter().enumerate() {
            builder = builder.writer_with(
                &format!("w{w}"),
                WriterQuota::small(64, 64).with_raw(*slots, 4096),
            );
        }
        let logger = builder.start().unwrap();
        let channels: Vec<_> = (0..outputs)
            .map(|o| logger.channel::<[u8]>(&format!("camera{o}")).unwrap())
            .collect();
        let mut writers: Vec<_> = (0..pools.len())
            .map(|w| logger.take_writer(&format!("w{w}")).unwrap())
            .collect();
        let deadline = Instant::now() + Duration::from_secs(20);
        // The writers take turns, so their records share every batch.
        for i in 0..35 {
            for (w, writer) in writers.iter_mut().enumerate() {
                let metadata = channels[i % outputs].metadata(writer.now_ns(), 0);
                let mut producer = writer.producer();
                let mut loan = loop {
                    match producer.try_acquire(4096, Importance::Normal) {
                        Ok(loan) => break loan,
                        Err(CaptureError::Capacity) => assert!(
                            Instant::now() < deadline,
                            "{shape:?}: writer {w} has no raw slot for record {i}"
                        ),
                        Err(e) => panic!("{e:?}"),
                    }
                    std::thread::sleep(Duration::from_millis(1));
                };
                loan.payload_mut().fill(i as u8);
                assert!(matches!(
                    producer.try_record_raw(metadata, loan),
                    Ok(RawRecordOutcome::Accepted(_))
                ));
            }
        }
        drop(writers);
        let report = match logger.shutdown(Duration::from_secs(10)).unwrap() {
            Shutdown::Closed(report) => report,
            other => panic!("{shape:?}: shutdown must close: {other:?}"),
        };
        assert!(report.is_success(), "{shape:?}: {report:?}");
    }
}

/// Shutdown writes a held batch at once: a hold longer than the shutdown
/// deadline neither delays nor fails it.
#[test]
fn shutdown_does_not_wait_for_the_batch_hold() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            budget()
                .sync_every(Duration::from_secs(600))
                .batching(256, Duration::from_secs(600)),
        )
        .file_output(&temp.0, Retention::ring(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    writer.try_log(blob, &[1_u8; 8][..]).unwrap();
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
}

/// REV-136 RV-590 (Human 2026-12-28): very many channels and very few slots
/// make the direct write path need more memory than the other one. The plan
/// says so, and a budget that is too small for it is refused with both amounts.
#[test]
fn f_a_direct_path_that_needs_more_memory_warns_and_a_short_budget_is_refused() {
    use dot_logger::logger::{PlanWarning, WritePath};
    let temp = Temp::new();
    let logger = |memory: usize, channels: usize| {
        let mut logger = Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(memory)
                    .sync_every(Duration::from_secs(1))
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(4, 64)),
            )
            .file_output(&temp.0, Retention::continuous(1 << 30));
        for i in 0..channels {
            logger = logger.channel::<[u8]>(&format!("c{i}"));
        }
        for i in 0..32 {
            logger = logger.writer(&format!("w{i}"));
        }
        logger
    };
    let few = logger(1 << 30, 100).plan().unwrap();
    assert_eq!((few.write_path, few.warnings), (WritePath::Direct, vec![]));

    let plan = logger(1 << 30, 5000).plan().unwrap();
    assert_eq!(plan.write_path, WritePath::Direct);
    let [
        PlanWarning::DirectMemory {
            required_bytes,
            dispatched_bytes,
        },
    ] = plan.warnings[..]
    else {
        panic!("{:?}", plan.warnings);
    };
    assert_eq!(required_bytes, plan.required_bytes);
    assert!(dispatched_bytes < required_bytes);
    // What was enough for the other path is refused before any file is made.
    match logger(dispatched_bytes, 5000).start() {
        Err(StartError::Budget {
            required,
            available,
            ..
        }) => assert_eq!((required, available), (required_bytes, dispatched_bytes)),
        other => panic!("{:?}", other.map(|_| ())),
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
    logger(required_bytes, 5000).plan().unwrap();
}
