//! TC-013 F13 (TASK-027 S3c): remote connection owned by the facade.
#![cfg(all(feature = "remote", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::adapters::remote::{
    ManagementReply, ManagementRequest, OverflowPolicy, RemoteError, RemoteLimits, ServerConfig,
    SubscriptionFilter,
};
use dot_logger::capture::Level;
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, Resource, SessionBuilder,
    SessionConfig, WorkerThreadingConfig,
};
use dot_logger::logger::{Budget, Logger, Retention, Shutdown, StartError, WriterQuota};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::query::QueryBudget;
use dot_logger_client::{
    Cancellation, ClientError, ReceiverConfig, RemoteClient, RemoteConfig, RemoteEvent,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
            "dot-logger-tc013-remote-{}-{nanos}-{}",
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

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn f13_subscribers_receive_copies_status_is_served_and_shutdown_closes_the_server() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote(server())
        .start()
        .unwrap();
    let address = logger.remote_addr().expect("remote declared");
    assert!(address.ip().is_loopback());
    let rt = runtime();
    let cancel = Cancellation::new();
    let receive = client_budget();
    let mut client = rt
        .block_on(RemoteClient::connect(
            RemoteConfig::new(format!("http://{address}")),
            &cancel,
        ))
        .unwrap();
    let mut stream = rt
        .block_on(client.subscribe(
            &receive,
            SubscriptionFilter {
                channel: None,
                minimum_level: Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            ReceiverConfig {
                records: 16,
                record_bytes: 64,
                ttl: Duration::from_secs(5),
            },
            &cancel,
        ))
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("control").unwrap();
    for i in 0..5u8 {
        while writer.try_log(blob, &[i, i, i][..]).is_err() {
            std::thread::yield_now();
        }
    }
    let mut received = Vec::new();
    while received.len() < 5 {
        let event = rt.block_on(stream.next(&cancel)).unwrap().unwrap();
        let RemoteEvent::Record(record) = event else {
            panic!("no overflow expected");
        };
        rt.block_on(stream.handoff(
            record,
            |r, payload| {
                received.push((r.metadata.channel_id, payload.to_vec()));
                true
            },
            &cancel,
        ))
        .unwrap();
    }
    assert_eq!(
        received,
        (0..5u8).map(|i| (1, vec![i, i, i])).collect::<Vec<_>>()
    );
    // Status answers with the logger session; other operations are explicit.
    let status = rt
        .block_on(client.request(ManagementRequest::GetStatus, &cancel))
        .unwrap();
    let ManagementReply::Status { revision, .. } = status else {
        panic!("{status:?}");
    };
    assert_eq!(revision, 1);
    let query = rt.block_on(client.request(
        ManagementRequest::ReadBlob {
            snapshot: 1,
            blob: 1,
            offset: 0,
            length: 16,
        },
        &cancel,
    ));
    assert!(
        matches!(query, Err(ClientError::Remote(RemoteError::Unsupported))),
        "{query:?}"
    );
    drop(writer);
    // A live but stalled subscriber (this client's runtime is not polled while
    // shutdown blocks) neither holds shutdown beyond the stop grace nor
    // affects its success.
    let begun = std::time::Instant::now();
    // A 30 s deadline: "does not hold shutdown" is closing far inside it (the
    // stop grace alone is 2 s).
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(30)).unwrap() else {
        panic!("shutdown did not close");
    };
    assert!(
        begun.elapsed() < Duration::from_secs(10),
        "stalled client held shutdown for {:?}",
        begun.elapsed()
    );
    assert!(report.is_success(), "{report:?}");
    let ended = rt.block_on(stream.next(&cancel));
    assert!(
        !matches!(ended, Ok(Some(_))),
        "the stream must end with the server"
    );
    assert!(
        std::net::TcpStream::connect(address).is_err(),
        "the listener must be closed when shutdown returns"
    );
}

#[test]
fn f13_remote_buffers_are_charged_to_the_memory_budget() {
    let temp = Temp::new();
    let error = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote_with(
            server(),
            RemoteLimits {
                connections: 16,
                subscriptions: 16,
                commands: 16,
                message_bytes: 16 * MIB,
                record_bytes: 64,
                subscription_records: 16,
                subscription_bytes: 64,
                max_age: Duration::from_secs(5),
                request_timeout: Duration::from_secs(2),
            },
        )
        .start()
        .unwrap_err();
    assert!(
        matches!(
            error,
            StartError::Budget {
                // Remote buffers come out of the total before the core split.
                resource: Resource::Total,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

#[test]
fn f13_bind_failure_rejects_start_and_leaves_nothing_behind() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let temp = Temp::new();
    let error = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote(ServerConfig {
            address: taken.local_addr().unwrap(),
            ..server()
        })
        .start()
        .unwrap_err();
    assert!(matches!(error, StartError::Remote(_)), "{error:?}");
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 0);
}

/// REV-051 RV-122: a failure inside the host (here: the output namespace
/// cannot be created) must not return before the listener is closed.
#[cfg(unix)]
#[test]
fn f13_host_start_failure_closes_the_listener_before_returning() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Temp::new();
    let locked = temp.0.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::create_dir(locked.join("probe")).is_ok() {
        // A privileged user ignores directory permissions; nothing to provoke.
        return;
    }
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let error = Logger::builder()
        .budget(budget())
        .file_output(&locked, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .remote(ServerConfig {
            address,
            ..server()
        })
        .start()
        .unwrap_err();
    assert!(matches!(error, StartError::Io(_)), "{error:?}");
    // On error nothing keeps running: the address is free at once.
    let rebound = std::net::TcpListener::bind(address);
    assert!(rebound.is_ok(), "listener outlived start(): {rebound:?}");
}

/// REV-051 RV-123: default remote limits are derived before the quota check;
/// an overflowing quota must still be rejected as an error, not a panic.
#[test]
fn f13_overflowing_quota_with_remote_is_rejected_not_panicking() {
    let temp = Temp::new();
    let result = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer_with("control", WriterQuota::small(usize::MAX, 256))
        .remote(server())
        .plan();
    assert!(
        matches!(
            result,
            Err(StartError::InvalidBudget | StartError::Remote(_))
        ),
        "{result:?}"
    );
}

#[test]
fn f13_status_carries_the_operations_report_when_telemetry_is_enabled() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("control")
        .telemetry()
        .remote(server())
        .start()
        .unwrap();
    let address = logger.remote_addr().unwrap();
    let rt = runtime();
    let cancel = Cancellation::new();
    let mut client = rt
        .block_on(RemoteClient::connect(
            RemoteConfig::new(format!("http://{address}")),
            &cancel,
        ))
        .unwrap();
    let status = rt
        .block_on(client.request(ManagementRequest::GetStatus, &cancel))
        .unwrap();
    let ManagementReply::Status { report, .. } = status else {
        panic!("{status:?}");
    };
    let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
    assert_eq!(report["schema"], "dot_logger.status.v1");
    client.disconnect();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown did not close");
    };
    assert!(report.is_success(), "{report:?}");
}

/// TASK-034 S2 (§22.2): a remote `ApplyConfig` (`dot_logger.config_patch.v1`,
/// Manage permission) changes a channel's level through the facade host, like
/// `Logger::set_channel`. Route and memory changes stay refused: a route patch
/// is `InvalidInput` and a memory patch `RestartRequired`; neither posts.
#[test]
fn f13_remote_apply_config_changes_the_level_and_refuses_routes() {
    use dot_logger::adapters::remote::{AccessToken, Permission};
    use dot_logger::logger::Logged;
    for telemetry in [false, true] {
        let token = "test-only-manage-credential";
        let temp = Temp::new();
        let builder = Logger::builder()
            .budget(budget())
            .file_output(&temp.0, Retention::ring(256 * MIB as u64))
            .channel::<[u8]>("blob")
            .writer("control")
            .remote(ServerConfig {
                tokens: vec![AccessToken::new(token.into(), Permission::Manage).unwrap()],
                ..server()
            });
        let logger = if telemetry {
            builder.telemetry()
        } else {
            builder
        }
        .start()
        .unwrap();
        let directory = logger.directories()[0].clone();
        let address = logger.remote_addr().unwrap();
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let mut writer = logger.take_writer("control").unwrap();
        assert!(matches!(
            writer.try_log(blob, &[0][..]),
            Ok(Logged::Accepted(_))
        ));
        let rt = runtime();
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{address}"));
        config.token = Some(token.into());
        let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
        let mut apply = |base_revision: u64, patch: &str| {
            rt.block_on(client.request(
                ManagementRequest::ApplyConfig {
                    base_revision,
                    patch: patch.as_bytes().to_vec(),
                },
                &cancel,
            ))
        };
        let routes =
            r#"{"schema":"dot_logger.config_patch.v1","routes":[{"channel":1,"targets":[1]}]}"#;
        assert!(
            matches!(
                apply(1, routes),
                Err(ClientError::Remote(RemoteError::InvalidInput))
            ),
            "a route patch must be refused"
        );
        let memory = r#"{"schema":"dot_logger.config_patch.v1","memory":{"total_bytes":1}}"#;
        assert!(matches!(
            apply(1, memory),
            Err(ClientError::Remote(RemoteError::RestartRequired))
        ));
        let warn = r#"{"schema":"dot_logger.config_patch.v1","channels":[{"channel":1,"minimum_level":"warn","sample_every":1}]}"#;
        let applied = apply(1, warn).unwrap();
        assert!(
            matches!(applied, ManagementReply::Applied(2)),
            "{applied:?}"
        );

        let error = r#"{"schema":"dot_logger.config_patch.v1","channels":[{"channel":1,"minimum_level":"error","sample_every":1}]}"#;
        assert!(matches!(
            apply(1, error),
            Err(ClientError::Remote(RemoteError::Conflict))
        ));
        assert!(matches!(
            apply(2, error),
            Err(ClientError::Remote(RemoteError::Busy))
        ));
        assert_eq!(writer.try_log(blob, &[1][..]), Ok(Logged::Skipped));
        assert!(matches!(
            writer.try_log(blob.at(Level::Warn), &[2][..]),
            Ok(Logged::Accepted(_))
        ));
        let status = rt
            .block_on(client.request(ManagementRequest::GetStatus, &cancel))
            .unwrap();
        assert!(
            matches!(status, ManagementReply::Status { revision: 2, .. }),
            "{status:?}"
        );
        // The local path continues from the remote revision.
        assert_eq!(logger.set_channel(blob, Level::Trace, 1), Ok(3));
        assert!(matches!(
            writer.try_log(blob.at(Level::Debug), &[3][..]),
            Ok(Logged::Accepted(_))
        ));
        client.disconnect();
        drop(writer);
        let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
            panic!("shutdown did not close");
        };
        assert!(report.is_success(), "{report:?}");
        let mut stored = Vec::new();
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "mcap") {
                let bytes = std::fs::read(path).unwrap();
                let reader = dot_logger::storage::NativeReader::new(&bytes, 8, 1).unwrap();
                let revision = reader.info().revision;
                for item in reader {
                    let item = item.unwrap();
                    assert_eq!(item.record.revision, revision);
                    stored.push((item.payload[0], revision));
                }
            }
        }
        stored.sort_unstable();
        assert_eq!(stored, [(0, 1), (2, 2), (3, 3)]);
    }
}

/// TASK-048 S1 finding (EV-137): when a full continuous retention fails part
/// of a batch, the output still flushes the records appended before the
/// failure into the file. Subscribers must receive those too: everything the
/// file holds, in order, and every other record counted failed.
#[test]
fn f13_tap_copies_every_record_the_file_holds_after_a_full_retention() {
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
        // Smallest valid retention for 64 KiB records; 192 records overfill it.
        .file_output(&temp.0, Retention::continuous(8 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .remote(server())
        .start()
        .unwrap();
    let address = logger.remote_addr().unwrap();
    let rt = runtime();
    let cancel = Cancellation::new();
    let receive = client_budget();
    let mut config = RemoteConfig::new(format!("http://{address}"));
    config.timeout = Duration::from_millis(200);
    let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
    let mut stream = rt
        .block_on(client.subscribe(
            &receive,
            SubscriptionFilter {
                channel: None,
                minimum_level: Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            ReceiverConfig {
                records: 16,
                record_bytes: big,
                ttl: Duration::from_secs(10),
            },
            &cancel,
        ))
        .unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let failed = |logger: &Logger| logger.health().outputs[0].failed_records;
    let mut received: Vec<u64> = Vec::new();
    let begun = std::time::Instant::now();
    let mut sent = 0_u64;
    // Bursts of 8 stay below the 16-record subscription window (no Gap).
    while sent < 192 {
        for _ in 0..8 {
            let mut payload = vec![0u8; big];
            payload[..8].copy_from_slice(&sent.to_le_bytes());
            while let Err(error) = writer.try_log(blob, &payload[..]) {
                assert!(error.is_capacity(), "{error:?}");
                std::thread::yield_now();
            }
            sent += 1;
        }
        // Every sent record is received or failed; nothing else.
        while received.len() as u64 + failed(&logger) < sent {
            assert!(
                begun.elapsed() < Duration::from_secs(30),
                "sent {sent}, received {}, failed {}",
                received.len(),
                failed(&logger)
            );
            match rt.block_on(stream.next(&cancel)) {
                Ok(Some(RemoteEvent::Record(record))) => {
                    rt.block_on(stream.handoff(
                        record,
                        |_, payload| {
                            received.push(u64::from_le_bytes(payload[..8].try_into().unwrap()));
                            true
                        },
                        &cancel,
                    ))
                    .unwrap();
                }
                Ok(Some(RemoteEvent::Gap { first, last })) => panic!("gap {first}..={last}"),
                Ok(Some(_)) => panic!("plain subscription saw a marker event"),
                Err(ClientError::Remote(RemoteError::TimedOut)) => {}
                Ok(None) => panic!("subscription ended"),
                Err(error) => panic!("subscription failed: {error:?}"),
            }
        }
    }
    drop(writer);
    let failed = failed(&logger);
    assert!(failed > 0, "the retention must fill");
    let directory = logger.directories()[0].clone();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert_eq!(report.core.required.failed, failed, "{report:?}");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mcap"))
        .collect();
    files.sort_by_key(|p| {
        p.file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u64>().ok())
    });
    let mut stored = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for item in dot_logger::storage::NativeReader::new(&bytes, big, 1).unwrap() {
            stored.push(u64::from_le_bytes(
                item.unwrap().payload[..8].try_into().unwrap(),
            ));
        }
    }
    assert_eq!(
        received, stored,
        "subscribers must get every record the file holds"
    );
    assert_eq!(stored.len() as u64 + failed, sent);
}

/// A logger with the legacy tap and one subscription that never reads.
struct IdleTap {
    _temp: Temp,
    logger: Logger,
    rt: tokio::runtime::Runtime,
    cancel: Cancellation,
    _receive: QueryBudget,
    _client: RemoteClient,
    stream: dot_logger_client::RemoteSubscription,
}

/// `slots` writer slots of `slot_bytes`; the subscription window is
/// `records` records of `slot_bytes`. The client's runtime is not polled, so
/// nothing is read and nothing is acknowledged until the test reads.
fn idle_tap(slots: usize, slot_bytes: usize, records: usize) -> IdleTap {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(slots, slot_bytes)),
        )
        .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .remote(server())
        .start()
        .unwrap();
    let address = logger.remote_addr().unwrap();
    let rt = runtime();
    let cancel = Cancellation::new();
    let receive = client_budget();
    let mut config = RemoteConfig::new(format!("http://{address}"));
    config.timeout = Duration::from_millis(200);
    let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
    let stream = rt
        .block_on(client.subscribe(
            &receive,
            SubscriptionFilter {
                channel: None,
                minimum_level: Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            ReceiverConfig {
                records,
                record_bytes: slot_bytes,
                ttl: Duration::from_secs(10),
            },
            &cancel,
        ))
        .unwrap();
    IdleTap {
        _temp: temp,
        logger,
        rt,
        cancel,
        _receive: receive,
        _client: client,
        stream,
    }
}

fn log_blobs(logger: &Logger, count: usize, len: usize) {
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for i in 0..count {
        let payload = vec![i as u8; len];
        while let Err(error) = writer.try_log(blob, &payload[..]) {
            assert!(error.is_capacity(), "{error:?}");
            std::thread::yield_now();
        }
    }
}

/// Wait (bounded) until the tap has been offered `copies` copies.
fn wait_offered(logger: &Logger, copies: u64) -> dot_logger::logger::TapReport {
    let begun = std::time::Instant::now();
    loop {
        let tap = logger.health().tap.expect("tap declared");
        if tap.offered.records >= copies {
            return tap;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(30),
            "{tap:?} {:?}",
            logger.health()
        );
        std::thread::yield_now();
    }
}

/// Read what the stream still delivers after shutdown; returns the records.
fn read_to_end(
    rt: &tokio::runtime::Runtime,
    stream: &mut dot_logger_client::RemoteSubscription,
    cancel: &Cancellation,
) -> u64 {
    let mut received = 0;
    let begun = std::time::Instant::now();
    while begun.elapsed() < Duration::from_secs(20) {
        match rt.block_on(stream.next(cancel)) {
            Ok(Some(RemoteEvent::Record(record))) => {
                let _ = rt.block_on(stream.handoff(
                    record,
                    |_, _| {
                        received += 1;
                        true
                    },
                    cancel,
                ));
            }
            Ok(Some(_)) | Err(ClientError::Remote(RemoteError::TimedOut)) => {}
            Ok(None) | Err(_) => return received,
        }
    }
    panic!("the stream did not end");
}

/// TASK-057 loss path A: a subscription window that overflows while the
/// logger runs is counted as gap, live in `Health::tap` and finally in the
/// shutdown report.
#[test]
fn tap_counts_window_overflow_as_gap() {
    // A 4-record window; sent copies stay in it until acknowledged, and
    // nothing acknowledges here: 4 copies queue, 16 overflow.
    let tap = idle_tap(64, 64, 4);
    let IdleTap {
        logger,
        rt,
        cancel,
        mut stream,
        ..
    } = tap;
    log_blobs(&logger, 20, 3);
    let live = wait_offered(&logger, 20);
    assert_eq!(live.gap.records, 16, "{live:?}");
    assert_eq!(live.gap.bytes, 16 * 3, "{live:?}");
    assert!(!live.finalized, "{live:?}");
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(30)).unwrap() else {
        panic!("shutdown must close");
    };
    let t = report.tap.expect("tap declared");
    assert!(t.finalized, "{report:?}");
    assert_eq!((t.offered.records, t.offered.bytes), (20, 20 * 3), "{t:?}");
    assert_eq!((t.gap.records, t.gap.bytes), (16, 16 * 3), "{t:?}");
    assert_eq!(t.acked.records, 0, "{t:?}");
    // The window's 4 copies are cut or sent without an acknowledgement.
    assert_eq!(t.cut.records + t.unacked.records, 4, "{t:?}");
    assert_eq!(t.cut.bytes + t.unacked.bytes, 4 * 3, "{t:?}");
    // The file output is whole: the tap's losses do not touch it.
    assert!(report.is_success(), "{report:?}");
    assert!(read_to_end(&rt, &mut stream, &cancel) <= t.unacked.records);
}

/// TASK-057 loss path B: copies still queued when shutdown closes the tap are
/// `cut`, sent but unacknowledged ones `unacked`; every offered copy is
/// accounted for, and what the subscriber reads afterwards is within them.
#[test]
fn tap_counts_the_tail_cut_at_shutdown() {
    let big = 256 * 1024;
    // 16 records of 256 KiB fill the window exactly (no gap); the transport
    // cannot take 4 MiB from a client that reads nothing.
    // Bound, so the temp directory and the client stay alive.
    let tap = idle_tap(16, big, 16);
    let IdleTap {
        logger,
        rt,
        cancel,
        mut stream,
        ..
    } = tap;
    log_blobs(&logger, 16, big);
    wait_offered(&logger, 16);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(30)).unwrap() else {
        panic!("shutdown must close");
    };
    let t = report.tap.expect("tap declared");
    assert!(t.finalized, "{report:?}");
    assert_eq!(t.offered.records, 16, "{t:?}");
    assert_eq!(t.offered.bytes, 16 * big as u64, "{t:?}");
    assert_eq!((t.gap.records, t.acked.records), (0, 0), "{t:?}");
    assert!(t.cut.records > 0, "nothing cut: {t:?}");
    assert_eq!(t.cut.records + t.unacked.records, 16, "{t:?}");
    assert_eq!(t.cut.bytes + t.unacked.bytes, 16 * big as u64, "{t:?}");
    // Now the subscriber reads to the end: it gets at most the copies that
    // were sent, so received + gap + cut never exceeds what was offered, and
    // the copies it never gets are all counted.
    let received = read_to_end(&rt, &mut stream, &cancel);
    assert!(received <= t.unacked.records, "{received} {t:?}");
    assert!(
        received + t.gap.records + t.cut.records <= t.offered.records,
        "{received} {t:?}"
    );
}

/// No subscription: nothing is offered, so nothing is counted; the tap
/// exists and its counts are final and zero.
#[test]
fn tap_without_a_subscriber_counts_nothing() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .remote(server())
        .start()
        .unwrap();
    log_blobs(&logger, 5, 3);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    let t = report.tap.expect("tap declared");
    let zero = dot_logger::routing::Volume::default();
    assert!(t.finalized, "{t:?}");
    assert_eq!(
        [t.offered, t.acked, t.gap, t.cut, t.unacked],
        [zero; 5],
        "{t:?}"
    );
}

/// Without `remote()` there is no tap report, live or final.
#[test]
fn no_tap_means_no_tap_report() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget())
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    log_blobs(&logger, 3, 3);
    assert!(logger.health().tap.is_none());
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.tap.is_none(), "{report:?}");
}
