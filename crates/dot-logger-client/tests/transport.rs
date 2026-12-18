//! Actual socket/native DTO, handoff ACK and cancellation contracts.
#![cfg(feature = "remote")]
#![allow(clippy::unwrap_used)]
use dot_logger::{adapters::remote::*, capture::*, config::*, platform::*, query::QueryBudget};
use dot_logger_client::{
    Cancellation, ClientError, ReceiverConfig, RemoteClient, RemoteConfig, RemoteEvent,
};
use std::time::Duration;

fn budget() -> QueryBudget {
    let mib = 1024 * 1024;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 132 * mib,
            input_bytes: mib,
            raw_bytes: 0,
            output_bytes: mib,
            external_bytes: 128 * mib,
            control_bytes: mib,
            worker_bytes: mib,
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
fn limits() -> RemoteLimits {
    RemoteLimits {
        connections: 2,
        subscriptions: 2,
        commands: 2,
        message_bytes: MAX_CHUNK_BYTES + 1024,
        record_bytes: 8 * 1024 * 1024,
        subscription_records: 2,
        subscription_bytes: 16 * 1024 * 1024,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(2),
    }
}
fn record(sequence: u64, length: usize) -> CapturedRecord {
    CapturedRecord {
        receipt: CaptureReceipt {
            session_id: 42,
            producer_id: 0,
            accepted_seq: sequence,
        },
        metadata: RecordMetadata {
            channel_id: 7,
            schema_id: 99,
            schema_version: 1,
            mono_ns: sequence,
            real_ns: sequence as i64,
            source_time: None,
            level: Level::Info,
            importance: Some(Importance::Normal),
        },
        revision: 1,
        payload_len: length,
    }
}
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn native_status_and_large_subscription_ack_use_the_actual_connection() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, mut inbox) = RemoteHub::new(&budget, limits()).unwrap();
        let server = RemoteServer::bind(
            ServerConfig {
                enabled: true,
                ..ServerConfig::default()
            },
            hub.clone(),
        )
        .await
        .unwrap();
        let address = server.local_addr().unwrap();
        let (stop, done) = tokio::sync::oneshot::channel();
        let server_task = tokio::spawn(server.serve(async {
            let _ = done.await;
        }));
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{address}")), &cancel)
                .await
                .unwrap();
        let host = tokio::spawn(async move {
            loop {
                if let Some(command) = inbox.try_next() {
                    assert!(matches!(command.request(), ManagementRequest::GetStatus));
                    command.respond(Ok(ManagementReply::Status {
                        session: 42,
                        revision: 1,
                        report: Vec::new(),
                    }));
                    break;
                }
                tokio::task::yield_now().await;
            }
        });
        assert!(matches!(
            client
                .request(ManagementRequest::GetStatus, &cancel)
                .await
                .unwrap(),
            ManagementReply::Status {
                session: 42,
                revision: 1,
                ref report,
            } if report.is_empty()
        ));
        host.await.unwrap();
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: Some(7),
                    minimum_level: Level::Info,
                    originals: true,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8 * 1024 * 1024,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let payload = vec![7u8; 8 * 1024 * 1024];
        let ack = hub
            .offer(ids[0], record(1, payload.len()), &payload, true, 1)
            .unwrap();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        assert_eq!(ack.state(), AckState::Pending);
        stream
            .handoff(
                ready,
                |r, bytes| r.receipt.accepted_seq == 1 && bytes == payload,
                &cancel,
            )
            .await
            .unwrap();
        stream.flush(&cancel).await.unwrap();
        assert_eq!(ack.state(), AckState::Acknowledged);
        let pending = hub.offer(ids[0], record(2, 1), &[9], false, 1).unwrap();
        client.disconnect();
        assert!(stream.next(&cancel).await.is_err());
        drop(stream);
        tokio::time::timeout(Duration::from_secs(2), async {
            while pending.state() == AckState::Pending {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(pending.state(), AckState::Unknown);
        drop(client);
        stop.send(()).unwrap();
        server_task.await.unwrap().unwrap();
        drop((ack, pending));
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}

#[test]
fn unsafe_endpoint_and_cancelled_connect_are_rejected_without_secret_output() {
    runtime().block_on(async {
        let cancel = Cancellation::new();
        assert!(matches!(
            RemoteClient::connect(RemoteConfig::new("http://192.0.2.1:1"), &cancel).await,
            Err(ClientError::Remote(RemoteError::PermissionDenied))
        ));
        cancel.cancel();
        assert!(matches!(
            RemoteClient::connect(RemoteConfig::new("http://127.0.0.1:1"), &cancel).await,
            Err(ClientError::Cancelled)
        ));
    });
}

#[test]
fn handoff_preflight_expiry_and_generation_are_not_consumer_rejections() {
    runtime().block_on(async {
        // Long enough that the record reaches `next` before it can lapse.
        let ttl = Duration::from_secs(2);
        for expire in [false, true] {
            let budget = budget();
            let (hub, inbox, addr, stop, server) = start(
                ServerConfig {
                    enabled: true,
                    ..Default::default()
                },
                limits(),
                &budget,
            )
            .await;
            let cancel = Cancellation::new();
            let mut client =
                RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                    .await
                    .unwrap();
            let mut stream = client
                .subscribe(
                    &budget,
                    SubscriptionFilter {
                        channel: None,
                        minimum_level: Level::Trace,
                        originals: false,
                        overflow: OverflowPolicy::Gap,
                    },
                    ReceiverConfig {
                        records: 1,
                        record_bytes: 8,
                        ttl,
                    },
                    &cancel,
                )
                .await
                .unwrap();
            let mut ids = [0; 2];
            assert_eq!(hub.subscriptions(&mut ids), 1);
            let ack = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
            let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
                panic!("record")
            };
            if expire {
                // The lease started at the offer, before this sleep: waiting
                // past `ttl` is a lower bound that no runner delay can break.
                tokio::time::sleep(ttl + Duration::from_millis(100)).await;
            } else {
                stream.discard_generations(2).unwrap();
            }
            let mut called = false;
            assert_eq!(
                stream
                    .handoff(
                        ready,
                        |_, _| {
                            called = true;
                            true
                        },
                        &cancel
                    )
                    .await,
                Err(ClientError::Remote(RemoteError::Gone))
            );
            assert!(!called);
            assert_ne!(ack.state(), AckState::Acknowledged);
            drop((stream, client, inbox, ack));
            stop.send(()).unwrap();
            server.await.unwrap().unwrap();
            drop(hub);
            assert_eq!(budget.used_bytes(), 0);
        }
    });
}

#[test]
fn local_next_timeout_preserves_subscription_but_server_lease_and_cancel_close_it() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{addr}"));
        // One deadline for connect, subscribe, ACK RPCs and `next`; the two
        // idle `next` calls below each wait it out, so it stays at 1 s.
        config.timeout = Duration::from_secs(1);
        let mut client = RemoteClient::connect(config, &cancel).await.unwrap();
        let filter = SubscriptionFilter {
            channel: None,
            minimum_level: Level::Trace,
            originals: false,
            overflow: OverflowPolicy::Gap,
        };
        let mut stream = client
            .subscribe(
                &budget,
                filter,
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8,
                    // Above the two idle waits below plus any runner delay.
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        for _ in 0..2 {
            assert!(matches!(
                stream.next(&cancel).await,
                Err(ClientError::Remote(RemoteError::TimedOut))
            ));
        }
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let ack = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        stream.handoff(ready, |_, _| true, &cancel).await.unwrap();
        stream.flush(&cancel).await.unwrap();
        assert_eq!(ack.state(), AckState::Acknowledged);
        drop(stream);
        subscriptions_settle(&hub, 0).await;
        let mut stream = client
            .subscribe(
                &budget,
                filter,
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8,
                    // The server's lease (100 ms) must lapse before the local
                    // wait (1 s): the first `next` then reports the server's
                    // TimedOut and closes, the second sees the end.
                    ttl: Duration::from_millis(100),
                },
                &cancel,
            )
            .await
            .unwrap();
        assert!(matches!(
            stream.next(&cancel).await,
            Err(ClientError::Remote(RemoteError::TimedOut))
        ));
        assert!(stream.next(&cancel).await.unwrap().is_none());
        drop(stream);
        subscriptions_settle(&hub, 0).await;
        let mut stream = client
            .subscribe(
                &budget,
                filter,
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8,
                    ttl: Duration::from_secs(2),
                },
                &cancel,
            )
            .await
            .unwrap();
        cancel.cancel();
        assert!(matches!(
            stream.next(&cancel).await,
            Err(ClientError::Cancelled)
        ));
        drop((stream, client, inbox, ack));
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}

#[test]
fn corrupt_and_oversized_host_responses_keep_their_failure_category() {
    runtime().block_on(async {
        let budget = budget();
        let token = "test-only-manage-credential";
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                tokens: vec![AccessToken::new(token.into(), Permission::Manage).unwrap()],
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{addr}"));
        config.token = Some(token.into());
        config.message_bytes = 2048;
        let mut client = RemoteClient::connect(config, &cancel).await.unwrap();
        let host = tokio::spawn(async move {
            command(&mut inbox).await.respond(Err(RemoteError::Corrupt));
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Report(vec![0; 4096])));
        });
        assert!(matches!(
            client.request(ManagementRequest::GetStatus, &cancel).await,
            Err(ClientError::Remote(RemoteError::Corrupt))
        ));
        assert!(matches!(
            client
                .request(ManagementRequest::RunCheck { plan: 1 }, &cancel)
                .await,
            Err(ClientError::Remote(RemoteError::Limit))
        ));
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}

#[test]
fn next_timeout_during_partial_tcp_frame_retains_decoder_and_record() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    runtime().block_on(async {
        let budget = budget();
        let (hub, inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_addr = listener.local_addr().unwrap();
        let pause = Arc::new(AtomicBool::new(false));
        let pause_copy = pause.clone();
        // The proxy holds the rest of the frame until the test releases it,
        // so the local timeout cannot race a timed delay.
        let release = Arc::new(tokio::sync::Notify::new());
        let release_copy = release.clone();
        // REV-100 RV-403: the proxy says when the first byte is out and it
        // holds the rest, so the local timeout below is one inside the frame.
        let (held_tx, held_rx) = tokio::sync::oneshot::channel();
        let mut held_tx = Some(held_tx);
        let (upload_tx, upload_rx) = tokio::sync::oneshot::channel();
        let proxy = tokio::spawn(async move {
            let (downstream, _) = listener.accept().await.unwrap();
            let upstream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let (mut down_read, mut down_write) = downstream.into_split();
            let (mut up_read, mut up_write) = upstream.into_split();
            let upload = tokio::spawn(async move {
                let _ = tokio::io::copy(&mut down_read, &mut up_write).await;
            });
            // The test owner must join both proxy directions before expecting
            // the shared server reservation to be released.
            upload_tx.send(upload).unwrap();
            let mut bytes = [0; 1024];
            loop {
                let n = up_read.read(&mut bytes).await.unwrap();
                if n == 0 {
                    break;
                }
                if pause_copy.swap(false, Ordering::AcqRel) {
                    down_write.write_all(&bytes[..1]).await.unwrap();
                    if let Some(held) = held_tx.take() {
                        let _ = held.send(());
                    }
                    release_copy.notified().await;
                    down_write.write_all(&bytes[1..n]).await.unwrap();
                } else {
                    down_write.write_all(&bytes[..n]).await.unwrap();
                }
            }
        });
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{proxy_addr}"));
        config.timeout = Duration::from_secs(1);
        let mut client = RemoteClient::connect(config, &cancel).await.unwrap();
        let upload = upload_rx.await.unwrap();
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: false,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8192,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        pause.store(true, Ordering::Release);
        let payload = vec![7; 8192];
        let ack = hub
            .offer(ids[0], record(1, payload.len()), &payload, false, 1)
            .unwrap();
        tokio::time::timeout(Duration::from_secs(30), held_rx)
            .await
            .unwrap_or_else(|_| panic!("the proxy never held a frame"))
            .unwrap();
        assert!(matches!(
            stream.next(&cancel).await,
            Err(ClientError::Remote(RemoteError::TimedOut))
        ));
        release.notify_one();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        stream
            .handoff(ready, |_, data| data == payload, &cancel)
            .await
            .unwrap();
        stream.flush(&cancel).await.unwrap();
        assert_eq!(ack.state(), AckState::Acknowledged);
        drop((stream, client, ack, inbox));
        proxy.abort();
        let _ = proxy.await;
        upload.abort();
        let _ = upload.await;
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}

async fn start(
    config: ServerConfig,
    limits: RemoteLimits,
    budget: &QueryBudget,
) -> (
    RemoteHub,
    CommandInbox,
    std::net::SocketAddr,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<Result<(), RemoteError>>,
) {
    let (hub, inbox) = RemoteHub::new(budget, limits).unwrap();
    let server = RemoteServer::bind(config, hub.clone()).await.unwrap();
    let address = server.local_addr().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(server.serve(async {
        let _ = rx.await;
    }));
    (hub, inbox, address, tx, task)
}
/// Wait until the server holds exactly `want` subscriptions, then list their
/// ids. A client-side close or drop reaches the server asynchronously, so a
/// count read straight after it is not decided yet; the bound is far above any
/// runner delay and ends at once on the normal path.
async fn subscriptions_settle(hub: &RemoteHub, want: usize) -> [u64; 2] {
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let mut ids = [0; 2];
            if hub.subscriptions(&mut ids) == want {
                return ids;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the server never held {want} subscription(s)"))
}
async fn command(inbox: &mut CommandInbox) -> dot_logger::adapters::remote::Command {
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Some(c) = inbox.try_next() {
                return c;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}
#[test]
fn completion_claim_without_requested_boundary_is_rejected() {
    runtime().block_on(async {
        use dot_logger::completion::*;
        let budget = budget();
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let host = tokio::spawn(async move {
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Completion(RecordStatus {
                    confirmed: Boundaries::only(Boundary::Written),
                    outcome: QueryOutcome::Complete,
                })));
        });
        let result = client
            .request(
                ManagementRequest::GetCompletion {
                    receipt: record(1, 1).receipt,
                    target: 1,
                    boundary: Boundary::ReceiverAcknowledged,
                },
                &cancel,
            )
            .await;
        assert!(matches!(
            result,
            Err(ClientError::Remote(RemoteError::Corrupt))
        ));
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn every_completion_outcome_and_reason_survives_the_actual_wire() {
    runtime().block_on(async {
        use dot_logger::{completion::*, routing::DropReason};
        let statuses = [
            QueryOutcome::Complete,
            QueryOutcome::Pending,
            QueryOutcome::Failed(FailureReason::IoFailure),
            QueryOutcome::Failed(FailureReason::SyncFailure),
            QueryOutcome::Failed(FailureReason::AdapterFailure),
            QueryOutcome::Dropped(DropReason::Capacity),
            QueryOutcome::Dropped(DropReason::RetryExhausted),
            QueryOutcome::Dropped(DropReason::PendingFull),
            QueryOutcome::Dropped(DropReason::Expired),
            QueryOutcome::Dropped(DropReason::Cancelled),
            QueryOutcome::Unknown,
            QueryOutcome::Expired,
            QueryOutcome::NotRouted,
            QueryOutcome::Busy,
        ]
        .map(|outcome| RecordStatus {
            confirmed: Boundaries::only(Boundary::Enqueued)
                | Boundaries::only(Boundary::Written)
                | Boundaries::only(Boundary::Synced),
            outcome,
        });
        let budget = budget();
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let host = tokio::spawn(async move {
            for (i, status) in statuses.into_iter().enumerate() {
                let c = command(&mut inbox).await;
                let ManagementRequest::GetCompletion {
                    receipt,
                    target: 3,
                    boundary: Boundary::Synced,
                } = *c.request()
                else {
                    panic!("completion request")
                };
                assert_eq!(receipt, record(i as u64 + 1, 1).receipt);
                c.respond(Ok(ManagementReply::Completion(status)));
            }
        });
        for (i, status) in statuses.into_iter().enumerate() {
            let reply = client
                .request(
                    ManagementRequest::GetCompletion {
                        receipt: record(i as u64 + 1, 1).receipt,
                        target: 3,
                        boundary: Boundary::Synced,
                    },
                    &cancel,
                )
                .await
                .unwrap();
            let ManagementReply::Completion(got) = reply else {
                panic!("completion reply")
            };
            assert_eq!(
                (got.outcome, got.confirmed),
                (status.outcome, status.confirmed)
            );
        }
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn stale_replay_generation_reply_is_rejected() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let host = tokio::spawn(async move {
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Replay {
                    generation: 1,
                    state: dot_logger::replay::ReplayState::Paused,
                }));
        });
        let result = client
            .request(
                ManagementRequest::Replay {
                    handle: 9,
                    action: ReplayAction::Pause,
                    generation: 9,
                    from: 0,
                    speed: dot_logger::replay::Speed::REALTIME,
                },
                &cancel,
            )
            .await;
        assert!(matches!(
            result,
            Err(ClientError::Remote(RemoteError::Corrupt))
        ));
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn tls_read_manage_permissions_and_fixed_errors_do_not_expose_credentials() {
    runtime().block_on(async {
        const CERT: &[u8] =
            include_bytes!("../../dot-logger/tests/fixtures/remote/test-only-cert.pem");
        const KEY: &[u8] =
            include_bytes!("../../dot-logger/tests/fixtures/remote/test-only-key.pem");
        let budget = budget();
        let mut l = limits();
        l.connections = 4;
        let config = ServerConfig {
            enabled: true,
            address: "0.0.0.0:0".parse().unwrap(),
            tokens: vec![
                AccessToken::new("test-only-read-credential".into(), Permission::Read).unwrap(),
                AccessToken::new("test-only-manage-credential".into(), Permission::Manage).unwrap(),
            ],
            tls: Some(TlsIdentity::new(CERT.to_vec(), KEY.to_vec()).unwrap()),
            ..Default::default()
        };
        let (hub, mut inbox, addr, stop, server) = start(config, l, &budget).await;
        let cancel = Cancellation::new();
        for token in ["test-only-bad-credential", "test-only-read-credential"] {
            let mut cfg = RemoteConfig::new(format!("https://127.0.0.1:{}", addr.port()));
            cfg.ca_certificate = Some(CERT.to_vec());
            cfg.tls_domain = Some("localhost".into());
            cfg.token = Some(token.into());
            let mut client = RemoteClient::connect(cfg, &cancel).await.unwrap();
            let result = client
                .request(ManagementRequest::RunCheck { plan: 1 }, &cancel)
                .await;
            let error = result.unwrap_err();
            assert_eq!(error, ClientError::Remote(RemoteError::PermissionDenied));
            assert!(!error.to_string().contains(token));
            assert!(inbox.try_next().is_none());
        }
        let mut cfg = RemoteConfig::new(format!("https://127.0.0.1:{}", addr.port()));
        cfg.ca_certificate = Some(CERT.to_vec());
        cfg.tls_domain = Some("localhost".into());
        cfg.token = Some("test-only-manage-credential".into());
        let mut client = RemoteClient::connect(cfg, &cancel).await.unwrap();
        let host = tokio::spawn(async move {
            let c = command(&mut inbox).await;
            assert!(matches!(
                c.request(),
                ManagementRequest::RunCheck { plan: 1 }
            ));
            c.respond(Err(RemoteError::Unsupported));
        });
        assert!(matches!(
            client
                .request(ManagementRequest::RunCheck { plan: 1 }, &cancel)
                .await,
            Err(ClientError::Remote(RemoteError::Unsupported))
        ));
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn cancellation_keeps_actual_host_command_capacity_until_its_owner_finishes() {
    runtime().block_on(async {
        let budget = budget();
        let mut l = limits();
        l.commands = 1;
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            l,
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let token = cancel.clone();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let wait =
            tokio::spawn(async move { client.request(ManagementRequest::GetStatus, &token).await });
        let retained = command(&mut inbox).await;
        cancel.cancel();
        assert!(matches!(wait.await.unwrap(), Err(ClientError::Cancelled)));
        tokio::time::timeout(Duration::from_secs(2), async {
            while !retained.cancelled() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let fresh = Cancellation::new();
        let mut client = RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &fresh)
            .await
            .unwrap();
        assert!(matches!(
            client.request(ManagementRequest::GetStatus, &fresh).await,
            Err(ClientError::Remote(RemoteError::Limit))
        ));
        retained.respond(Err(RemoteError::Unsupported));
        let host = tokio::spawn(async move {
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Status {
                    session: 42,
                    revision: 1,
                    report: Vec::new(),
                }));
        });
        assert!(
            client
                .request(ManagementRequest::GetStatus, &fresh)
                .await
                .is_ok()
        );
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn gap_consumer_rejection_and_cancel_after_handoff_never_claim_ack_success() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let filter = SubscriptionFilter {
            channel: None,
            minimum_level: Level::Trace,
            originals: false,
            overflow: OverflowPolicy::Gap,
        };
        let mut stream = client
            .subscribe(
                &budget,
                filter,
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let first = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        let discarded = hub.offer(ids[0], record(2, 1), &[2], false, 1).unwrap();
        assert_eq!(discarded.state(), AckState::Dropped);
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        assert_eq!(
            stream.handoff(ready, |_, _| false, &cancel).await,
            Err(ClientError::ConsumerRejected)
        );
        assert!(matches!(
            stream.next(&cancel).await.unwrap(),
            Some(RemoteEvent::Gap { first: 2, last: 2 })
        ));
        assert_eq!(first.state(), AckState::Pending);
        drop(stream);
        tokio::time::timeout(Duration::from_secs(2), async {
            while first.state() == AckState::Pending {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(first.state(), AckState::Unknown);
        // The ACK turned Unknown when the server saw the close; the registry
        // may still list the dropped stream for a moment.
        subscriptions_settle(&hub, 0).await;
        let mut stream = client
            .subscribe(
                &budget,
                filter,
                ReceiverConfig {
                    records: 1,
                    record_bytes: 8,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let pending = hub.offer(ids[0], record(3, 1), &[3], false, 1).unwrap();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        assert_eq!(
            stream
                .handoff(
                    ready,
                    |_, _| {
                        cancel.cancel();
                        true
                    },
                    &cancel
                )
                .await,
            Err(ClientError::AcknowledgementUnknown)
        );
        drop(stream);
        tokio::time::timeout(Duration::from_secs(2), async {
            while pending.state() == AckState::Pending {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(pending.state(), AckState::Unknown);
        drop((first, discarded, pending, inbox, client));
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn config_conflict_busy_restart_and_status_report_keep_their_meaning() {
    runtime().block_on(async {
        let budget = budget();
        let token = "test-only-manage-credential";
        let (hub, mut inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                tokens: vec![AccessToken::new(token.into(), Permission::Manage).unwrap()],
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{addr}"));
        config.token = Some(token.into());
        let mut client = RemoteClient::connect(config, &cancel).await.unwrap();
        let host = tokio::spawn(async move {
            for e in [
                RemoteError::Conflict,
                RemoteError::Busy,
                RemoteError::RestartRequired,
                RemoteError::Version,
                RemoteError::Disabled,
            ] {
                command(&mut inbox).await.respond(Err(e));
            }
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Status {
                    session: 7,
                    revision: 3,
                    report: b"{\"schema\":\"x\"}".to_vec(),
                }));
            command(&mut inbox)
                .await
                .respond(Ok(ManagementReply::Status {
                    session: 7,
                    revision: 3,
                    report: Vec::new(),
                }));
        });
        let apply = || ManagementRequest::ApplyConfig {
            base_revision: 1,
            patch: b"{}".to_vec(),
        };
        for expected in [
            RemoteError::Conflict,
            RemoteError::Busy,
            RemoteError::RestartRequired,
            RemoteError::Version,
            RemoteError::Transport,
        ] {
            match client.request(apply(), &cancel).await {
                Err(ClientError::Remote(e)) => assert_eq!(e, expected),
                other => panic!("{other:?}"),
            }
        }
        for expected in [b"{\"schema\":\"x\"}".as_slice(), b""] {
            match client.request(ManagementRequest::GetStatus, &cancel).await {
                Ok(ManagementReply::Status {
                    session: 7,
                    revision: 3,
                    report,
                }) => assert_eq!(report, expected),
                other => panic!("{other:?}"),
            }
        }
        host.await.unwrap();
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}

// REV-071 RV-178: an unacknowledged record expiring closes the subscription
// and wakes its stream at once, instead of leaving it waiting for a later
// record's timer.
#[test]
fn an_expired_record_ends_the_waiting_stream_at_once() {
    runtime().block_on(async {
        // First offer at 0, second at ttl/2, third at 1.1 * ttl (the first
        // lapsed 0.1 * ttl ago), the second's own timer at 1.5 * ttl.
        let ttl = Duration::from_secs(3);
        let budget = budget();
        let (hub, _inbox, addr, _stop, _server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: false,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: 2,
                    record_bytes: 8,
                    ttl,
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let _first = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        assert!(stream.next(&cancel).await.unwrap().is_some());
        // The second offer must come before the first record lapses.
        tokio::time::sleep(ttl / 2).await;
        let before_second = std::time::Instant::now();
        let _second = hub.offer(ids[0], record(2, 1), &[2], false, 1).unwrap();
        assert!(stream.next(&cancel).await.unwrap().is_some());
        let waiting = tokio::spawn(async move { stream.next(&cancel).await.map(|_| ()) });
        // The first record lapses at `ttl`; the third offer (after this
        // sleep, so past it) notices that. The second record's own timer
        // fires only at `before_second + ttl`, 0.4 * ttl later still.
        tokio::time::sleep(ttl * 6 / 10).await;
        let _ = hub.offer(ids[0], record(3, 1), &[3], false, 1);
        let end = waiting.await.unwrap();
        let woke_at = std::time::Instant::now();
        assert!(
            matches!(end, Err(ClientError::Remote(RemoteError::Gone))),
            "expected Gone, got {end:?}"
        );
        // Decided by order, not by a runner-speed bound: the wake came before
        // the second record's own timer could have fired.
        assert!(
            woke_at < before_second + ttl,
            "woke {:?} after the second record's own timer was due",
            woke_at.saturating_duration_since(before_second + ttl)
        );
    });
}

// REV-071 RV-177: a stream that ends while handed-off ACKs are still queued
// or in flight does not look like a clean end; every later call says Unknown.
// On loopback both ACK RPCs may already be confirmed when the server closes;
// nothing is unsettled then, so the server's own end (a clean end or Gone) is
// right, and it is accepted only with both ACKs confirmed.
#[test]
fn stream_end_with_unsettled_acks_reports_unknown_not_a_clean_end() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, _inbox, addr, _stop, _server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: false,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: 2,
                    record_bytes: 8,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let _first = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        let _second = hub.offer(ids[0], record(2, 1), &[2], false, 1).unwrap();
        for _ in 0..2 {
            let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
                panic!("record")
            };
            stream.handoff(ready, |_, _| true, &cancel).await.unwrap();
        }
        hub.close();
        let first = stream.next(&cancel).await.map(|e| e.is_some());
        let confirmed = stream.acknowledged();
        if confirmed == 2 {
            assert!(
                matches!(
                    first,
                    Ok(false) | Err(ClientError::Remote(RemoteError::Gone))
                ),
                "a stream end after every ACK was confirmed returned {first:?}"
            );
        } else {
            for end in [first, stream.next(&cancel).await.map(|e| e.is_some())] {
                assert!(
                    matches!(end, Err(ClientError::AcknowledgementUnknown)),
                    "a stream end with unsettled ACKs returned {end:?} ({confirmed} confirmed)"
                );
            }
        }
    });
}

// REV-071 RV-191: a connection that closes while handed-off ACKs are not yet
// confirmed reports them as unknown from next and handoff, not as a plain
// disconnect. On loopback the ACK RPC may already be confirmed when the
// connection closes; then a plain disconnect is the right answer, so the test
// asserts that a disconnect is reported only for confirmed ACKs. The unsettled
// cases with fixed timing are unit tests in transport.rs.
#[test]
fn a_closed_connection_with_queued_acks_reports_unknown_not_disconnected() {
    runtime().block_on(async {
        let budget = budget();
        let (hub, _inbox, addr, _stop, _server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            limits(),
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let subscribe = async || {
            let mut client =
                RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                    .await
                    .unwrap();
            let stream = client
                .subscribe(
                    &budget,
                    SubscriptionFilter {
                        channel: None,
                        minimum_level: Level::Trace,
                        originals: false,
                        overflow: OverflowPolicy::Gap,
                    },
                    ReceiverConfig {
                        records: 2,
                        record_bytes: 8,
                        ttl: Duration::from_secs(10),
                    },
                    &cancel,
                )
                .await
                .unwrap();
            (client, stream)
        };
        // next: one handed-off ACK queued, then the connection closes.
        let (mut client, mut stream) = subscribe().await;
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let _first = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        stream.handoff(ready, |_, _| true, &cancel).await.unwrap();
        client.disconnect();
        let end = stream.next(&cancel).await.map(|_| ());
        assert!(
            matches!(end, Err(ClientError::AcknowledgementUnknown))
                || (end == Err(ClientError::Disconnected) && stream.acknowledged() == 1),
            "next after a close with an unconfirmed ACK returned {end:?} ({} confirmed)",
            stream.acknowledged()
        );
        drop(stream);
        // The server learns of the close asynchronously: wait for it before
        // counting the second connection's subscription.
        subscriptions_settle(&hub, 0).await;
        // handoff: the second record arrives, then the connection closes.
        let (mut client, mut stream) = subscribe().await;
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let _first = hub.offer(ids[0], record(1, 1), &[1], false, 1).unwrap();
        let _second = hub.offer(ids[0], record(2, 1), &[2], false, 1).unwrap();
        let mut ready = Vec::new();
        for _ in 0..2 {
            let RemoteEvent::Record(record) = stream.next(&cancel).await.unwrap().unwrap() else {
                panic!("record")
            };
            ready.push(record);
        }
        let second = ready.pop().unwrap();
        stream
            .handoff(ready.pop().unwrap(), |_, _| true, &cancel)
            .await
            .unwrap();
        client.disconnect();
        let end = stream.handoff(second, |_, _| true, &cancel).await;
        assert!(
            matches!(end, Err(ClientError::AcknowledgementUnknown))
                || (end == Err(ClientError::Disconnected) && stream.acknowledged() == 1),
            "handoff after a close with an unconfirmed ACK returned {end:?} ({} confirmed)",
            stream.acknowledged()
        );
    });
}

// ADR-015: handoff queues the ACK and returns without waiting for the server;
// flush sends what is queued and waits for every ACK RPC, and a failure after
// handoff surfaces on a later call as AcknowledgementUnknown.
#[test]
fn pipelined_handoffs_are_confirmed_by_flush_and_later_failures_stay_unknown() {
    runtime().block_on(async {
        let budget = budget();
        let window = 64;
        let (hub, inbox, addr, stop, server) = start(
            ServerConfig {
                enabled: true,
                ..Default::default()
            },
            RemoteLimits {
                subscription_records: window,
                ..limits()
            },
            &budget,
        )
        .await;
        let cancel = Cancellation::new();
        let mut client =
            RemoteClient::connect(RemoteConfig::new(format!("http://{addr}")), &cancel)
                .await
                .unwrap();
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: false,
                    overflow: OverflowPolicy::Gap,
                },
                ReceiverConfig {
                    records: window,
                    record_bytes: 8,
                    ttl: Duration::from_secs(10),
                },
                &cancel,
            )
            .await
            .unwrap();
        let mut ids = [0; 2];
        assert_eq!(hub.subscriptions(&mut ids), 1);
        let mut pending = Vec::new();
        for round in 0..4u64 {
            for i in 0..window as u64 {
                let seq = round * window as u64 + i + 1;
                pending.push(
                    hub.offer(ids[0], record(seq, 1), &[seq as u8], false, 1)
                        .unwrap(),
                );
            }
            for _ in 0..window {
                let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap()
                else {
                    panic!("record")
                };
                stream.handoff(ready, |_, _| true, &cancel).await.unwrap();
            }
            stream.flush(&cancel).await.unwrap();
            assert!(pending.iter().all(|p| p.state() == AckState::Acknowledged));
            assert_eq!(stream.acknowledged(), pending.len() as u64);
        }
        let last = hub.offer(ids[0], record(1000, 1), &[1], false, 1).unwrap();
        let RemoteEvent::Record(ready) = stream.next(&cancel).await.unwrap().unwrap() else {
            panic!("record")
        };
        stream.handoff(ready, |_, _| true, &cancel).await.unwrap();
        client.disconnect();
        // On loopback the last ACK RPC may be confirmed before the disconnect;
        // flush then rightly succeeds and counts it. Otherwise it is unknown.
        let flushed = stream.flush(&cancel).await;
        if flushed.is_ok() {
            assert_eq!(stream.acknowledged(), pending.len() as u64 + 1);
        } else {
            assert_eq!(flushed, Err(ClientError::AcknowledgementUnknown));
            // The failure stays reported and never adds the unknown handoff.
            assert_eq!(
                stream.flush(&cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );
            assert_eq!(stream.acknowledged(), pending.len() as u64);
        }
        drop(stream);
        tokio::time::timeout(Duration::from_secs(2), async {
            while last.state() == AckState::Pending {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_ne!(last.state(), AckState::Pending);
        drop((pending, last, inbox, client));
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        drop(hub);
        assert_eq!(budget.used_bytes(), 0);
    });
}
