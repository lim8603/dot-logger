//! TC-015 stage 0 (TASK-048 S1): legacy golden of the facade remote tap.
//!
//! MS-013 C5 keeps a `remote()`-only configuration exactly as it is today,
//! and stages 1 and 2 must pass this file **without editing it**: the tap
//! copies what the first file output wrote, and nothing else. On a partial
//! write it copies the written prefix, never the failed records. The core
//! golden is `crates/dot-logger/tests/tc_015_golden.rs`.
#![cfg(all(feature = "remote", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::adapters::remote::{OverflowPolicy, RemoteError, ServerConfig, SubscriptionFilter};
use dot_logger::capture::Level;
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use dot_logger::logger::{
    Budget, Channel, ChannelOptions, Logger, LoggerBuilder, Retention, Shutdown, Writer,
    WriterQuota,
};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::query::QueryBudget;
use dot_logger::storage::NativeReader;
use dot_logger_client::{
    Cancellation, ClientError, ReceiverConfig, RemoteClient, RemoteConfig, RemoteEvent,
    RemoteSubscription,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MIB: usize = 1024 * 1024;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dot-logger-tc015-tap-{}-{nanos}-{}",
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

/// Client-side receive budget (the client owns its own reservation).
fn client_budget() -> QueryBudget {
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 36 * MIB,
            input_bytes: MIB,
            raw_bytes: 0,
            output_bytes: MIB,
            external_bytes: 32 * MIB,
            control_bytes: MIB,
            worker_bytes: MIB,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 8,
                slot_bytes: 256,
                important_slots: 0,
            },
            raw: None,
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
    .unwrap();
    QueryBudget::new(&plan)
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn with_remote(builder: LoggerBuilder) -> LoggerBuilder {
    builder.remote(ServerConfig {
        enabled: true,
        ..Default::default()
    })
}

/// A subscription to every channel, with a short local wait per `next`.
struct Subscriber {
    rt: tokio::runtime::Runtime,
    cancel: Cancellation,
    _client: RemoteClient,
    stream: RemoteSubscription,
}

impl Subscriber {
    fn connect(logger: &Logger, budget: &QueryBudget, record_bytes: usize) -> Self {
        let address = logger.remote_addr().expect("remote declared");
        let rt = runtime();
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{address}"));
        config.timeout = Duration::from_millis(200);
        let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
        let stream = rt
            .block_on(client.subscribe(
                budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: true,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: 16,
                    record_bytes,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            ))
            .unwrap();
        Self {
            rt,
            cancel,
            _client: client,
            stream,
        }
    }

    /// The next record as (channel, payload), `None` after a local wait.
    /// A Gap fails the test: both goldens pace the writer so none occurs.
    fn next(&mut self) -> Option<(u32, Vec<u8>)> {
        match self.rt.block_on(self.stream.next(&self.cancel)) {
            Ok(Some(RemoteEvent::Record(record))) => {
                let mut received = None;
                self.rt
                    .block_on(self.stream.handoff(
                        record,
                        |r, payload| {
                            received = Some((r.metadata.channel_id, payload.to_vec()));
                            true
                        },
                        &self.cancel,
                    ))
                    .unwrap();
                received
            }
            Ok(Some(RemoteEvent::Gap { first, last })) => {
                panic!("paced subscriber saw a gap {first}..={last}")
            }
            // A plain subscription gets records and gaps only.
            Ok(Some(_)) => {
                panic!("plain subscription saw a marker event")
            }
            Err(ClientError::Remote(RemoteError::TimedOut)) => None,
            Ok(None) => panic!("subscription ended"),
            Err(error) => panic!("subscription failed: {error:?}"),
        }
    }
}

fn send(writer: &mut Writer, channel: Channel<[u8]>, payload: &[u8]) {
    while let Err(error) = writer.try_log(channel, payload) {
        assert!(error.is_capacity(), "{error:?}");
        std::thread::yield_now();
    }
}

/// (channel, payload) of every record in the closed segments of one output.
fn stored(dir: &Path, max_payload: usize) -> Vec<(u32, Vec<u8>)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("mcap"))
        .collect();
    files.sort_by_key(|p| {
        p.file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap()
    });
    let mut records = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, max_payload, 8).unwrap() {
            let message = message.unwrap();
            records.push((message.record.metadata.channel_id, message.payload.to_vec()));
        }
    }
    records
}

/// The tap belongs to the first file output: a subscriber sees exactly the
/// records written there, in order, and never a record routed only to a
/// later output.
#[test]
fn golden_tap_copies_only_what_the_first_file_output_wrote() {
    let temp = Temp::new();
    let ring = Retention::ring(256 * MIB as u64);
    let logger = with_remote(
        Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .sync_every(Duration::from_millis(20))
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 64)),
            )
            .file_output(temp.sub("a"), ring)
            .file_output(temp.sub("b"), ring)
            .channel_with::<[u8]>("first", ChannelOptions::new().outputs(&[0]))
            .channel_with::<[u8]>("second", ChannelOptions::new().outputs(&[1]))
            .channel::<[u8]>("both"),
    )
    .writer("w")
    .start()
    .unwrap();
    let budget = client_budget();
    let mut subscriber = Subscriber::connect(&logger, &budget, 64);
    let channels = ["first", "second", "both"].map(|t| logger.channel::<[u8]>(t).unwrap());
    let mut writer = logger.take_writer("w").unwrap();
    let mut expected = Vec::new();
    let mut received = Vec::new();
    let begun = Instant::now();
    for i in 0..30_u32 {
        for (index, channel) in channels.iter().enumerate() {
            let payload = [&i.to_le_bytes()[..], &[index as u8]].concat();
            send(&mut writer, *channel, &payload);
            if index != 1 {
                expected.push((index as u32 + 1, payload));
            }
        }
        // Paced: at most 3 records in flight, well below the 16-record window.
        while received.len() < expected.len() {
            assert!(begun.elapsed() < Duration::from_secs(20), "{received:?}");
            if let Some(record) = subscriber.next() {
                received.push(record);
            }
        }
    }
    drop(writer);
    // A record routed only to output 1 would have arrived before the last
    // `both` record, which the dispatcher handed out after it.
    assert_eq!(received, expected);
    let directories = logger.directories().to_vec();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
    assert_eq!(stored(&directories[0], 64), expected);
}

/// When the first file output fails part of a batch (its continuous
/// retention fills), the subscriber never receives a failed record: what it
/// received is an in-order prefix of what the file holds, and every sent
/// record is either in the file or counted failed.
///
/// Until TASK-048 S1 the prefix stopped at the batch's `written` count, so
/// records flushed after the failed one (`written..appended`) were in the
/// file but not copied, without a Gap (EV-137). They are copied now, and
/// `facade_remote` f13 pins received == file; this golden pins the prefix.
#[test]
fn golden_tap_copies_the_written_prefix_of_a_failed_batch() {
    let temp = Temp::new();
    let big = 64 * 1024;
    let logger = with_remote(
        Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .sync_every(Duration::from_millis(20))
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(16, big)),
            )
            // Smallest valid retention for 64 KiB records; it fills before
            // the 192 records below.
            .file_output(&temp.0, Retention::continuous(8 * MIB as u64))
            .channel::<[u8]>("blob"),
    )
    .writer("w")
    .start()
    .unwrap();
    let budget = client_budget();
    let mut subscriber = Subscriber::connect(&logger, &budget, big);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let mut received = Vec::new();
    let begun = Instant::now();
    let failed = |logger: &Logger| logger.health().outputs[0].failed_records;
    // Receive until every sent record is received or failed; once the
    // retention has failed records, also stop after three local waits (0.6 s)
    // without progress, which leaves only uncopied flushed records.
    let mut pump = |received: &mut Vec<(u32, Vec<u8>)>, sent: u64| {
        let mut idle = 0;
        while received.len() as u64 + failed(&logger) < sent && idle < 3 {
            assert!(begun.elapsed() < Duration::from_secs(30), "stalled");
            let before = failed(&logger);
            match subscriber.next() {
                Some(record) => {
                    received.push(record);
                    idle = 0;
                }
                None if before > 0 && failed(&logger) == before => idle += 1,
                None => {}
            }
        }
    };
    let mut sent = 0_u64;
    // Bursts of 8 stay below the subscription's 16 records, so the paced
    // subscriber never overflows into a Gap.
    while sent < 192 {
        for _ in 0..8 {
            let mut payload = vec![(sent % 251) as u8; big];
            payload[..8].copy_from_slice(&sent.to_le_bytes());
            send(&mut writer, blob, &payload);
            sent += 1;
        }
        pump(&mut received, sent);
    }
    drop(writer);
    let failed = failed(&logger);
    assert!(failed > 0, "the retention must fill");
    assert!(!received.is_empty(), "the retention must take some records");
    let directory = logger.directories()[0].clone();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(!report.is_success(), "failed records are never success");
    assert!(!report.io_failed, "a full retention is not an IO fault");
    assert_eq!(report.core.required.failed, failed, "{report:?}");
    let file = stored(&directory, big);
    assert_eq!(file.len() as u64 + failed, sent);
    assert!(file.len() >= received.len());
    assert!(
        file[..received.len()] == received[..],
        "not an in-order prefix"
    );
}
