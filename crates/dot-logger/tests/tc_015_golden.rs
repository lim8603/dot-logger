//! TC-015 stage 0 (TASK-048 S1): legacy golden for the output refactoring.
//!
//! MS-013 stages 1 and 2 must pass this file **without editing it**. It pins
//! what the file-only facade does today, through public observations only:
//! the exact `Plan` of representative configurations, output IDs and their
//! namespaces, periodic sync of every file output, start-failure cleanup and
//! file durability on success. The remote tap rules (first file output only,
//! written prefix on a partial write) are pinned in the client crate's
//! `tc_015_golden_tap.rs`, which can subscribe.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(any(unix, windows))]

use dot_logger::logger::{
    Budget, Channel, ChannelOptions, EncodeError, EventWindow, Level, Logger, LoggerBuilder, Plan,
    Preset, Record, Retention, Schema, Shutdown, StartError, WritePath, Writer, WriterQuota,
};
use dot_logger::storage::{LossReader, NativeReader, RetentionError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MIB: usize = 1024 * 1024;

struct Pose;
impl Record for Pose {
    const SCHEMA: Schema = Schema::new(0x504f_5345, 1, "le-i32x2");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        out.get_mut(..8).ok_or(EncodeError)?.fill(0);
        Ok(8)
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
            "dot-logger-tc015g-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn sub(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir(&path).unwrap();
        path
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// Plan golden
// ---------------------------------------------------------------------------

/// Representative configurations, by name. `plan()` never touches the
/// directory, so one path serves every case.
fn plan_cases(dir: &Path) -> Vec<(&'static str, LoggerBuilder)> {
    let ring = Retention::ring(256 * MIB as u64);
    #[cfg_attr(
        not(any(feature = "remote", feature = "tracing-adapter")),
        allow(unused_mut)
    )]
    let mut cases = vec![
        (
            // The L1 recipe: preset, one file, one channel, one writer.
            "l1_control_1khz",
            Logger::builder()
                .preset(Preset::control(1000))
                .file_output(dir, Retention::ring(64 << 20))
                .channel::<Pose>("robot/pose")
                .writer("control"),
        ),
        (
            // Explicit budget, three outputs, index routing, mixed writers.
            "explicit_three_outputs",
            Logger::builder()
                .budget(
                    Budget::new()
                        .memory_bytes(64 * MIB)
                        .sync_every(Duration::from_millis(20))
                        .drop_deadline(Duration::from_secs(3))
                        .writer_quota(WriterQuota::small(64, 64)),
                )
                .file_output(dir, ring)
                .file_output(dir, ring)
                .file_output(dir, Retention::continuous(32 * MIB as u64))
                .channel_with::<Pose>("a", ChannelOptions::new().outputs(&[0]))
                .channel_with::<[u8]>("b", ChannelOptions::new().outputs(&[1, 2]))
                .channel::<Pose>("all")
                .writer("default")
                .writer_with(
                    "frames",
                    WriterQuota::small(16, 256)
                        .with_raw(2, 64 * 1024)
                        .important(4),
                ),
        ),
        (
            // Preset over a partial budget, two IO threads, batching.
            "partial_budget_io_threads",
            Logger::builder()
                .budget(
                    Budget::new()
                        .io_threads(2)
                        .batching(32, Duration::from_millis(2)),
                )
                .preset(Preset::sensor(200, 4096))
                .file_output(dir, ring)
                .file_output(dir, ring)
                .channel::<[u8]>("scan")
                .writer("sensor"),
        ),
        (
            // Event windows, telemetry and a level classification.
            "events_telemetry",
            Logger::builder()
                .preset(Preset::control(100))
                .file_output(
                    dir,
                    Retention::ring(256 * MIB as u64).events(
                        EventWindow::new(Duration::from_secs(5), Duration::from_secs(5))
                            .hold(Duration::from_secs(60))
                            .limits(4, 32 * MIB as u64),
                    ),
                )
                .telemetry()
                .channel_with::<Pose>(
                    "robot/pose",
                    ChannelOptions::new().important_from(Level::Warn),
                )
                .writer("control"),
        ),
    ];
    #[cfg(feature = "remote")]
    cases.push((
        // L1 plus the default remote limits (the C5 tap configuration).
        "l1_remote",
        Logger::builder()
            .preset(Preset::control(1000))
            .file_output(dir, Retention::ring(64 << 20))
            .channel::<Pose>("robot/pose")
            .writer("control")
            .remote(dot_logger::adapters::remote::ServerConfig {
                enabled: true,
                ..Default::default()
            }),
    ));
    #[cfg(feature = "tracing-adapter")]
    cases.push((
        // L1 plus the tracing connection.
        "l1_tracing",
        Logger::builder()
            .preset(Preset::control(1000))
            .file_output(dir, Retention::ring(64 << 20))
            .channel::<Pose>("robot/pose")
            .writer("control")
            .tracing("log", ::tracing::Level::INFO, WriterQuota::small(64, 256)),
    ));
    cases
}

/// Everything a `Plan` reports, flattened so that later additions to `Plan`
/// or `MemoryBudget` do not change what this golden compares.
fn flatten(plan: &Plan) -> String {
    let m = &plan.memory;
    let quota = plan.writer_quota.map(|q| {
        (
            q.small_slots,
            q.small_slot_bytes,
            q.raw_slots,
            q.raw_slot_bytes,
            q.important_slots,
        )
    });
    format!(
        "total={} input={} raw={} output={} external={} control={} worker={} \
         required={} sync_every={:?} drop_deadline={:?} batch={} quota={quota:?} \
         filled={:?} warnings={:?}",
        m.total_bytes,
        m.input_bytes,
        m.raw_bytes,
        m.output_bytes,
        m.external_bytes,
        m.control_bytes,
        m.worker_bytes,
        plan.required_bytes,
        plan.sync_every,
        plan.drop_deadline,
        plan.batch_records,
        plan.preset_filled,
        plan.warnings,
    )
}

/// `flatten` of each case: (name, every platform but Apple, Apple). Apple
/// values were read on the CI macOS 15 arm64 runner (both toolchains agree):
/// its std allocates a lock's storage on first use, which the facade counts
/// (64 bytes per warmed lock), and a few partitions differ by a few more
/// bytes there. Captured at `ed2b66a` (v0.1.1); an Intel Mac is not covered.
/// One approved change since (2026-12-11, REV-095 RV-378, Human 「예약
/// 산식에 포함」): each subscription's send share grew from two messages to
/// five messages and 20 B, so `l1_remote` (4 subscriptions of 32 KiB) has
/// 393,296 B more external and the preset's 10 % on top. The Apple line is that same step
/// computed from its old values (`need + ceil(need / 10)`); CI confirms it.
/// A second approved change (2026-12-26, ADR-020): `l1_control_1khz` and
/// `l1_tracing` write their file straight from the writers' queues, which are
/// twice as long, without copies, output queue and completion ledger. Their
/// Apple lines add what the lock storage and the sizes of the types that hold a
/// lock differ by there (required +400, control +136, worker +192).
/// A second change: the ingress queue has room for the raw slots beside the
/// small ones. Input grew by 32 B per writer and 160 B per raw slot; worker by
/// 8 B per writer and, with a raw pool, 16 B per writer and output. The Apple
/// lines are again that step computed from their old values.
/// A third change (approved 2026-12-24): a `ring` output, which every case
/// has, adds the 256 KiB stack of the thread that closes deleted files to
/// worker and the requirement. Apple's lines are computed the same way.
/// A fourth change: finished records go back to the dispatcher in a locked
/// list. Output grew by 32 B and 8 B per output, and on Apple by the lock's
/// 64 B, before the preset's 10 % on top; the Apple lines are computed.
const PLAN_GOLDEN: &[(&str, &str, &str)] = &[
    (
        "l1_control_1khz",
        "total=14462264 input=1041024 raw=0 output=8961640 external=0 control=1798 worker=4457802 required=13147512 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
        "total=14462704 input=1041024 raw=0 output=8961752 external=0 control=1934 worker=4457994 required=13147912 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
    ),
    (
        "explicit_three_outputs",
        "total=67108864 input=44352 raw=131072 output=62467701 external=0 control=6046 worker=4459693 required=40821783 sync_every=20ms drop_deadline=3s batch=41 quota=Some((64, 64, 0, 0, 0)) filled=[] warnings=[]",
        "total=67108864 input=44352 raw=131072 output=62467373 external=0 control=6182 worker=4459885 required=40822327 sync_every=20ms drop_deadline=3s batch=41 quota=Some((64, 64, 0, 0, 0)) filled=[] warnings=[]",
    ),
    (
        "partial_budget_io_threads",
        "total=26048907 input=145024 raw=1024000 output=18207435 external=0 control=96480 worker=6575968 required=23680824 sync_every=1s drop_deadline=3s batch=32 quota=Some((250, 256, 250, 4096, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
        "total=26049426 input=145024 raw=1024000 output=18207690 external=0 control=96552 worker=6576160 required=23681296 sync_every=1s drop_deadline=3s batch=32 quota=Some((250, 256, 250, 4096, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
    ),
    (
        "events_telemetry",
        "total=13539073 input=105024 raw=0 output=8877841 external=0 control=98310 worker=4457898 required=12308248 sync_every=1s drop_deadline=3s batch=62 quota=Some((125, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[NoImportantReserve]",
        "total=13539592 input=105024 raw=0 output=8877960 external=0 control=98518 worker=4458090 required=12308720 sync_every=1s drop_deadline=3s batch=62 quota=Some((125, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[NoImportantReserve]",
    ),
    (
        "l1_remote",
        "total=28492243 input=521024 raw=0 output=11438904 external=9758800 control=182219 worker=6591296 required=25902039 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
        "total=28493035 input=521024 raw=0 output=11439112 external=9759120 control=182291 worker=6591488 required=25902759 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
    ),
    (
        "l1_tracing",
        "total=16844573 input=1095296 raw=0 output=11287001 external=0 control=3356 worker=4458920 required=15313248 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
        "total=16845013 input=1095296 raw=0 output=11287113 external=0 control=3492 worker=4459112 required=15313648 sync_every=1s drop_deadline=3s batch=256 quota=Some((1250, 256, 0, 0, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
    ),
];

/// Plans that differ with feature `profiling`: every raw slot carries an
/// 8-byte stamp, which the plan charges like the rest of the slot (one more
/// `Slot` word in control, taken from the 10 % output share). Non-Apple lines
/// only; Apple's with the feature on are not recorded, so those two are not
/// compared there.
#[cfg(feature = "profiling")]
const PROFILING_GOLDEN: &[(&str, &str)] = &[
    (
        "explicit_three_outputs",
        "total=67108864 input=44352 raw=131072 output=62467685 external=0 control=6062 worker=4459693 required=40821799 sync_every=20ms drop_deadline=3s batch=41 quota=Some((64, 64, 0, 0, 0)) filled=[] warnings=[]",
    ),
    (
        "partial_budget_io_threads",
        "total=26051107 input=145024 raw=1024000 output=18207635 external=0 control=98480 worker=6575968 required=23682824 sync_every=1s drop_deadline=3s batch=32 quota=Some((250, 256, 250, 4096, 0)) filled=[Memory, SyncEvery, DropDeadline, WriterQuota] warnings=[]",
    ),
];

/// The exact `Plan` of each representative configuration is unchanged, and
/// `start()` reserves exactly what `plan()` reported.
#[test]
fn golden_plan_of_representative_configurations() {
    let temp = Temp::new();
    let mut mismatches = Vec::new();
    for (name, builder) in plan_cases(&temp.0) {
        let (_, other, apple) = PLAN_GOLDEN
            .iter()
            .find(|(n, ..)| *n == name)
            .unwrap_or_else(|| panic!("no golden for {name}"));
        let expected = if cfg!(target_vendor = "apple") {
            apple
        } else {
            other
        };
        #[cfg(feature = "profiling")]
        let expected = match PROFILING_GOLDEN.iter().find(|(n, _)| *n == name) {
            Some(_) if cfg!(target_vendor = "apple") => continue,
            Some((_, profiled)) => profiled,
            None => expected,
        };
        let plan = builder.plan().unwrap();
        let dispatched = ["partial_budget_io_threads", "l1_remote"].contains(&name);
        assert_eq!(
            plan.write_path == WritePath::Dispatched,
            dispatched,
            "{name}"
        );
        let actual = flatten(&plan);
        if actual != *expected {
            mismatches.push(format!(
                "{name}:\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

// ---------------------------------------------------------------------------
// Running sessions
// ---------------------------------------------------------------------------

fn budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .sync_every(Duration::from_millis(20))
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(64, 64))
}

/// Send `payload` on this (non-RT) thread, retrying capacity.
fn send(writer: &mut Writer, channel: Channel<[u8]>, payload: &[u8]) {
    while let Err(error) = writer.try_log(channel, payload) {
        assert!(error.is_capacity(), "{error:?}");
        std::thread::yield_now();
    }
}

/// One output directory after Closed: (file info, (channel, payload) records,
/// loss reports) of every closed segment in sequence order.
struct Stored {
    infos: Vec<dot_logger::storage::FileInfo>,
    records: Vec<(u32, Vec<u8>)>,
    loss_observers: Vec<u32>,
}

fn read_output(dir: &Path) -> Stored {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        match path.extension().and_then(|e| e.to_str()) {
            Some("mcap") => files.push(path),
            other => panic!("only closed segments may remain after success: {other:?} {path:?}"),
        }
    }
    files.sort_by_key(|p| {
        p.file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap()
    });
    let mut stored = Stored {
        infos: Vec::new(),
        records: Vec::new(),
        loss_observers: Vec::new(),
    };
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        // NativeReader checks the chunk, data and summary CRCs.
        let reader = NativeReader::new(&bytes, 4096, 8).unwrap();
        stored.infos.push(reader.info());
        for message in reader {
            let message = message.unwrap();
            stored
                .records
                .push((message.record.metadata.channel_id, message.payload.to_vec()));
        }
        for report in LossReader::new(&bytes, 4096, 8).unwrap() {
            stored.loss_observers.push(report.unwrap().observer);
        }
    }
    stored
}

/// Output IDs are the file declaration order from 1, each output owns
/// `<directory>/<session>/<id>`, every file of an output carries that ID and
/// the session, the channel routing is kept, and on success every routed
/// record is in a closed, CRC-checked segment with no `.active` left.
#[test]
fn golden_output_ids_namespaces_and_durable_routing() {
    let temp = Temp::new();
    let a = temp.sub("a");
    let b = temp.sub("b");
    let ring = Retention::ring(256 * MIB as u64);
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&a, ring)
        .file_output(&a, ring)
        .file_output(&b, Retention::continuous(64 * MIB as u64))
        .channel_with::<[u8]>("first", ChannelOptions::new().outputs(&[0]))
        .channel_with::<[u8]>("rest", ChannelOptions::new().outputs(&[2, 1]))
        .channel::<[u8]>("all")
        .writer("w")
        .start()
        .unwrap();
    let directories = logger.directories().to_vec();
    assert_eq!(directories.len(), 3);
    let session = directories[0].parent().unwrap().to_path_buf();
    let name = session.file_name().unwrap().to_str().unwrap().to_owned();
    assert_eq!(name.len(), 32, "{name}");
    assert!(name.bytes().all(|c| c.is_ascii_hexdigit()), "{name}");
    assert_eq!(directories[0], a.join(&name).join("1"));
    assert_eq!(directories[1], a.join(&name).join("2"));
    assert_eq!(directories[2], b.join(&name).join("3"));

    let channels = ["first", "rest", "all"].map(|t| logger.channel::<[u8]>(t).unwrap());
    let mut writer = logger.take_writer("w").unwrap();
    let mut sent = Vec::new();
    for i in 0..300_u32 {
        let index = (i % 3) as usize;
        let payload = i.to_le_bytes();
        send(&mut writer, channels[index], &payload);
        sent.push((index as u32 + 1, payload.to_vec()));
    }
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
    assert!(report.unconfirmed.is_empty(), "{report:?}");
    // 100 records per channel: first → 1 output, rest → 2, all → 3.
    let assignments = 100 * (1 + 2 + 3);
    for totals in [report.core.totals, report.core.required] {
        assert_eq!(totals.records, 300, "{report:?}");
        assert_eq!(totals.assigned, assignments, "{report:?}");
        assert_eq!(totals.complete, assignments, "{report:?}");
        assert_eq!(
            (
                totals.failed,
                totals.dropped,
                totals.unknown,
                totals.pending
            ),
            (0, 0, 0, 0),
            "{report:?}"
        );
    }

    let routed = [&[1_u32, 3][..], &[2, 3], &[2, 3]];
    for (index, dir) in directories.iter().enumerate() {
        let stored = read_output(dir);
        let id = index as u32 + 1;
        assert!(!stored.infos.is_empty(), "output {id} has no segment");
        for (sequence, info) in (0_u64..).zip(&stored.infos) {
            assert_eq!(info.target, id, "{info:?}");
            assert_eq!(format!("{:032x}", info.session), name);
            assert_eq!(info.sequence, sequence, "{info:?}");
            assert_eq!((info.revision, info.producers, info.channels), (1, 1, 3));
        }
        let expected: Vec<_> = sent
            .iter()
            .filter(|(channel, _)| routed[index].contains(channel))
            .cloned()
            .collect();
        assert_eq!(stored.records, expected, "output {id}");
        assert!(!stored.loss_observers.is_empty(), "output {id}");
        assert!(
            stored.loss_observers.iter().all(|&o| o == id),
            "output {id}"
        );
    }
}

/// The periodic sync covers every file output, including one that no
/// channel routes to: its `since_sync` becomes `Some` while the session runs.
#[test]
fn golden_periodic_sync_covers_every_file_output() {
    let temp = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let logger = Logger::builder()
        .budget(budget())
        .file_output(temp.sub("a"), ring)
        .file_output(temp.sub("b"), ring)
        .channel_with::<[u8]>("only_a", ChannelOptions::new().outputs(&[0]))
        .writer("w")
        .start()
        .unwrap();
    let only_a = logger.channel::<[u8]>("only_a").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let begun = std::time::Instant::now();
    let mut i = 0_u32;
    let synced = loop {
        send(&mut writer, only_a, &i.to_le_bytes());
        i += 1;
        let health = logger.health();
        assert_eq!(health.outputs.len(), 2);
        if health.outputs.iter().all(|o| o.since_sync.is_some()) {
            break health;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "every output must pass a periodic sync: {health:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(
        synced
            .outputs
            .iter()
            .all(|o| !o.failed && o.failed_records == 0)
    );
    drop(writer);
    let directories = logger.directories().to_vec();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    assert_eq!(read_output(&directories[0]).records.len(), i as usize);
    let idle = read_output(&directories[1]);
    assert!(idle.records.is_empty());
    assert!(
        !idle.infos.is_empty(),
        "the idle output still publishes a segment"
    );
}

/// A start that fails at a later output removes the namespaces the earlier
/// outputs created, in the same and in another base directory, and leaves
/// the base directories exactly as they were.
#[test]
fn golden_start_failure_at_a_later_output_removes_earlier_namespaces() {
    let temp = Temp::new();
    let a = temp.sub("a");
    let b = temp.sub("b");
    let ring = Retention::ring(256 * MIB as u64);
    let impossible = ring.reserve(1 << 62);
    let layouts: [&[(&Path, Retention)]; 3] = [
        &[(&a, ring), (&a, impossible)],
        &[(&a, ring), (&b, impossible)],
        &[(&a, ring), (&b, ring), (&a, impossible)],
    ];
    for outputs in layouts {
        let builder = outputs
            .iter()
            .fold(
                Logger::builder().budget(budget()),
                |builder, (dir, retention)| builder.file_output(dir, *retention),
            )
            .channel::<[u8]>("c")
            .writer("w");
        match builder.start() {
            Err(StartError::Storage(RetentionError::Capacity)) => {}
            Err(error) => panic!("unexpected error {error:?}"),
            Ok(_) => panic!("an unsatisfiable free-space floor must not start"),
        }
        for dir in [&a, &b] {
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0, "{dir:?}");
        }
    }
}
