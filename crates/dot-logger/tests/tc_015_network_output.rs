//! TC-015 stage 2 (TASK-050 S1, API §25.2): declaring the network output.
//!
//! Output names, the one-listener rule (H4), channel selection by name and
//! index, the copy ring's sizing and the start of a file + network
//! configuration (S1), and the network-only logger (S3, MS-013 §5.8 and
//! §5.10). The network thread and its accounting are tested with a real
//! subscriber in `dot-logger-client/tests/tc_015_network.rs` (S2).
#![cfg(all(feature = "remote", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::adapters::remote::{RemoteLimits, ServerConfig};
use dot_logger::logger::{
    Budget, ChannelOptions, Durability, EncodeError, EventError, HealthState, Logger,
    LoggerBuilder, Missing, NetworkOutput, PlanWarning, Preset, Record, Retention, Schema,
    Shutdown, StartError, WriterQuota,
};
use std::path::PathBuf;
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
            "dot-logger-tc015n-{}-{nanos}-{}",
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

fn budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .sync_every(Duration::from_millis(20))
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(64, 64))
}

fn server() -> ServerConfig {
    ServerConfig {
        enabled: true,
        ..Default::default()
    }
}

fn limits() -> RemoteLimits {
    RemoteLimits {
        connections: 2,
        subscriptions: 2,
        commands: 2,
        message_bytes: 32 * 1024,
        record_bytes: 64,
        subscription_records: 64,
        subscription_bytes: 64 * 64,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(5),
    }
}

fn network() -> NetworkOutput {
    NetworkOutput::new(server()).limits(limits())
}

/// Budget, one channel and one writer; outputs come from the caller.
fn base() -> LoggerBuilder {
    Logger::builder()
        .budget(budget())
        .channel::<Pose>("pose")
        .writer("w")
}

fn plan_error(builder: &LoggerBuilder) -> StartError {
    builder.plan().expect_err("plan must be rejected")
}

/// Case ①: no output of any kind is `Missing::Output` (renamed from
/// `FileOutput`), from `plan()` and `start()` alike.
#[test]
fn no_output_of_any_kind_is_missing_output() {
    for error in [plan_error(&base()), base().start().expect_err("start")] {
        match error {
            StartError::Missing(missing) => assert_eq!(missing, vec![Missing::Output]),
            other => panic!("{other:?}"),
        }
    }
}

/// H4: one network output, and not next to the legacy `remote()` listener.
#[test]
fn second_listener_is_a_conflict() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let twice = base()
        .file_output(&dir.0, ring)
        .network_output("n", network())
        .network_output("m", network());
    let with_remote = base()
        .file_output(&dir.0, ring)
        .network_output("n", network())
        .remote_with(server(), limits());
    for builder in [twice, with_remote] {
        assert!(matches!(plan_error(&builder), StartError::Conflict));
        assert!(matches!(builder.start(), Err(StartError::Conflict)));
    }
}

/// Output names are non-empty and unique among outputs; a channel may share
/// a name with an output.
#[test]
fn output_names_are_unique_and_non_empty() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let same = base()
        .file_output_named("a", &dir.0, ring)
        .network_output("a", network());
    let empty = base().file_output_named("", &dir.0, ring);
    for builder in [same, empty] {
        assert!(matches!(plan_error(&builder), StartError::Duplicate));
    }
    let shared_with_topic = base()
        .file_output_named("pose", &dir.0, ring)
        .network_output("n", network());
    shared_with_topic.plan().unwrap();
}

/// A selection is non-empty, without repeats, names declared outputs, and
/// uses indices or names but not both on one channel.
#[test]
fn channel_selection_errors_are_invalid_outputs() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let with = |options: ChannelOptions| {
        Logger::builder()
            .budget(budget())
            .file_output_named("f", &dir.0, ring)
            .network_output("n", network())
            .channel_with::<Pose>("pose", options)
            .writer("w")
    };
    for options in [
        ChannelOptions::new().outputs_named(&[]),
        ChannelOptions::new().outputs_named(&["x"]),
        ChannelOptions::new().outputs_named(&["n", "n"]),
        ChannelOptions::new().outputs(&[0]).outputs_named(&["n"]),
        // Indices name file outputs only: the network output has none.
        ChannelOptions::new().outputs(&[1]),
    ] {
        assert!(
            matches!(
                plan_error(&with(options.clone())),
                StartError::InvalidOutputs
            ),
            "{options:?}"
        );
    }
    for options in [
        ChannelOptions::new().outputs_named(&["n"]),
        ChannelOptions::new().outputs_named(&["f", "n"]),
        ChannelOptions::new().outputs(&[0]),
    ] {
        with(options).plan().unwrap();
    }
}

/// A named file output is still a file output for indices: selecting it by
/// name or by index gives the same plan, and an unnamed `file_output` keeps
/// its index between named ones.
#[test]
fn file_selected_by_name_or_index_plans_alike() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let with = |options: ChannelOptions| {
        Logger::builder()
            .budget(budget())
            .file_output_named("a", &dir.0, ring)
            .file_output(&dir.0, ring)
            .file_output_named("c", &dir.0, ring)
            .channel_with::<Pose>("pose", options)
            .writer("w")
            .plan()
            .unwrap()
    };
    assert_eq!(
        with(ChannelOptions::new().outputs_named(&["c"])),
        with(ChannelOptions::new().outputs(&[2]))
    );
    assert_eq!(
        with(ChannelOptions::new().outputs_named(&["a", "c"])),
        with(ChannelOptions::new().outputs(&[0, 2]))
    );
}

/// The copy ring is charged to the external partition next to the server
/// buffers: with the same limits, a network output reserves more external
/// memory than the legacy listener, by at least its payload area.
#[test]
fn network_output_ring_is_reserved_in_external() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let legacy = base()
        .file_output(&dir.0, ring)
        .remote_with(server(), limits())
        .plan()
        .unwrap();
    let small = base()
        .file_output(&dir.0, ring)
        .network_output("n", network().ring(4, 4096))
        .plan()
        .unwrap();
    let large = base()
        .file_output(&dir.0, ring)
        .network_output("n", network().ring(4, 4096 + 64 * 1024))
        .plan()
        .unwrap();
    assert!(small.memory.external_bytes >= legacy.memory.external_bytes + 4096);
    assert_eq!(
        large.memory.external_bytes - small.memory.external_bytes,
        64 * 1024
    );
    assert_eq!(
        large.required_bytes - small.required_bytes,
        64 * 1024,
        "the ring adds exactly its bytes to the requirement"
    );
}

/// The ring holds at least one record of the largest slot and the per-turn
/// copy budget fits one; otherwise the budget is invalid (MS-013 §5.1).
#[test]
fn ring_and_copy_budget_must_fit_the_largest_record() {
    let dir = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    for output in [
        network().ring(0, 4096),
        network().ring(4, 63),
        network().copy_bytes_per_turn(63),
    ] {
        let builder = base().file_output(&dir.0, ring).network_output("n", output);
        assert!(matches!(plan_error(&builder), StartError::InvalidBudget));
    }
    base()
        .file_output(&dir.0, ring)
        .network_output("n", network().ring(1, 64).copy_bytes_per_turn(64))
        .plan()
        .unwrap();
}

/// TASK-058: the derived default subscription window is at least 128 records
/// and min(128 x the largest slot, 8 MiB), and at most 8 MiB (was: the slots'
/// sum capped at 4 MiB). The plan charges exactly those limits:
/// - 128 raw slots of 64 KiB (8 MiB of slots): only the byte cap moves, and
///   each of the four subscriptions and the network copy ring (which follows
///   the window) costs exactly 4 MiB more than with the old 4 MiB window;
/// - 64 raw slots of 64 KiB (68 records, 4 MiB + 1 KiB of slots) now derive
///   128 records and 8 MiB, the same as giving those limits explicitly.
///
/// Configurations whose slots already exceed both floors keep their slot sum
/// (the `l1_remote` golden is unchanged).
#[test]
fn the_default_window_charges_128_records_up_to_8_mib() {
    let builder = |raw_slots: usize, limits: Option<RemoteLimits>| {
        let network = match limits {
            None => NetworkOutput::new(server()),
            Some(l) => NetworkOutput::new(server()).limits(l),
        };
        Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(512 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(4, 256).with_raw(raw_slots, 64 * 1024)),
            )
            .network_output("n", network)
            .channel::<Pose>("pose")
            .writer("w")
    };
    let required = |raw_slots, limits| builder(raw_slots, limits).plan().unwrap().required_bytes;
    let limits = |records: usize, bytes: usize| RemoteLimits {
        connections: 4,
        subscriptions: 4,
        commands: 4,
        message_bytes: 32 * 1024,
        record_bytes: 64 * 1024,
        subscription_records: records,
        subscription_bytes: bytes,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(5),
    };
    let derived = required(128, None);
    assert_eq!(derived, required(128, Some(limits(4 + 128, 8 * MIB))));
    assert_eq!(
        derived - required(128, Some(limits(4 + 128, 4 * MIB))),
        (4 + 1) * 4 * MIB
    );
    assert_eq!(required(64, None), required(64, Some(limits(128, 8 * MIB))));
}

/// TASK-058 S1b: `NetworkOutput::window(records, bytes)` replaces only the
/// subscription window (`subscription_records`, `subscription_bytes`) of the
/// limits in use — the derived defaults or explicit `limits`, whatever the
/// call order — and the copy ring follows it unless `ring` is set. `records`
/// ≥ 1 and `bytes` ≥ the record limit, or `StartError::InvalidBudget`.
#[test]
fn a_window_replaces_only_the_subscription_window() {
    const RECORD: usize = 64 * 1024;
    let required = |network: NetworkOutput| {
        Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(512 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(4, 256).with_raw(1, RECORD)),
            )
            .network_output("n", network)
            .channel::<Pose>("pose")
            .writer("w")
            .plan()
            .map(|p| p.required_bytes)
    };
    // The derived limits of this quota, with another window.
    let limits = |records: usize, bytes: usize| RemoteLimits {
        connections: 4,
        subscriptions: 4,
        commands: 4,
        message_bytes: 32 * 1024,
        record_bytes: RECORD,
        subscription_records: records,
        subscription_bytes: bytes,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(5),
    };
    let net = || NetworkOutput::new(server());
    let small = required(net().window(16, MIB)).unwrap();
    assert_eq!(small, required(net().limits(limits(16, MIB))).unwrap());
    assert!(
        small < required(net()).unwrap(),
        "a smaller window costs less"
    );
    // Over explicit limits, in either order.
    assert_eq!(
        small,
        required(net().limits(limits(128, 8 * MIB)).window(16, MIB)).unwrap()
    );
    assert_eq!(
        small,
        required(net().window(16, MIB).limits(limits(128, 8 * MIB))).unwrap()
    );
    // An explicit ring is kept.
    assert_eq!(
        required(net().window(16, MIB).ring(128, 8 * MIB)).unwrap(),
        required(net().limits(limits(16, MIB)).ring(128, 8 * MIB)).unwrap()
    );
    // `Debug` shows the window (REV-106 RV-427); the server is left out.
    let shown = format!("{:?}", net().window(16, MIB));
    assert!(
        shown.contains(&format!("window: Some((16, {MIB}))")),
        "{shown}"
    );
    for (records, bytes) in [(0, MIB), (16, RECORD - 1)] {
        assert!(
            matches!(
                required(net().window(records, bytes)),
                Err(StartError::InvalidBudget)
            ),
            "window({records}, {bytes})"
        );
    }
}

/// Network-only budget: `drop_deadline` is still needed, `sync_every` is
/// not.
fn network_only_budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(64, 64))
}

fn network_only() -> LoggerBuilder {
    Logger::builder()
        .budget(network_only_budget())
        .network_output("n", network())
        .channel::<Pose>("pose")
        .writer("w")
}

/// MS-013 §5.8: without a file output every channel goes to the network
/// output and nothing is synchronized — `Plan::sync_every` is ZERO and
/// `sync_every` is not required; `drop_deadline` still is.
#[test]
fn a_network_only_plan_has_no_periodic_sync_and_needs_a_drop_deadline() {
    let plan = network_only().plan().unwrap();
    assert_eq!(plan.sync_every, Duration::ZERO);
    assert!(plan.memory.external_bytes > 0);
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    let without_deadline = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .network_output("n", network())
        .channel::<Pose>("pose")
        .writer("w");
    match plan_error(&without_deadline) {
        StartError::Missing(missing) => assert_eq!(missing, vec![Missing::DropDeadline]),
        other => panic!("{other:?}"),
    }
}

/// A `sync_every` given without a file output is accepted with
/// `PlanWarning::Unused(SyncEvery)`; a preset does not report it as filled.
#[test]
fn sync_every_without_a_file_output_is_unused() {
    let given = Logger::builder()
        .budget(network_only_budget().sync_every(Duration::from_millis(20)))
        .network_output("n", network())
        .channel::<Pose>("pose")
        .writer("w");
    let plan = given.plan().unwrap();
    assert_eq!(plan.sync_every, Duration::ZERO);
    assert_eq!(plan.warnings, vec![PlanWarning::Unused(Missing::SyncEvery)]);
    let logger = given.start().unwrap();
    let _ = logger.shutdown(Duration::from_secs(5)).unwrap();
    let preset = Logger::builder()
        .preset(Preset::control(100))
        .network_output("n", NetworkOutput::new(server()))
        .channel::<Pose>("pose")
        .writer("w")
        .plan()
        .unwrap();
    assert_eq!(preset.sync_every, Duration::ZERO);
    assert!(
        !preset.preset_filled.contains(&Missing::SyncEvery),
        "{preset:?}"
    );
    assert!(
        !preset
            .warnings
            .contains(&PlanWarning::Unused(Missing::SyncEvery))
    );
}

/// Without a file there is nothing to synchronize ahead: no memory for the disk
/// thread, and both the plan and the running logger say so.
#[test]
fn sync_ahead_without_a_file_output_is_reported() {
    let with = |budget: Budget| {
        Logger::builder()
            .budget(budget)
            .network_output("n", network())
            .channel::<Pose>("pose")
            .writer("w")
    };
    let plain = with(network_only_budget()).plan().unwrap();
    let asked = with(network_only_budget().sync_ahead(true));
    let plan = asked.plan().unwrap();
    assert_eq!(plan.warnings, vec![PlanWarning::NoSyncAhead]);
    assert_eq!(plan.required_bytes, plain.required_bytes);
    let logger = asked.start().unwrap();
    assert_eq!(logger.health().sync_ahead, Some(false));
    let _ = logger.shutdown(Duration::from_secs(5)).unwrap();
}

/// A network-only logger starts with no file and no IO thread: no
/// directory, `Durability::None`, no per-file health, event windows are
/// `NotConfigured`, records are accepted, and shutdown closes with every
/// record observer-only (no completion target, MS-013 §5.1 case ④).
#[test]
fn a_network_only_logger_runs_and_closes_without_files() {
    let logger = network_only().start().unwrap();
    assert!(logger.directories().is_empty());
    assert!(logger.remote_addr().is_some());
    let health = logger.health();
    assert_eq!(health.durability, Durability::None);
    assert!(health.outputs.is_empty());
    assert_eq!(health.state, HealthState::Running);
    assert!(matches!(
        logger.mark_event(),
        Err(EventError::NotConfigured)
    ));
    let pose = logger.channel::<Pose>("pose").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for _ in 0..100 {
        while let Err(error) = writer.try_log(pose, &Pose) {
            assert!(error.is_capacity(), "{error:?}");
            std::thread::yield_now();
        }
    }
    // A burst larger than the 64-entry ring may count `ring_full`; every
    // copied record is taken with no subscriber.
    let begun = std::time::Instant::now();
    loop {
        let n = logger.health().network.unwrap();
        let l1 = n.observed;
        // The ring adds up with L1 in a fresh reading only.
        assert!(l1.is_conserved(), "{n:?}");
        assert!(n.stale || n.ring.is_conserved(), "{n:?}");
        if !n.stale && l1.observed.records == 100 && n.ring.no_subscriber == l1.copied {
            assert_eq!(l1.copied.records + l1.ring_full.records, 100, "{n:?}");
            break;
        }
        assert!(begun.elapsed() < Duration::from_secs(5), "{n:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(writer);
    match logger.shutdown(Duration::from_secs(5)).unwrap() {
        Shutdown::Closed(report) => {
            assert!(report.is_success(), "{report:?}");
            let totals = report.core.totals;
            assert_eq!(
                (totals.records, totals.assigned, totals.complete),
                (100, 0, 0),
                "{report:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A network-only plan has no IO thread: its worker partition lacks the IO
/// thread stack (and that output's IO batch) of the same plan with a file
/// output (MS-013 §5.10: host, listener and network thread). Only a `ring`
/// output, which deletes files, adds the stack of the disk thread.
#[test]
fn a_network_only_plan_reserves_no_io_thread() {
    let dir = Temp::new();
    let worker = |retention: &[Retention]| {
        let mut builder = Logger::builder()
            .budget(network_only_budget().sync_every(Duration::from_millis(20)))
            .network_output("n", network())
            .channel::<Pose>("pose")
            .writer("w");
        for &r in retention {
            builder = builder.file_output(&dir.0, r);
        }
        builder.plan().unwrap().memory.worker_bytes
    };
    let continuous = Retention::continuous(256 * MIB as u64);
    let ring = Retention::ring(256 * MIB as u64);
    let only = network_only().plan().unwrap().memory.worker_bytes;
    let extra = worker(&[continuous]) - only;
    assert!(
        (2 * MIB..2 * MIB + 64 * 1024).contains(&extra),
        "one IO thread stack and one output's batch: {extra}"
    );
    assert_eq!(worker(&[ring]) - worker(&[continuous]), 256 * 1024);
    // One disk thread serves every ring output.
    assert_eq!(
        worker(&[ring, ring]) - worker(&[continuous, continuous]),
        256 * 1024
    );
}

/// MS-013 §5.10 budget boundary: the plan's requirement is exactly what a
/// network-only start reserves. `memory_bytes = required` starts and
/// `required − 1` is a budget error, for the default limits, the most
/// writers and the smallest message size.
#[test]
fn a_network_only_budget_boundary_is_exact() {
    fn many() -> LoggerBuilder {
        (0..16).fold(
            Logger::builder()
                .network_output("n", network())
                .channel::<Pose>("pose"),
            |b, i| b.writer(&format!("w{i}")),
        )
    }
    fn small_messages() -> LoggerBuilder {
        Logger::builder()
            .network_output(
                "n",
                NetworkOutput::new(server()).limits(RemoteLimits {
                    message_bytes: 2048,
                    ..limits()
                }),
            )
            .channel::<Pose>("pose")
            .writer("w")
    }
    fn default_limits() -> LoggerBuilder {
        Logger::builder()
            .network_output("n", NetworkOutput::new(server()))
            .channel::<Pose>("pose")
            .writer("w")
    }
    type Case = (&'static str, fn() -> LoggerBuilder);
    let cases: [Case; 3] = [
        ("default limits", default_limits),
        ("16 writers", many),
        ("2 KiB messages", small_messages),
    ];
    for (name, builder) in cases {
        let required = builder()
            .budget(network_only_budget())
            .plan()
            .unwrap()
            .required_bytes;
        let exact = builder()
            .budget(network_only_budget().memory_bytes(required))
            .start()
            .unwrap_or_else(|e| panic!("{name}: exact budget: {e:?}"));
        let _ = exact.shutdown(Duration::from_secs(5)).unwrap();
        match builder()
            .budget(network_only_budget().memory_bytes(required - 1))
            .start()
        {
            Err(StartError::Budget { .. }) => {}
            other => panic!("{name}: one byte short: {other:?}"),
        }
    }
}

/// A file + network configuration starts, serves a listener, records to the
/// file exactly as before and closes successfully.
#[test]
fn file_and_network_output_start_and_close() {
    let temp = Temp::new();
    let dir = temp.sub("f");
    let logger = Logger::builder()
        .budget(budget())
        .file_output_named("f", &dir, Retention::ring(256 * MIB as u64))
        .network_output("n", network())
        .channel::<Pose>("files")
        .channel_with::<Pose>("both", ChannelOptions::new().outputs_named(&["f", "n"]))
        .channel_with::<Pose>("net", ChannelOptions::new().outputs_named(&["n"]))
        .writer("w")
        .start()
        .unwrap();
    assert!(logger.remote_addr().is_some());
    let mut writer = logger.take_writer("w").unwrap();
    for topic in ["files", "both", "net"] {
        let channel = logger.channel::<Pose>(topic).unwrap();
        for _ in 0..32 {
            while let Err(error) = writer.try_log(channel, &Pose) {
                assert!(error.is_capacity(), "{error:?}");
                std::thread::yield_now();
            }
        }
    }
    drop(writer);
    match logger.shutdown(Duration::from_secs(5)).unwrap() {
        Shutdown::Closed(report) => {
            assert!(report.is_success(), "{report:?}");
            // Observer-only records end at once with no target (case ④):
            // 96 records, 64 file assignments, all complete.
            let totals = report.core.totals;
            assert_eq!(
                (totals.records, totals.assigned, totals.complete),
                (96, 64, 64),
                "{report:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}
