//! TC-015 stage 3 (TASK-051 S2, API §25.3): TOML option files.
//!
//! `LoggerConfig::from_toml_path`/`from_toml_str` read schema version 1 with
//! a 1 MiB limit, reject unknown keys, literal secrets and ambiguous values
//! before reading any secret, and report errors as a kind and a position
//! only (no text, value, path or variable name).
#![cfg(feature = "config-file")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::logger::{
    Budget, ChannelOptions, ConfigFileError, ConfigFileErrorKind as Kind, EncodeError, Level,
    Logger, LoggerBuilder, LoggerConfig, Record, Retention, Schema, Shutdown, ValueSource,
    WriterQuota,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MIB: usize = 1024 * 1024;
const LIMIT: usize = 1024 * 1024;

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
            "dot-logger-tc015f-{}-{nanos}-{}",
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
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn base() -> &'static Path {
    Path::new(if cfg!(windows) { "C:\\cfg" } else { "/cfg" })
}

fn load(text: &str) -> Result<LoggerConfig, ConfigFileError> {
    LoggerConfig::from_toml_str(text, Some(base()))
}

fn error(text: &str) -> ConfigFileError {
    match load(text) {
        Ok(config) => panic!("accepted: {config:?}"),
        Err(error) => error,
    }
}

fn kind(text: &str) -> Kind {
    error(text).kind
}

fn at(text: &str) -> (Kind, Option<u32>, Option<u32>) {
    let e = error(text);
    (e.kind, e.line, e.column)
}

/// One valid file output, for documents that test something else.
const DISK: &str = r#"
[[output]]
name = "disk"
kind = "file"
directory = "logs"
retention = { ring = "64 MiB" }
"#;

fn doc(rest: &str) -> String {
    format!("version = 1\n{DISK}{rest}")
}

fn code() -> LoggerBuilder {
    Logger::builder().channel::<Pose>("pose").writer("w")
}

// --- reading ---

/// Every option file in `docs/configuration.md` loads and plans as it stands.
#[test]
fn the_documented_option_file_plans() {
    let guide = include_str!("../../../docs/configuration.md").replace('\r', "");
    let examples: Vec<&str> = guide.split("```toml\n").skip(1).collect();
    assert!(!examples.is_empty());
    for example in examples {
        let (text, _) = example.split_once("```").unwrap();
        let logger = Logger::builder()
            .channel::<[u8]>("robot/state")
            .writer("control")
            .config(load(text).unwrap());
        let plan = logger.plan().unwrap();
        assert!(plan.warnings.is_empty(), "{plan:?}");
    }
}

#[test]
fn sync_ahead_reads_as_in_code() {
    let text = |line: &str| {
        format!(
            "version = 1\n[budget]\nmemory = \"64 MiB\"\nsync_every = \"1 s\"\n\
             drop_deadline = \"3 s\"\n{line}\n\
             writer_quota = {{ small_slots = 64, small_slot_bytes = 64 }}\n\
             [[output]]\nname = \"disk\"\nkind = \"file\"\ndirectory = \"logs\"\n\
             retention = {{ continuous = \"64 MiB\" }}\n"
        )
    };
    let from_file = |on: &str| {
        let text = text(&format!("sync_ahead = {on}"));
        code().config(load(&text).unwrap()).plan().unwrap()
    };
    let in_code = |on| {
        code()
            .budget(
                Budget::new()
                    .memory_bytes(64 << 20)
                    .sync_every(Duration::from_secs(1))
                    .drop_deadline(Duration::from_secs(3))
                    .sync_ahead(on)
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .file_output(base().join("logs"), Retention::continuous(64 << 20))
            .plan()
            .unwrap()
    };
    assert_eq!(from_file("true"), in_code(true));
    assert_eq!(from_file("false"), in_code(false));
    assert_ne!(from_file("true"), from_file("false"));
    // A file that leaves it out keeps the earlier value, one that has it wins.
    let source = |b: &LoggerBuilder| b.explain().unwrap().get("budget.sync_ahead");
    let on = code().config(load(&text("sync_ahead = true")).unwrap());
    let kept = on.config(load(&text("")).unwrap());
    assert_eq!(source(&kept), Some(ValueSource::Config { call: 0 }));
    assert_eq!(kept.plan().unwrap(), from_file("true"));
    let off = kept.config(load(&text("sync_ahead = false")).unwrap());
    assert_eq!(source(&off), Some(ValueSource::Config { call: 2 }));
    assert_eq!(off.plan().unwrap(), from_file("false"));
}

#[test]
fn a_minimal_file_loads_and_plans_like_code() {
    let text = format!(
        "version = 1\n{DISK}\n[budget]\nmemory = \"64 MiB\"\nsync_every = \"20 ms\"\n\
         drop_deadline = \"3 s\"\nwriter_quota = {{ small_slots = 64, small_slot_bytes = 64 }}\n\
         [channel.pose]\nminimum = \"info\"\nimportant_from = \"error\"\n\
         [writer.w]\nquota = {{ small_slots = 32, small_slot_bytes = 64, important_slots = 4 }}\n"
    );
    let from_file = code().config(load(&text).unwrap());
    let from_code = code().config(
        LoggerConfig::new()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .sync_every(Duration::from_millis(20))
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .file_output("disk", base().join("logs"), Retention::ring(64 << 20))
            .channel(
                "pose",
                ChannelOptions::new()
                    .minimum(Level::Info)
                    .important_from(Level::Error),
            )
            .writer_quota("w", WriterQuota::small(32, 64).important(4)),
    );
    assert_eq!(from_file.plan().unwrap(), from_code.plan().unwrap());
}

#[test]
fn a_file_starts_a_logger_with_paths_relative_to_it() {
    let temp = Temp::new();
    let disk = temp.sub("disk");
    let path = temp.file(
        "logger.toml",
        b"version = 1\n[budget]\nmemory = \"64 MiB\"\nsync_every = \"20 ms\"\n\
          drop_deadline = \"3 s\"\nwriter_quota = { small_slots = 64, small_slot_bytes = 64 }\n\
          [[output]]\nname = \"disk\"\nkind = \"file\"\ndirectory = \"disk\"\n\
          retention = { ring = \"64 MiB\" }\n",
    );
    let logger = code()
        .config(LoggerConfig::from_toml_path(&path).unwrap())
        .start()
        .unwrap();
    assert!(
        logger.directories()[0].starts_with(&disk),
        "{:?}",
        logger.directories()
    );
    let shutdown = logger.shutdown(Duration::from_secs(5)).unwrap();
    assert!(matches!(shutdown, Shutdown::Closed(_)) && shutdown.is_success());
}

#[test]
fn a_missing_file_is_io_without_the_path() {
    let e = LoggerConfig::from_toml_path("/no/such/dot-logger-config-sentinel.toml").unwrap_err();
    assert_eq!(e.kind, Kind::Io(std::io::ErrorKind::NotFound));
    assert!(!format!("{e} {e:?}").contains("sentinel"));
}

#[test]
fn the_size_limit_is_one_mebibyte_for_files_and_strings() {
    let head = "version = 1\n#";
    let exact = format!("{head}{}", "x".repeat(LIMIT - head.len()));
    assert_eq!(exact.len(), LIMIT);
    load(&exact).unwrap();
    let over = format!("{exact}x");
    assert_eq!(kind(&over), Kind::TooLarge);
    let temp = Temp::new();
    LoggerConfig::from_toml_path(temp.file("exact.toml", exact.as_bytes())).unwrap();
    let e = LoggerConfig::from_toml_path(temp.file("over.toml", over.as_bytes())).unwrap_err();
    assert_eq!(e.kind, Kind::TooLarge);
}

#[test]
fn syntax_errors_and_duplicate_keys_are_syntax() {
    // The parser reports the unclosed array right after its `[`.
    assert_eq!(
        at("version = 1\nbudget = [\n"),
        (Kind::Syntax, Some(2), Some(11))
    );
    assert_eq!(kind("version = 1\nversion = 1\n"), Kind::Syntax);
}

#[test]
fn a_document_that_is_not_utf8_is_syntax_with_a_position() {
    let temp = Temp::new();
    let path = temp.file("bad.toml", b"version = 1\n# \xff\n");
    let e = LoggerConfig::from_toml_path(path).unwrap_err();
    assert_eq!((e.kind, e.line, e.column), (Kind::Syntax, Some(2), Some(3)));
}

// --- schema ---

#[test]
fn the_version_is_required_and_must_be_one() {
    assert_eq!(kind(DISK), Kind::MissingKey);
    assert_eq!(
        at("version = 2\nbogus = 1\n"),
        (Kind::Version, Some(1), Some(11))
    );
    assert_eq!(kind("version = \"1\"\n"), Kind::Version);
}

#[test]
fn unknown_keys_are_rejected_where_they_are() {
    assert_eq!(
        at("version = 1\nbogus = 1\n"),
        (Kind::UnknownKey, Some(2), Some(1))
    );
    assert_eq!(kind(&doc("[budget]\nmemoryy = 1\n")), Kind::UnknownKey);
    assert_eq!(
        kind(&doc("[channel.pose]\nlevel = \"info\"\n")),
        Kind::UnknownKey
    );
    let text = "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = \"x\"\n\
                retention = { ring = 1, size = 2 }\n";
    assert_eq!(kind(text), Kind::UnknownKey);
}

#[test]
fn value_kinds_and_value_text_are_told_apart() {
    let budget = |line: &str| doc(&format!("[budget]\n{line}\n"));
    assert_eq!(kind(&budget("memory = 1e3")), Kind::Type);
    assert_eq!(kind(&budget("memory = 1.5")), Kind::Type);
    assert_eq!(kind(&budget("memory = \"1e3 B\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("memory = \"1.5 GiB\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("memory = \"10 MB\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("memory = \"10MiB\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("memory = -1")), Kind::InvalidValue);
    assert_eq!(kind(&budget("sync_every = 100")), Kind::Type);
    assert_eq!(kind(&budget("sync_every = \"100\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("sync_every = \"1.5 s\"")), Kind::InvalidValue);
    assert_eq!(kind(&budget("io_threads = \"2\"")), Kind::Type);
    load(&budget("memory = 1048576")).unwrap();
    load(&budget("memory = \"64 MiB\"")).unwrap();
    load(&budget("sync_every = \"20 ms\"")).unwrap();
    load(&budget("drop_deadline = \"2 min\"")).unwrap();
}

#[test]
fn sizes_and_durations_check_their_range() {
    let retention = |value: &str| {
        format!(
            "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = \"x\"\n\
             retention = {{ ring = {value} }}\n"
        )
    };
    // u64 sizes beyond TOML integers are accepted as strings.
    load(&retention("\"18446744073709551615 B\"")).unwrap();
    assert_eq!(
        kind(&retention("\"18446744073709551616 B\"")),
        Kind::InvalidValue
    );
    assert_eq!(kind(&retention("\"20000000 TiB\"")), Kind::InvalidValue);
    let duration = |value: &str| doc(&format!("[budget]\ndrop_deadline = \"{value}\"\n"));
    load(&duration("18446744073709551615 s")).unwrap();
    assert_eq!(
        kind(&duration("18446744073709551615 h")),
        Kind::InvalidValue
    );
}

#[test]
fn paired_and_exclusive_keys() {
    let out = |retention: &str| {
        format!(
            "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = \"x\"\n\
             retention = {retention}\n"
        )
    };
    assert_eq!(
        kind(&out("{ ring = 1, continuous = 1 }")),
        Kind::InvalidValue
    );
    assert_eq!(kind(&out("{ reserve = 1 }")), Kind::MissingKey);
    load(&out("{ ring = \"64 MiB\", reserve = \"1 GiB\" }")).unwrap();
    load(&out("{ continuous = \"64 MiB\", reserve = \"1 GiB\" }")).unwrap();
    assert_eq!(
        kind(&out(
            "{ ring = 1, events = { pre = \"1 s\", post = \"1 s\", max_events = 4 } }"
        )),
        Kind::MissingKey
    );
    assert_eq!(
        kind(&out("{ ring = 1, events = { pre = \"1 s\" } }")),
        Kind::MissingKey
    );
    load(&out(
        "{ ring = \"64 MiB\", events = { pre = \"1 s\", post = \"1 s\", hold = \"1 s\", \
         max_events = 4, protected_bytes = \"8 MiB\" } }",
    ))
    .unwrap();
    let budget = |line: &str| doc(&format!("[budget]\n{line}\n"));
    assert_eq!(
        kind(&budget("batching = { records = 64 }")),
        Kind::MissingKey
    );
    assert_eq!(
        kind(&budget(
            "writer_quota = { small_slots = 8, small_slot_bytes = 64, raw_slots = 2 }"
        )),
        Kind::MissingKey
    );
    assert_eq!(
        kind(&budget("writer_quota = { small_slots = 8 }")),
        Kind::MissingKey
    );
    assert_eq!(
        kind(&budget(
            "worker_cpus = { cpus = [0], requirement = \"maybe\" }"
        )),
        Kind::InvalidValue
    );
    load(&budget(
        "worker_cpus = { cpus = [], requirement = \"optional\" }",
    ))
    .unwrap();
    assert_eq!(kind(&budget("sync_ahead = 1")), Kind::Type);
    assert_eq!(kind(&budget("sync_ahead = \"true\"")), Kind::Type);
    assert_eq!(kind(&doc("[writer.w]\n")), Kind::MissingKey);
    assert_eq!(
        kind("version = 1\n[[output]]\nname = \"a\"\nkind = \"tape\"\n"),
        Kind::InvalidValue
    );
    assert_eq!(
        kind("version = 1\n[[output]]\nkind = \"file\"\n"),
        Kind::MissingKey
    );
}

#[test]
fn counts_are_capped_in_files() {
    let mut outputs = String::new();
    for i in 0..65 {
        use std::fmt::Write as _;
        write!(
            outputs,
            "[[output]]\nname = \"o{i}\"\nkind = \"file\"\ndirectory = \"x\"\n\
             retention = {{ ring = 1 }}\n"
        )
        .unwrap();
    }
    assert_eq!(kind(&format!("version = 1\n{outputs}")), Kind::InvalidValue);
    let cpus: Vec<String> = (0..1025).map(|i| i.to_string()).collect();
    let text = doc(&format!(
        "[budget]\nworker_cpus = {{ cpus = [{}], requirement = \"optional\" }}\n",
        cpus.join(",")
    ));
    assert_eq!(kind(&text), Kind::InvalidValue);
    // Channel and writer tables: 4,096 entries each (RV-328).
    let tables = |n: usize, table: &str, body: &str| {
        let mut text = doc("");
        for i in 0..n {
            text.push_str(&format!("[{table}.\"t{i}\"]\n{body}"));
        }
        text
    };
    let quota = "quota = { small_slots = 1, small_slot_bytes = 64 }\n";
    load(&tables(4096, "channel", "")).unwrap();
    assert_eq!(kind(&tables(4097, "channel", "")), Kind::InvalidValue);
    load(&tables(4096, "writer", quota)).unwrap();
    assert_eq!(kind(&tables(4097, "writer", quota)), Kind::InvalidValue);
    // A channel's output names: 64.
    let names = |n: usize| {
        let list: Vec<String> = (0..n).map(|i| format!("\"o{i}\"")).collect();
        doc(&format!(
            "[channel.pose]\noutputs = [{}]\n",
            list.join(", ")
        ))
    };
    load(&names(64)).unwrap();
    assert_eq!(kind(&names(65)), Kind::InvalidValue);
}

#[test]
fn names_with_hash_are_reserved() {
    let text = "version = 1\n[[output]]\nname = \"file#0\"\nkind = \"file\"\ndirectory = \"x\"\n\
                retention = { ring = 1 }\n";
    assert_eq!(kind(text), Kind::ReservedName);
    assert_eq!(
        kind(&doc("[channel.pose]\noutputs = [\"file#0\"]\n")),
        Kind::ReservedName
    );
    assert_eq!(
        kind(&doc("[channel.pose]\noutputs = []\n")),
        Kind::InvalidValue
    );
    assert_eq!(
        kind(&doc("[channel.pose]\noutputs = [\"\"]\n")),
        Kind::InvalidValue
    );
}

#[test]
fn relative_paths_need_a_base() {
    let text = doc("");
    let e = LoggerConfig::from_toml_str(&text, None).unwrap_err();
    assert_eq!(e.kind, Kind::RelativePath);
    let absolute = format!(
        "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = {:?}\n\
         retention = {{ ring = 1 }}\n",
        base().join("logs")
    );
    LoggerConfig::from_toml_str(&absolute, None).unwrap();
}

#[test]
fn references_and_duplicates_are_left_to_the_merge() {
    // A policy may name an output of the code; duplicates are judged on the
    // final list (RV-309).
    load(&doc("[channel.pose]\noutputs = [\"elsewhere\"]\n")).unwrap();
    load(&format!("version = 1\n{DISK}{DISK}")).unwrap();
}

#[test]
fn user_names_are_not_schema_keys() {
    load(&doc("[channel.secret]\nminimum = \"info\"\n[writer.token]\nquota = { small_slots = 8, small_slot_bytes = 64 }\n")).unwrap();
}

#[test]
fn a_literal_secret_in_an_output_is_refused_before_unknown_keys() {
    let text =
        "version = 1\n[[output]]\nname = \"a\"\nbogus = 1\ntoken = \"abc\"\nkind = \"file\"\n";
    assert_eq!(at(text), (Kind::SecretValue, Some(5), Some(1)));
    for key in [
        "value",
        "secret",
        "password",
        "private_key",
        "tls_key",
        "tls_cert",
    ] {
        let text = format!("version = 1\n[[output]]\nname = \"a\"\n{key} = \"x\"\n");
        assert_eq!(kind(&text), Kind::SecretValue, "{key}");
    }
}

#[test]
fn positions_count_characters_and_both_line_ends() {
    // `1` is a type error; two Hangul characters (6 bytes) precede it.
    let text = "version = 1\nchannel = { \"관절\" = { minimum = 1 } }\n";
    assert_eq!(at(text), (Kind::Type, Some(2), Some(32)));
    let crlf = "version = 1\r\n# \u{e9}\r\nbogus = 1\r\n";
    assert_eq!(at(crlf), (Kind::UnknownKey, Some(3), Some(1)));
}

/// RV-325: the first schema error in document order is reported, whatever
/// table, key or array item it is in (the version and a literal secret in
/// its table still come first).
#[test]
fn the_first_schema_error_in_the_document_is_reported() {
    // A value error before an unknown key of the same table.
    assert_eq!(
        at("version = 1\nbudget = false\nbogus = 1\n"),
        (Kind::Type, Some(2), Some(10))
    );
    assert_eq!(
        at("version = 1\n[budget]\nmemory = false\nbogus = 1\n"),
        (Kind::Type, Some(3), Some(10))
    );
    // And an unknown key before a value error.
    assert_eq!(
        at("version = 1\n[budget]\nbogus = 1\nmemory = false\n"),
        (Kind::UnknownKey, Some(3), Some(1))
    );
    // Keys of an inline table in their own order.
    assert_eq!(
        at("version = 1\n[budget]\nbatching = { wait = 1, records = -1 }\n"),
        (Kind::Type, Some(3), Some(21))
    );
    assert_eq!(
        at("version = 1\n[budget]\nwriter_quota = { small_slot_bytes = 1.5, small_slots = -1 }\n"),
        (Kind::Type, Some(3), Some(37))
    );
    // A later item of an array of tables comes after a table between them.
    let text = "version = 1\n[[output]]\nname = \"disk\"\nkind = \"file\"\n\
                directory = \"logs\"\nretention = { ring = 1 }\n[budget]\nmemory = false\n\
                [[output]]\nkind = 'bad'\n";
    assert_eq!(at(text), (Kind::Type, Some(8), Some(10)));
    // Channel and writer entries in document order across tables.
    let text = "version = 1\n[channel.a]\nminimum = \"info\"\n[writer.w]\nquota = 1\n\
                [channel.b]\nminimum = 1\n";
    assert_eq!(at(text), (Kind::Type, Some(5), Some(9)));
    // Exclusive keys: each value is still checked (1st recheck).
    let text = "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = \"x\"\n\
                retention = { ring = false, continuous = 1 }\n";
    assert_eq!(at(text), (Kind::Type, Some(6), Some(22)));
    // An invalid `kind` leaves only the common `name` to check with it: a
    // bad or missing name (missing is at the table start) comes first.
    let output = |rest: &str| format!("version = 1\n[[output]]\n{rest}");
    assert_eq!(
        at(&output("name = 5\nkind = \"bad\"\n")),
        (Kind::Type, Some(3), Some(8))
    );
    assert_eq!(kind(&output("kind = \"bad\"\n")), Kind::MissingKey);
    assert_eq!(
        at(&output("name = \"a\"\nkind = \"bad\"\n")),
        (Kind::InvalidValue, Some(4), Some(8))
    );
    // A literal secret still comes first in its table.
    let text = "version = 1\n[[output]]\nname = 5\ntoken = \"abc\"\n";
    assert_eq!(at(text), (Kind::SecretValue, Some(4), Some(1)));
}

#[test]
fn errors_show_only_a_kind_and_a_position() {
    let sentinel = "Sentinel7f3a";
    let texts = [
        format!("version = 1\n{sentinel} = 1\n"),
        format!("version = 1\n[budget]\nmemory = \"{sentinel}\"\n"),
        format!("version = 1\n[[output]]\nname = \"a\"\ntoken = \"{sentinel}\"\n"),
        format!(
            "version = 1\n[[output]]\nname = \"a\"\nkind = \"file\"\ndirectory = \"{sentinel}\"\n\
             retention = {{ ring = 1 }}\n"
        ),
    ];
    for (i, text) in texts.iter().enumerate() {
        let e = LoggerConfig::from_toml_str(text, None).unwrap_err();
        let shown = format!("{e} {e:?}");
        assert!(!shown.contains(sentinel), "case {i}: {shown}");
        assert!(std::error::Error::source(&e).is_none());
    }
}

#[cfg(not(feature = "remote"))]
#[test]
fn a_network_output_is_unsupported_before_any_secret_is_read() {
    let text = "version = 1\n[[output]]\nname = \"net\"\nkind = \"network\"\nbind = \"127.0.0.1:0\"\n\
                tokens = [{ env = \"DOT_LOGGER_TEST_UNSET_VARIABLE\", permission = \"read\" }]\n";
    assert_eq!(at(text), (Kind::Unsupported, Some(4), Some(8)));
    // Like an invalid kind: only `name` is checked with it.
    let net = |name: &str| format!("version = 1\n[[output]]\n{name}kind = \"network\"\n");
    assert_eq!(at(&net("name = 5\n")), (Kind::Type, Some(3), Some(8)));
    assert_eq!(kind(&net("")), Kind::MissingKey);
}

#[cfg(feature = "remote")]
mod network {
    use super::*;

    fn net(extra: &str) -> String {
        format!(
            "version = 1\n[[output]]\nname = \"net\"\nkind = \"network\"\nbind = \"127.0.0.1:0\"\n\
             limits = {{ connections = 2, subscriptions = 2, commands = 2, message_bytes = \"32 KiB\", \
             record_bytes = 64, subscription_records = 64, subscription_bytes = 4096, \
             max_age = \"10 s\", request_timeout = \"5 s\" }}\n{extra}"
        )
    }

    fn plan(
        config: LoggerConfig,
    ) -> Result<dot_logger::logger::Plan, dot_logger::logger::StartError> {
        code()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .config(config)
            .plan()
    }

    #[test]
    fn a_network_output_loads_and_plans() {
        plan(load(&net("")).unwrap()).unwrap();
        plan(load(&net("ring = { records = 64, bytes = 4096 }\ncopy_bytes_per_turn = \"1 MiB\"\nanonymous_loopback_read = false\n")).unwrap()).unwrap();
    }

    /// TASK-058 S1b: `window = { records, bytes }` is `NetworkOutput::window`:
    /// it replaces the subscription window of the limits in use.
    #[test]
    fn the_window_key_replaces_the_subscription_window() {
        let narrowed = net("").replace(
            "subscription_records = 64, subscription_bytes = 4096",
            "subscription_records = 32, subscription_bytes = 2048",
        );
        assert_eq!(
            plan(load(&net("window = { records = 32, bytes = 2048 }\n")).unwrap())
                .unwrap()
                .required_bytes,
            plan(load(&narrowed).unwrap()).unwrap().required_bytes
        );
        // Without `limits`, over the derived defaults (128 records, 8 KiB
        // here): a smaller window reserves less.
        let derived = |extra: &str| {
            let text = net(extra);
            let start = text.find("limits = ").unwrap();
            let end = start + text[start..].find('\n').unwrap() + 1;
            plan(load(&format!("{}{}", &text[..start], &text[end..])).unwrap())
                .unwrap()
                .required_bytes
        };
        assert!(derived("window = { records = 32, bytes = 2048 }\n") < derived(""));
        assert!(matches!(
            plan(load(&net("window = { records = 0, bytes = 2048 }\n")).unwrap()),
            Err(dot_logger::logger::StartError::InvalidBudget)
        ));
        assert_eq!(kind(&net("window = { records = 32 }\n")), Kind::MissingKey);
        assert_eq!(
            kind(&net("window = { records = 32, bytes = 2048, extra = 1 }\n")),
            Kind::UnknownKey
        );
        assert_eq!(kind(&net("window = 32\n")), Kind::Type);
    }

    /// TASK-052 S1 (API §25.4): `enabled` sets the initial transmit switch,
    /// like `NetworkOutput::enabled`; it must be a bool.
    #[test]
    fn the_enabled_key_sets_the_initial_switch() {
        use dot_logger::logger::Logger;
        for (extra, on) in [
            ("", true),
            ("enabled = true\n", true),
            ("enabled = false\n", false),
        ] {
            let logger = code()
                .budget(
                    Budget::new()
                        .memory_bytes(64 * MIB)
                        .drop_deadline(Duration::from_secs(3))
                        .writer_quota(WriterQuota::small(64, 64)),
                )
                .config(load(&net(extra)).unwrap())
                .start()
                .unwrap();
            let state = logger.output_state("net").unwrap();
            assert_eq!((state.epoch, state.enabled), (0, on), "{extra:?}");
            let _: Logger = logger;
        }
        assert_eq!(kind(&net("enabled = \"no\"\n")), Kind::Type);
    }

    #[test]
    fn network_keys_follow_their_rules() {
        assert_eq!(
            kind(&net("bind = \"nowhere\"\n").replace("bind = \"127.0.0.1:0\"\n", "")),
            Kind::InvalidValue
        );
        assert_eq!(
            kind(&net("").replace("bind = \"127.0.0.1:0\"\n", "")),
            Kind::MissingKey
        );
        assert_eq!(kind(&net("tls_cert_path = \"c.pem\"\n")), Kind::MissingKey);
        assert_eq!(kind(&net("limits2 = 1\n")), Kind::UnknownKey);
        let partial = net("").replace(", request_timeout = \"5 s\"", "");
        assert_eq!(kind(&partial), Kind::MissingKey);
        assert_eq!(
            kind(&net(
                "tokens = [{ env = \"A\", path = \"b\", permission = \"read\" }]\n"
            )),
            Kind::InvalidValue
        );
        assert_eq!(
            kind(&net("tokens = [{ permission = \"read\" }]\n")),
            Kind::MissingKey
        );
        assert_eq!(
            kind(&net("tokens = [{ env = \"A\", permission = \"admin\" }]\n")),
            Kind::InvalidValue
        );
        assert_eq!(
            kind(&net(
                "tokens = [{ value = \"abcdefghijklmnopq\", permission = \"read\" }]\n"
            )),
            Kind::SecretValue
        );
        let many: Vec<String> = (0..17)
            .map(|i| format!("{{ env = \"V{i}\", permission = \"read\" }}"))
            .collect();
        assert_eq!(
            kind(&net(&format!("tokens = [{}]\n", many.join(", ")))),
            Kind::InvalidValue
        );
    }

    #[test]
    fn secrets_are_read_after_the_schema_with_limits() {
        let temp = Temp::new();
        let token = |name: &str, bytes: &[u8]| {
            temp.file(name, bytes);
            format!("tokens = [{{ path = \"{name}\", permission = \"read\" }}]\n")
        };
        let from = |extra: String| LoggerConfig::from_toml_str(&net(&extra), Some(&temp.0));
        let max = vec![b'a'; 256];
        let mut crlf = max.clone();
        crlf.extend_from_slice(b"\r\n");
        from(token("crlf", &crlf)).unwrap();
        let mut lf = max.clone();
        lf.push(b'\n');
        from(token("lf", &lf)).unwrap();
        let mut over = crlf.clone();
        over.push(b'a');
        assert_eq!(
            from(token("over", &over)).unwrap_err().kind,
            Kind::InvalidValue
        );
        assert_eq!(
            from(token("empty", b"")).unwrap_err().kind,
            Kind::InvalidValue
        );
        assert_eq!(
            from(token("short", b"abc\n")).unwrap_err().kind,
            Kind::InvalidValue
        );
        assert_eq!(
            from(token("binary", b"\xff\xfe0123456789abcdef"))
                .unwrap_err()
                .kind,
            Kind::InvalidValue
        );
        assert_eq!(
            from(token("spaced", b"0123456789 abcdef"))
                .unwrap_err()
                .kind,
            Kind::InvalidValue
        );
        let missing = "tokens = [{ path = \"absent\", permission = \"read\" }]\n".to_owned();
        let e = from(missing).unwrap_err();
        assert_eq!(
            (e.kind, e.line, e.column),
            (Kind::SecretUnavailable, Some(7), Some(13))
        );
        // The same token twice: the second one.
        temp.file("t1", b"0123456789abcdef");
        let twice = "tokens = [{ path = \"t1\", permission = \"read\" }, \
                     { path = \"t1\", permission = \"manage\" }]\n";
        assert_eq!(from(twice.to_owned()).unwrap_err().kind, Kind::InvalidValue);
        // An unset variable.
        let unset =
            "tokens = [{ env = \"DOT_LOGGER_TEST_UNSET_VARIABLE\", permission = \"read\" }]\n";
        assert_eq!(
            from(unset.to_owned()).unwrap_err().kind,
            Kind::SecretUnavailable
        );
        // A schema error later in the document wins over the unreadable secret.
        let both = format!("{unset}bogus = 1\n");
        assert_eq!(from(both).unwrap_err().kind, Kind::UnknownKey);
        // TLS files are capped at 64 KiB each.
        temp.file("c.pem", &vec![b'c'; 64 * 1024]);
        temp.file("k.pem", &vec![b'k'; 64 * 1024 + 1]);
        let tls = "tls_cert_path = \"c.pem\"\ntls_key_path = \"k.pem\"\n".to_owned();
        assert_eq!(from(tls).unwrap_err().kind, Kind::InvalidValue);
    }

    /// RV-327: a synthetic token in a variable set for a child run of this
    /// very test (the parent cannot set variables safely while other tests
    /// run).
    #[test]
    fn a_variable_token_is_read_from_the_environment() {
        const VARIABLE: &str = "DOT_LOGGER_TC015_ENV_TOKEN";
        const TOKEN: &str = "EnvSentinel-0123456789abcdef";
        match std::env::var(VARIABLE) {
            Ok(value) => {
                assert_eq!(value, TOKEN);
                let text = net(&format!(
                    "tokens = [{{ env = \"{VARIABLE}\", permission = \"read\" }}]\n"
                ));
                let config = load(&text).unwrap();
                let shown = format!("{config:?}");
                assert!(shown.contains("(\"tokens\", 1)"), "{shown}");
                assert!(
                    !shown.contains(TOKEN) && !shown.contains(VARIABLE),
                    "{shown}"
                );
                let sources = format!("{:?}", plan_sources(config).entries());
                assert!(!sources.contains(TOKEN) && !sources.contains(VARIABLE));
            }
            Err(_) => {
                // Output captured: the child's summary line must not count
                // as another test run in this one's output.
                let child = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "network::a_variable_token_is_read_from_the_environment",
                        "--exact",
                        "--test-threads=1",
                    ])
                    .env(VARIABLE, TOKEN)
                    .output()
                    .unwrap();
                let out = String::from_utf8_lossy(&child.stdout);
                assert!(child.status.success(), "{out}");
                assert!(out.contains("1 passed"), "{out}");
            }
        }
    }

    fn plan_sources(config: LoggerConfig) -> dot_logger::logger::PlanSources {
        code()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .config(config)
            .explain()
            .unwrap()
    }

    /// RV-325 1st recheck: `env` and `path` together still check each value;
    /// a bad earlier value comes before the exclusive-key error.
    #[test]
    fn exclusive_token_keys_check_their_values_first() {
        assert_eq!(
            at(&net(
                "tokens = [{ env = false, path = \"unused\", permission = \"read\" }]\n"
            )),
            (Kind::Type, Some(7), Some(19))
        );
        assert_eq!(
            at(&net(
                "tokens = [{ env = \"A\", path = \"unused\", permission = \"read\" }]\n"
            )),
            (Kind::InvalidValue, Some(7), Some(24))
        );
    }

    /// RV-326: a secret error points at the key of the reference that
    /// failed — `env`/`path` of a token, `tls_cert_path` or `tls_key_path`.
    #[test]
    fn secret_errors_point_at_the_reference_key() {
        let temp = Temp::new();
        let from = |extra: &str| {
            let e = LoggerConfig::from_toml_str(&net(extra), Some(&temp.0)).unwrap_err();
            (e.kind, e.line, e.column)
        };
        assert_eq!(
            from(
                "tokens = [{ env = \"DOT_LOGGER_TEST_UNSET_VARIABLE\", permission = \"read\" }]\n"
            ),
            (Kind::SecretUnavailable, Some(7), Some(13))
        );
        temp.file("short", b"abc");
        assert_eq!(
            from("tokens = [{ permission = \"read\", path = \"short\" }]\n"),
            (Kind::InvalidValue, Some(7), Some(34))
        );
        temp.file("cert", b"certificate");
        temp.file("empty", b"");
        temp.file("big", &vec![b'k'; 64 * 1024 + 1]);
        let tls = |cert: &str, key: &str| {
            from(&format!(
                "tls_cert_path = \"{cert}\"\ntls_key_path = \"{key}\"\n"
            ))
        };
        assert_eq!(tls("cert", "empty"), (Kind::InvalidValue, Some(8), Some(1)));
        assert_eq!(tls("empty", "cert"), (Kind::InvalidValue, Some(7), Some(1)));
        assert_eq!(tls("cert", "big"), (Kind::InvalidValue, Some(8), Some(1)));
        assert_eq!(tls("big", "cert"), (Kind::InvalidValue, Some(7), Some(1)));
        assert_eq!(
            tls("cert", "absent"),
            (Kind::SecretUnavailable, Some(8), Some(1))
        );
    }

    /// RV-327: a secret that fails to load shows neither its reference nor
    /// its content; a loaded one shows in no `Debug` and no source entry,
    /// TLS bytes not even as a list of integers.
    #[test]
    fn secrets_and_their_references_are_never_shown() {
        let temp = Temp::new();
        let path = "PathSentinel7c1e";
        let variable = "DOT_LOGGER_VARIABLE_SENTINEL_UNSET";
        for extra in [
            format!("tokens = [{{ path = \"{path}\", permission = \"read\" }}]\n"),
            format!("tokens = [{{ env = \"{variable}\", permission = \"read\" }}]\n"),
            format!("tls_cert_path = \"{path}\"\ntls_key_path = \"{path}2\"\n"),
        ] {
            let e = LoggerConfig::from_toml_str(&net(&extra), Some(&temp.0)).unwrap_err();
            assert_eq!(e.kind, Kind::SecretUnavailable);
            let shown = format!("{e} {e:?}");
            assert!(
                !shown.contains(path) && !shown.contains(variable),
                "{shown}"
            );
            assert!(std::error::Error::source(&e).is_none());
        }
        let token = "TokenSentinel-0123456789abcdef";
        let cert: Vec<u8> = (0..32).map(|i| 200 + i).collect();
        let key: Vec<u8> = (0..32).map(|i| 100 + i).collect();
        temp.file("tok-ref", format!("{token}\n").as_bytes());
        temp.file("cert-ref", &cert);
        temp.file("key-ref", &key);
        let text = net(
            "tokens = [{ path = \"tok-ref\", permission = \"manage\" }]\n\
             tls_cert_path = \"cert-ref\"\ntls_key_path = \"key-ref\"\n",
        );
        let config = LoggerConfig::from_toml_str(&text, Some(&temp.0)).unwrap();
        let shown = format!("{config:?}");
        let sources = format!("{:?}", plan_sources(config).entries());
        let integers = |bytes: &[u8]| format!("{:?}", &bytes[..8]);
        let integers = [integers(&cert), integers(&key)];
        let integers = [
            &integers[0][1..integers[0].len() - 1],
            &integers[1][1..integers[1].len() - 1],
        ];
        for text in [&shown, &sources] {
            for hidden in [
                token,
                "tok-ref",
                "cert-ref",
                "key-ref",
                integers[0],
                integers[1],
            ] {
                assert!(!text.contains(hidden), "{hidden} in {text}");
            }
        }
        assert!(shown.contains("(\"tokens\", 1)"), "{shown}");
    }

    /// RV-327: a document with a schema error never opens a secret file.
    /// The token file is a FIFO with no writer, so opening it for reading
    /// blocks: a load that returns has not opened it — even to close it at
    /// once. The control (a valid document) is seen waiting in that open by a
    /// non-blocking writer open, which only succeeds once a reader is there.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn a_schema_error_opens_no_secret_file() {
        use std::os::unix::fs::OpenOptionsExt as _;
        use std::sync::mpsc;
        const O_NONBLOCK: i32 = if cfg!(target_os = "linux") {
            0o4000
        } else {
            0x4
        };
        const LIMIT: Duration = Duration::from_secs(10);
        let temp = Temp::new();
        let fifo = temp.0.join("fifo");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        // A writer end if a reader holds the FIFO open now; `None` otherwise.
        let writer = || {
            std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(O_NONBLOCK)
                .open(&fifo)
                .ok()
        };
        let load = |text: String| {
            let base = temp.0.clone();
            let (send, receive) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = send.send(LoggerConfig::from_toml_str(&text, Some(&base)).map(|_| ()));
            });
            receive
        };
        let token = "tokens = [{ path = \"fifo\", permission = \"read\" }]\n";
        // A schema error after the reference: the load returns, so no open.
        let done = load(net(&format!("{token}bogus = 1\n")));
        match done.recv_timeout(LIMIT) {
            Ok(result) => assert_eq!(result.unwrap_err().kind, Kind::UnknownKey),
            Err(_) => {
                // Blocked in the open: release it, then fail.
                drop(writer());
                panic!("the secret file was opened before the schema error");
            }
        }
        assert!(writer().is_none(), "no reader may hold the FIFO");
        // The control: a valid document waits in the open until a writer comes.
        let done = load(net(token));
        let begun = std::time::Instant::now();
        let mut end = loop {
            if let Some(end) = writer() {
                break end;
            }
            assert!(
                begun.elapsed() < LIMIT,
                "a valid document never opened the file"
            );
            std::thread::sleep(Duration::from_millis(1));
        };
        {
            use std::io::Write as _;
            end.write_all(b"0123456789abcdef\n").unwrap();
        }
        drop(end);
        done.recv_timeout(LIMIT).unwrap().unwrap();
    }
}
