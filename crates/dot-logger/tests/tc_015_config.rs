//! TC-015 stage 3 (TASK-051 S1, API §25.3): the shared configuration type.
//!
//! `LoggerConfig` merges with code declarations in call order: outputs are
//! replaced as a whole (H7), channel policies and writer quotas are assigned
//! field by field, the budget merges the fields a call sets, and
//! `LoggerBuilder::explain` reports where every value came from. Merge errors
//! come before the existing start validation (RV-318).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::logger::{
    Budget, ChannelOptions, EncodeError, Level, Logger, LoggerBuilder, LoggerConfig, Missing,
    PlanWarning, Record, Retention, Schema, Shutdown, StartError, ValueSource, WriterQuota,
};
use dot_logger::platform::Requirement;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MIB: usize = 1024 * 1024;
const RING: u64 = 64 * 1024 * 1024;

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
            "dot-logger-tc015c-{}-{nanos}-{}",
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

fn quota() -> WriterQuota {
    WriterQuota::small(64, 64)
}

fn budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .sync_every(Duration::from_millis(20))
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(quota())
}

/// Code declares the channel type and the writer name only.
fn code() -> LoggerBuilder {
    Logger::builder()
        .budget(budget())
        .channel::<Pose>("pose")
        .writer("w")
}

fn dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

fn ring() -> Retention {
    Retention::ring(RING)
}

fn file_config(name: &str) -> LoggerConfig {
    LoggerConfig::new().file_output(name, dir(name), ring())
}

fn keys(builder: &LoggerBuilder, prefix: &str) -> Vec<(String, ValueSource)> {
    builder
        .explain()
        .unwrap()
        .entries()
        .iter()
        .filter(|(key, _)| key.starts_with(prefix))
        .cloned()
        .collect()
}

fn source(builder: &LoggerBuilder, key: &str) -> ValueSource {
    builder.explain().unwrap().get(key).unwrap()
}

fn err(builder: &LoggerBuilder) -> StartError {
    builder.plan().unwrap_err()
}

// --- outputs (H7, RV-309·310) ---

#[test]
fn config_outputs_replace_every_earlier_output() {
    let b = code()
        .file_output_named("a", dir("a"), ring())
        .config(file_config("b"));
    assert_eq!(
        keys(&b, "output."),
        vec![("output.b".into(), ValueSource::Config { call: 0 })]
    );
    b.plan().unwrap();
}

#[test]
fn config_without_outputs_keeps_them_and_code_outputs_are_appended() {
    let b = code()
        .file_output_named("a", dir("a"), ring())
        .config(LoggerConfig::new().budget(Budget::new().drop_deadline(Duration::from_secs(1))))
        .file_output_named("c", dir("c"), ring());
    assert_eq!(
        keys(&b, "output."),
        vec![
            ("output.a".into(), ValueSource::Code),
            ("output.c".into(), ValueSource::Code),
        ]
    );
}

#[test]
fn three_calls_keep_or_replace_by_the_last_config() {
    // config(A) → code output → config(B without outputs): kept.
    let kept = code()
        .config(file_config("x"))
        .file_output_named("y", dir("y"), ring())
        .config(LoggerConfig::new());
    assert_eq!(
        keys(&kept, "output."),
        vec![
            ("output.x".into(), ValueSource::Config { call: 0 }),
            ("output.y".into(), ValueSource::Code),
        ]
    );
    // config(A) → code output → config(B with an output): replaced.
    let replaced = code()
        .config(file_config("x"))
        .file_output_named("y", dir("y"), ring())
        .config(file_config("z"));
    assert_eq!(
        keys(&replaced, "output."),
        vec![("output.z".into(), ValueSource::Config { call: 1 })]
    );
}

#[test]
fn same_name_after_replacement_is_duplicate() {
    let b = code()
        .config(file_config("x"))
        .file_output_named("x", dir("x2"), ring());
    assert!(matches!(err(&b), StartError::Duplicate));
}

#[test]
fn numeric_selection_is_refused_once_outputs_were_replaced() {
    let numeric = || {
        Logger::builder()
            .budget(budget())
            .channel_with::<Pose>("pose", ChannelOptions::new().outputs(&[0]))
            .writer("w")
    };
    // No replacement: the index keeps its meaning.
    numeric().file_output(dir("a"), ring()).plan().unwrap();
    // Replaced: refused.
    let b = numeric()
        .file_output(dir("a"), ring())
        .config(file_config("b"));
    assert!(matches!(err(&b), StartError::InvalidOutputs));
    // An output-less config later does not clear the replacement.
    let b = numeric()
        .config(file_config("b"))
        .config(LoggerConfig::new());
    assert!(matches!(err(&b), StartError::InvalidOutputs));
}

#[test]
fn a_name_selection_overrides_an_earlier_numeric_one() {
    let b = Logger::builder()
        .budget(budget())
        .channel_with::<Pose>("pose", ChannelOptions::new().outputs(&[0]))
        .writer("w")
        .config(
            file_config("b")
                .file_output("c", dir("c"), ring())
                .channel("pose", ChannelOptions::new().outputs_named(&["c"])),
        );
    b.plan().unwrap();
    assert_eq!(
        source(&b, "channel.pose.outputs"),
        ValueSource::Config { call: 0 }
    );
}

#[test]
fn numeric_selection_inside_a_config_is_invalid() {
    let b = code()
        .file_output(dir("a"), ring())
        .config(LoggerConfig::new().channel("pose", ChannelOptions::new().outputs(&[0])));
    assert!(matches!(err(&b), StartError::InvalidOutputs));
}

#[test]
fn mixed_selection_in_one_options_is_invalid_in_code_and_config() {
    let mixed = || ChannelOptions::new().outputs(&[0]).outputs_named(&["a"]);
    let b = Logger::builder()
        .budget(budget())
        .file_output_named("a", dir("a"), ring())
        .channel_with::<Pose>("pose", mixed())
        .writer("w");
    assert!(matches!(err(&b), StartError::InvalidOutputs));
    let b = code()
        .file_output_named("a", dir("a"), ring())
        .config(LoggerConfig::new().channel("pose", mixed()));
    assert!(matches!(err(&b), StartError::InvalidOutputs));
}

#[test]
fn a_reference_to_a_replaced_name_is_invalid_outputs() {
    let b = code()
        .config(file_config("x").channel("pose", ChannelOptions::new().outputs_named(&["x"])))
        .config(file_config("y"));
    assert!(matches!(err(&b), StartError::InvalidOutputs));
}

#[test]
fn a_config_policy_may_name_a_code_output() {
    let b = code()
        .file_output_named("disk", dir("disk"), ring())
        .config(
            LoggerConfig::new().channel("pose", ChannelOptions::new().outputs_named(&["disk"])),
        );
    b.plan().unwrap();
}

#[test]
fn reserved_names_cannot_be_declared_or_referenced() {
    let b = code().file_output_named("a#1", dir("a"), ring());
    assert!(matches!(err(&b), StartError::Duplicate));
    let b = code().config(file_config("a#1"));
    assert!(matches!(err(&b), StartError::Duplicate));
    let b = Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .channel_with::<Pose>("pose", ChannelOptions::new().outputs_named(&["file#0"]))
        .writer("w");
    assert!(matches!(err(&b), StartError::InvalidOutputs));
}

// --- declaration vs assignment (RV-311) ---

#[test]
fn a_config_policy_survives_a_later_registration() {
    let b = Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .config(LoggerConfig::new().channel("pose", ChannelOptions::new().minimum(Level::Warn)))
        .channel::<Pose>("pose")
        .writer("w");
    assert_eq!(
        source(&b, "channel.pose.minimum"),
        ValueSource::Config { call: 0 }
    );
    assert_eq!(source(&b, "channel.pose.outputs"), ValueSource::Default);
}

#[test]
fn a_config_quota_survives_a_later_writer_registration() {
    let big = WriterQuota::small(128, 64);
    let from_config = Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .config(LoggerConfig::new().writer_quota("w", big))
        .writer("w");
    assert_eq!(
        source(&from_config, "writer.w.quota"),
        ValueSource::Config { call: 0 }
    );
    let from_code = Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .writer_with("w", big);
    assert_eq!(from_config.plan().unwrap(), from_code.plan().unwrap());
    // A later explicit quota replaces it.
    let b = from_config_then(big, WriterQuota::small(32, 64));
    assert_eq!(
        source(&b, "writer.w.quota"),
        ValueSource::Config { call: 1 }
    );
}

fn from_config_then(first: WriterQuota, second: WriterQuota) -> LoggerBuilder {
    Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .writer("w")
        .config(LoggerConfig::new().writer_quota("w", first))
        .config(LoggerConfig::new().writer_quota("w", second))
}

#[test]
fn registering_twice_in_code_is_still_duplicate() {
    let b = code().file_output(dir("a"), ring()).writer("w");
    assert!(matches!(err(&b), StartError::Duplicate));
    let b = code().file_output(dir("a"), ring()).channel::<Pose>("pose");
    assert!(matches!(err(&b), StartError::Duplicate));
}

#[test]
fn a_topic_or_writer_only_in_the_config_is_undeclared() {
    let b = code()
        .file_output(dir("a"), ring())
        .config(LoggerConfig::new().channel("ghost", ChannelOptions::new()));
    assert!(matches!(err(&b), StartError::Undeclared));
    let b = code()
        .file_output(dir("a"), ring())
        .config(LoggerConfig::new().writer_quota("ghost", quota()));
    assert!(matches!(err(&b), StartError::Undeclared));
}

// --- budget (decision 2) ---

#[test]
fn budget_calls_merge_the_fields_they_set() {
    let b = Logger::builder()
        .budget(budget())
        .budget(Budget::new().memory_bytes(96 * MIB))
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .writer("w");
    let plan = b.plan().unwrap();
    assert_eq!(plan.memory.total_bytes, 96 * MIB);
    assert_eq!(plan.sync_every, Duration::from_millis(20));
    assert_eq!(plan.drop_deadline, Duration::from_secs(3));
    let b =
        b.config(LoggerConfig::new().budget(Budget::new().drop_deadline(Duration::from_secs(1))));
    let plan = b.plan().unwrap();
    assert_eq!(plan.drop_deadline, Duration::from_secs(1));
    assert_eq!(plan.memory.total_bytes, 96 * MIB);
    assert_eq!(
        source(&b, "budget.drop_deadline"),
        ValueSource::Config { call: 0 }
    );
    assert_eq!(source(&b, "budget.memory"), ValueSource::Code);
}

#[test]
fn explicit_defaults_and_cleared_cpus_count_as_set() {
    let b = code()
        .budget(
            Budget::new()
                .io_threads(2)
                .worker_cpus(&[0], Requirement::Optional),
        )
        .file_output(dir("a"), ring())
        .config(
            LoggerConfig::new().budget(
                Budget::new()
                    .io_threads(1)
                    .worker_cpus(&[], Requirement::Optional),
            ),
        );
    assert_eq!(
        source(&b, "budget.io_threads"),
        ValueSource::Config { call: 0 }
    );
    assert_eq!(
        source(&b, "budget.worker_cpus"),
        ValueSource::Config { call: 0 }
    );
    assert_eq!(source(&b, "budget.batching"), ValueSource::Default);
}

/// The disk thread's stack is planned once, and only where the thread does
/// something: a `ring` has it anyway, and other systems do not sync ahead.
#[test]
fn sync_ahead_takes_memory_only_where_it_starts_a_thread() {
    let linux = cfg!(target_os = "linux");
    let plan = |outputs: &[Retention], on: Option<bool>| {
        let mut b = code();
        for (i, retention) in outputs.iter().enumerate() {
            b = b.file_output(dir(&i.to_string()), *retention);
        }
        if let Some(on) = on {
            b = b.budget(Budget::new().sync_ahead(on));
        }
        b.plan().unwrap()
    };
    let continuous = Retention::continuous(RING);
    for outputs in [&[continuous][..], &[continuous, continuous]] {
        let plain = plan(outputs, None);
        assert_eq!(plan(outputs, Some(false)), plain);
        let on = plan(outputs, Some(true));
        let stack = if linux { 256 * 1024 } else { 0 };
        assert_eq!(on.required_bytes, plain.required_bytes + stack);
        assert_eq!(on.write_path, plain.write_path);
        assert_eq!(on.warnings.contains(&PlanWarning::NoSyncAhead), !linux);
    }
    for outputs in [&[ring()][..], &[ring(), continuous]] {
        let plain = plan(outputs, None);
        assert_eq!(plan(outputs, Some(false)), plain);
        let on = plan(outputs, Some(true));
        assert_eq!(on.required_bytes, plain.required_bytes);
        assert_eq!(on.warnings.contains(&PlanWarning::NoSyncAhead), !linux);
    }
}

/// A later `false` takes an earlier `true` back, and leaving it out keeps it.
#[test]
fn a_later_budget_turns_sync_ahead_off_again() {
    let on = code()
        .file_output(dir("a"), Retention::continuous(RING))
        .budget(Budget::new().sync_ahead(true));
    let plain = code()
        .file_output(dir("a"), Retention::continuous(RING))
        .plan()
        .unwrap();
    assert_eq!(source(&on, "budget.sync_ahead"), ValueSource::Code);
    let kept = on.config(LoggerConfig::new().budget(Budget::new().io_threads(1)));
    assert_eq!(source(&kept, "budget.sync_ahead"), ValueSource::Code);
    assert_ne!(kept.plan().unwrap(), plain);
    let off = kept.config(LoggerConfig::new().budget(Budget::new().sync_ahead(false)));
    assert_eq!(
        source(&off, "budget.sync_ahead"),
        ValueSource::Config { call: 1 }
    );
    assert_eq!(off.plan().unwrap(), plain);
}

// --- sources (RV-312) ---

#[test]
fn sources_list_every_key_in_a_fixed_order() {
    let b = code()
        .file_output_named("a", dir("a"), ring())
        .channel::<Pose>("robot.arm/joint")
        .writer("x");
    let keys: Vec<String> = b
        .explain()
        .unwrap()
        .entries()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(
        keys,
        [
            "budget.memory",
            "budget.sync_every",
            "budget.drop_deadline",
            "budget.writer_quota",
            "budget.io_threads",
            "budget.batching",
            "budget.idle_wait",
            "budget.worker_cpus",
            "budget.sync_ahead",
            "output.a",
            "channel.pose.outputs",
            "channel.pose.minimum",
            "channel.pose.important_from",
            "channel.robot.arm/joint.outputs",
            "channel.robot.arm/joint.minimum",
            "channel.robot.arm/joint.important_from",
            "writer.w.quota",
            "writer.x.quota",
        ]
    );
    assert_eq!(
        b.explain().unwrap().get("channel.robot.arm/joint.minimum"),
        Some(ValueSource::Default)
    );
    assert_eq!(source(&b, "writer.w.quota"), ValueSource::Default);
    assert_eq!(source(&b, "budget.batching"), ValueSource::Default);
}

/// The documented performance defaults, which `Plan` does not report.
#[test]
fn the_default_worker_waits_are_the_documented_ones() {
    let shown = format!("{:?}", Budget::new());
    for value in ["batch_wait: 10ms", "idle_wait: 500µs"] {
        assert!(shown.contains(value), "{value} not in {shown}");
    }
}

#[test]
fn one_topic_can_have_a_source_per_field() {
    let b = Logger::builder()
        .budget(budget())
        .file_output(dir("a"), ring())
        .channel_with::<Pose>("pose", ChannelOptions::new().important_from(Level::Error))
        .writer("w")
        .config(LoggerConfig::new())
        .config(LoggerConfig::new().channel("pose", ChannelOptions::new().minimum(Level::Info)));
    assert_eq!(
        source(&b, "channel.pose.minimum"),
        ValueSource::Config { call: 1 }
    );
    assert_eq!(source(&b, "channel.pose.important_from"), ValueSource::Code);
    assert_eq!(source(&b, "channel.pose.outputs"), ValueSource::Default);
}

#[test]
fn preset_filled_values_report_the_preset() {
    let b = Logger::builder()
        .preset(dot_logger::logger::Preset::control(1000))
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .writer("w");
    assert_eq!(source(&b, "budget.memory"), ValueSource::Preset);
    assert_eq!(source(&b, "budget.sync_every"), ValueSource::Preset);
    assert_eq!(source(&b, "budget.writer_quota"), ValueSource::Preset);
}

#[test]
fn unnamed_file_outputs_are_keyed_by_file_index() {
    let b = code()
        .file_output(dir("a"), ring())
        .file_output_named("disk", dir("disk"), ring())
        .file_output(dir("b"), ring());
    let outputs: Vec<String> = keys(&b, "output.").into_iter().map(|(k, _)| k).collect();
    assert_eq!(outputs, ["output.file#0", "output.disk", "output.file#2"]);
}

// --- error order (RV-318) ---

#[test]
fn merge_errors_come_before_missing_values() {
    // The replacement removes the referenced name and the memory is missing.
    let b = Logger::builder()
        .budget(Budget::new().sync_every(Duration::from_millis(20)))
        .channel::<Pose>("pose")
        .writer("w")
        .config(file_config("x").channel("pose", ChannelOptions::new().outputs_named(&["x"])))
        .config(file_config("y"));
    assert!(matches!(b.plan().unwrap_err(), StartError::InvalidOutputs));
    assert!(matches!(
        b.explain().unwrap_err(),
        StartError::InvalidOutputs
    ));
    assert!(matches!(b.start().unwrap_err(), StartError::InvalidOutputs));
    // Code only: a duplicate topic with no budget at all.
    let b = Logger::builder()
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .channel::<Pose>("pose")
        .writer("w");
    assert!(matches!(b.plan().unwrap_err(), StartError::Duplicate));
    // Without a merge error the missing values are reported as before.
    let b = Logger::builder()
        .file_output(dir("a"), ring())
        .channel::<Pose>("pose")
        .writer("w");
    assert!(matches!(
        b.plan().unwrap_err(),
        StartError::Missing(m) if m == vec![Missing::Budget]
    ));
}

// --- equivalence and start ---

#[test]
fn the_same_content_gives_the_same_plan() {
    let from_code = Logger::builder()
        .budget(budget())
        .file_output_named("disk", dir("disk"), ring())
        .channel_with::<Pose>(
            "pose",
            ChannelOptions::new()
                .minimum(Level::Info)
                .important_from(Level::Error),
        )
        .writer_with("w", WriterQuota::small(32, 64).important(4));
    let from_config = Logger::builder()
        .channel::<Pose>("pose")
        .writer("w")
        .config(
            LoggerConfig::new()
                .budget(budget())
                .file_output("disk", dir("disk"), ring())
                .channel(
                    "pose",
                    ChannelOptions::new()
                        .minimum(Level::Info)
                        .important_from(Level::Error),
                )
                .writer_quota("w", WriterQuota::small(32, 64).important(4)),
        );
    assert_eq!(from_code.plan().unwrap(), from_config.plan().unwrap());
}

#[test]
fn a_logger_starts_and_closes_from_a_config() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .channel::<Pose>("pose")
        .writer("w")
        .config(
            LoggerConfig::new()
                .budget(budget())
                .file_output("disk", temp.sub("disk"), ring()),
        )
        .start()
        .unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let channel = logger.channel::<Pose>("pose").unwrap();
    writer.try_log(channel, &Pose).unwrap();
    drop(writer);
    let shutdown = logger.shutdown(Duration::from_secs(5)).unwrap();
    assert!(matches!(shutdown, Shutdown::Closed(_)));
    assert!(shutdown.is_success());
}

#[test]
fn config_debug_shows_the_structure() {
    let config = file_config("disk").channel("pose", ChannelOptions::new().minimum(Level::Info));
    let text = format!("{config:?}");
    assert!(text.contains("disk"), "{text}");
    assert!(text.contains("pose"), "{text}");
}

// --- REV-088 ---

#[test]
fn the_first_budget_is_kept_as_given() {
    // `Budget::default()` has zero performance values; a lone budget keeps
    // them, so it stays invalid as before (RV-321), from code or a config.
    let zero = || {
        Budget::default()
            .memory_bytes(64 * MIB)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(quota())
    };
    let base = || {
        Logger::builder()
            .file_output(dir("a"), ring())
            .channel::<Pose>("pose")
            .writer("w")
    };
    assert!(matches!(
        err(&base().budget(zero())),
        StartError::InvalidBudget
    ));
    assert!(matches!(
        err(&base().config(LoggerConfig::new().budget(zero()))),
        StartError::InvalidBudget
    ));
    // A later budget merges into it instead of resetting the base.
    let b = base()
        .budget(zero())
        .budget(Budget::new().memory_bytes(96 * MIB));
    assert!(matches!(err(&b), StartError::InvalidBudget));
}

#[cfg(feature = "tracing-adapter")]
#[test]
fn the_tracing_channel_and_writer_are_code_only() {
    let traced = || {
        code().file_output(dir("a"), ring()).tracing(
            "app/log",
            tracing::Level::INFO,
            WriterQuota::small(16, 256),
        )
    };
    let internal = traced()
        .config(LoggerConfig::new().writer_quota("dot-logger/tracing", WriterQuota::small(8, 1)));
    assert!(matches!(err(&internal), StartError::Undeclared));
    let topic = traced()
        .config(LoggerConfig::new().channel("app/log", ChannelOptions::new().minimum(Level::Warn)));
    assert!(matches!(err(&topic), StartError::Undeclared));
    // The tracing channel is reported with default policies; its internal
    // writer is not a user writer.
    let sources = traced().explain().unwrap();
    assert_eq!(
        sources.get("channel.app/log.minimum"),
        Some(ValueSource::Default)
    );
    assert_eq!(sources.get("writer.dot-logger/tracing.quota"), None);
    // A user name equal to the internal writer is still a duplicate.
    let clash = traced().writer("dot-logger/tracing");
    assert!(matches!(err(&clash), StartError::Duplicate));
}

#[cfg(feature = "remote")]
mod network {
    use super::*;
    use dot_logger::adapters::remote::{
        AccessToken, Permission, RemoteLimits, ServerConfig, TlsIdentity,
    };
    use dot_logger::logger::{NetworkOutput, PlanWarning};

    const TOKEN: &str = "token-sentinel-0123456789";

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
        NetworkOutput::new(ServerConfig {
            enabled: true,
            ..Default::default()
        })
        .limits(limits())
    }

    #[test]
    fn a_network_output_does_not_count_as_a_file_index() {
        let b = code().file_output(dir("a"), ring()).config(
            LoggerConfig::new()
                .file_output("disk", dir("disk"), ring())
                .network_output("net", network()),
        );
        assert_eq!(
            keys(&b, "output."),
            vec![
                ("output.disk".into(), ValueSource::Config { call: 0 }),
                ("output.net".into(), ValueSource::Config { call: 0 }),
            ]
        );
        let b = b.file_output(dir("b"), ring());
        let outputs: Vec<String> = keys(&b, "output.").into_iter().map(|(k, _)| k).collect();
        // `disk` is file 0, the network is not a file, the code output is file 1.
        assert_eq!(outputs, ["output.disk", "output.net", "output.file#1"]);
    }

    #[test]
    fn a_network_only_config_derives_sync_every() {
        let b = Logger::builder()
            .channel::<Pose>("pose")
            .writer("w")
            .config(
                LoggerConfig::new()
                    .budget(budget())
                    .network_output("net", network()),
            );
        assert_eq!(source(&b, "budget.sync_every"), ValueSource::Derived);
        let plan = b.plan().unwrap();
        assert_eq!(plan.sync_every, Duration::ZERO);
        assert!(
            plan.warnings
                .contains(&PlanWarning::Unused(Missing::SyncEvery))
        );
        // With a file output too, the given value is the config's.
        let b = b.config(file_config("disk"));
        assert_eq!(
            source(&b, "budget.sync_every"),
            ValueSource::Config { call: 0 }
        );
    }

    #[test]
    fn config_debug_hides_credentials() {
        let server = ServerConfig {
            enabled: true,
            tokens: vec![AccessToken::new(TOKEN.into(), Permission::Read).unwrap()],
            tls: Some(
                TlsIdentity::new(b"cert-sentinel".to_vec(), b"key-sentinel".to_vec()).unwrap(),
            ),
            ..Default::default()
        };
        let config =
            LoggerConfig::new().network_output("net", NetworkOutput::new(server).limits(limits()));
        let text = format!("{config:?}");
        // As text and as the byte lists a derived `Debug` of `Vec<u8>` would
        // print (REV-088 RV-324).
        let cert_bytes = format!("{:?}", b"cert-sentinel".to_vec());
        let key_bytes = format!("{:?}", b"key-sentinel".to_vec());
        let token_bytes = format!("{:?}", TOKEN.as_bytes().to_vec());
        for secret in [
            TOKEN,
            "cert-sentinel",
            "key-sentinel",
            &cert_bytes,
            &key_bytes,
            &token_bytes,
        ] {
            assert!(!text.contains(secret), "{secret} leaked: {text}");
        }
        assert!(text.contains("\"net\""), "{text}");
        assert!(text.contains("(\"tokens\", 1)"), "{text}");
        assert!(text.contains("(\"tls\", true)"), "{text}");
    }
}
