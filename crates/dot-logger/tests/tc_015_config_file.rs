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
    Logger, LoggerBuilder, LoggerConfig, Record, Retention, Schema, Shutdown, WriterQuota,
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
        assert_eq!((e.kind, e.line), (Kind::SecretUnavailable, Some(7)));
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

    #[test]
    fn a_variable_token_is_read_from_the_environment() {
        // Cargo sets CARGO_MANIFEST_DIR for test processes; whether it is a
        // valid token depends on the checkout path.
        let value = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let valid =
            (16..=256).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic());
        let text = net("tokens = [{ env = \"CARGO_MANIFEST_DIR\", permission = \"read\" }]\n");
        match load(&text) {
            Ok(config) => {
                assert!(valid);
                assert!(!format!("{config:?}").contains(&value));
            }
            Err(e) => assert!(!valid && e.kind == Kind::InvalidValue, "{e:?}"),
        }
    }
}
