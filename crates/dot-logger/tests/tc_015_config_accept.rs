//! TC-015 stage 3 acceptance (TASK-051 S3, API §25.3, FR-020).
//!
//! One application — `app()` below never changes — runs with three option
//! files from `tests/fixtures/config`: file output only, network output only
//! and both. The file owns outputs, policies and the budget; the code only
//! declares the channel types and the writer. Each file starts and closes,
//! and plans like the same configuration written in code. Without `remote`
//! the files that declare a network output are `Unsupported` while the
//! file-only one still runs, so the same code builds in all four feature
//! combinations (none, `remote`, `config-file`, both — the first two compile
//! this file out).
#![cfg(feature = "config-file")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::logger::{
    ConfigFileError, EncodeError, Logger, LoggerBuilder, LoggerConfig, Record, Schema, Shutdown,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PER_CHANNEL: u64 = 32;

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
            "dot-logger-tc015a-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    /// Copies a fixture next to its relative `directory = "logs"`, which the
    /// deployment creates (a file output needs an existing directory, as in
    /// code).
    fn fixture(&self, name: &str) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/config")
            .join(name);
        let to = self.0.join(name);
        std::fs::copy(from, &to).unwrap();
        let logs = self.0.join("logs");
        if !logs.exists() {
            std::fs::create_dir(&logs).unwrap();
        }
        to
    }

    /// Every regular file under the directory, except the option file.
    fn written(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_none_or(|e| e != "toml") {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0, &mut out);
        out
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the application code declares: channel types and the writer only.
fn declarations() -> LoggerBuilder {
    Logger::builder()
        .channel::<Pose>("pose")
        .channel::<Pose>("status")
        .writer("w")
}

#[derive(Debug)]
struct Run {
    directories: usize,
    listening: bool,
    records: u64,
    assigned: u64,
    complete: u64,
}

/// The application: identical for every option file.
fn app(path: &Path) -> Result<Run, ConfigFileError> {
    let logger = declarations()
        .config(LoggerConfig::from_toml_path(path)?)
        .start()
        .expect("start");
    #[cfg(feature = "remote")]
    let listening = logger.remote_addr().is_some();
    #[cfg(not(feature = "remote"))]
    let listening = false;
    let directories = logger.directories().len();
    let mut writer = logger.take_writer("w").unwrap();
    for topic in ["pose", "status"] {
        let channel = logger.channel::<Pose>(topic).unwrap();
        for _ in 0..PER_CHANNEL {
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
            let totals = report.core.totals;
            Ok(Run {
                directories,
                listening,
                records: totals.records,
                assigned: totals.assigned,
                complete: totals.complete,
            })
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_file_only_file_writes_files_and_opens_no_listener() {
    let temp = Temp::new();
    let run = app(&temp.fixture("file_only.toml")).unwrap();
    assert_eq!((run.directories, run.listening), (1, false), "{run:?}");
    // Every record of both channels goes to the one file output.
    assert_eq!(
        (run.records, run.assigned, run.complete),
        (2 * PER_CHANNEL, 2 * PER_CHANNEL, 2 * PER_CHANNEL),
        "{run:?}"
    );
    assert!(!temp.written().is_empty());
}

#[cfg(not(feature = "remote"))]
mod without_remote {
    use super::*;
    use dot_logger::logger::ConfigFileErrorKind;

    /// The same application rejects the network files at load time, before
    /// anything starts; nothing is written.
    #[test]
    fn files_with_a_network_output_are_unsupported() {
        for name in ["network_only.toml", "mixed.toml"] {
            let temp = Temp::new();
            let error = app(&temp.fixture(name)).unwrap_err();
            assert_eq!(error.kind, ConfigFileErrorKind::Unsupported, "{name}");
            assert!(temp.written().is_empty(), "{name}");
        }
    }
}

#[cfg(all(feature = "remote", any(unix, windows)))]
mod with_remote {
    use super::*;
    use dot_logger::adapters::remote::{RemoteLimits, ServerConfig};
    use dot_logger::logger::{
        Budget, ChannelOptions, Level, NetworkOutput, Retention, WriterQuota,
    };

    const MIB: usize = 1024 * 1024;

    #[test]
    fn the_network_only_file_listens_and_writes_nothing() {
        let temp = Temp::new();
        let run = app(&temp.fixture("network_only.toml")).unwrap();
        assert_eq!((run.directories, run.listening), (0, true), "{run:?}");
        // Observer-only records end with no completion target.
        assert_eq!(
            (run.records, run.assigned, run.complete),
            (2 * PER_CHANNEL, 0, 0),
            "{run:?}"
        );
        assert_eq!(temp.written(), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_mixed_file_writes_only_the_channel_routed_to_disk() {
        let temp = Temp::new();
        let run = app(&temp.fixture("mixed.toml")).unwrap();
        assert_eq!((run.directories, run.listening), (1, true), "{run:?}");
        // `pose` goes to disk and network, `status` to the network only.
        assert_eq!(
            (run.records, run.assigned, run.complete),
            (2 * PER_CHANNEL, PER_CHANNEL, PER_CHANNEL),
            "{run:?}"
        );
        assert!(!temp.written().is_empty());
    }

    fn budget(sync: bool) -> Budget {
        let budget = Budget::new()
            .memory_bytes(64 * MIB)
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64));
        if sync {
            budget.sync_every(Duration::from_millis(20))
        } else {
            budget
        }
    }

    fn network() -> NetworkOutput {
        NetworkOutput::new(ServerConfig {
            enabled: true,
            address: "127.0.0.1:0".parse().unwrap(),
            ..Default::default()
        })
        .limits(RemoteLimits {
            connections: 2,
            subscriptions: 2,
            commands: 2,
            message_bytes: 32 * 1024,
            record_bytes: 64,
            subscription_records: 64,
            subscription_bytes: 4096,
            max_age: Duration::from_secs(10),
            request_timeout: Duration::from_secs(5),
        })
    }

    fn info() -> ChannelOptions {
        ChannelOptions::new().minimum(Level::Info)
    }

    /// Each file plans exactly like the same configuration written in code.
    #[test]
    fn each_file_plans_like_the_same_code() {
        let temp = Temp::new();
        let logs = temp.0.join("logs");
        let ring = || Retention::ring(64 << 20);
        let cases = [
            (
                "file_only.toml",
                LoggerConfig::new()
                    .budget(budget(true))
                    .file_output("disk", logs.clone(), ring())
                    .channel("pose", info()),
            ),
            (
                "network_only.toml",
                LoggerConfig::new()
                    .budget(budget(false))
                    .network_output("net", network())
                    .channel("pose", info()),
            ),
            (
                "mixed.toml",
                LoggerConfig::new()
                    .budget(budget(true))
                    .file_output("disk", logs.clone(), ring())
                    .network_output("net", network())
                    .channel("pose", info().outputs_named(&["disk", "net"]))
                    .channel("status", ChannelOptions::new().outputs_named(&["net"])),
            ),
        ];
        for (name, code) in cases {
            let file = LoggerConfig::from_toml_path(temp.fixture(name)).unwrap();
            assert_eq!(
                declarations().config(file).plan().unwrap(),
                declarations().config(code).plan().unwrap(),
                "{name}"
            );
        }
    }
}
