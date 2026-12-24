//! TC-015 stage 2 (TASK-050 S2, MS-013 §5.4, API §25.2): the network
//! output thread and its loss accounting, seen through a real subscriber.
//!
//! The copy ring (L1), the network thread's ring items (L2) and the
//! subscription copies (L3) are counted in `Health::network`; every stage's
//! identity holds in each snapshot. The thread wakes on the host's signal
//! after a turn that copied, not on its one-second fallback wait (K11).
#![cfg(all(feature = "remote", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::adapters::remote::{OverflowPolicy, RemoteError, ServerConfig, SubscriptionFilter};
use dot_logger::capture::Level;
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use dot_logger::logger::{
    Budget, Channel, ChannelOptions, Durability, Health, Logger, NetworkHealth, NetworkOutput,
    Retention, Shutdown, Writer, WriterQuota,
};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::query::QueryBudget;
use dot_logger_client::{
    Cancellation, ClientError, EpochMarkers, ReceiverConfig, RemoteClient, RemoteConfig,
    RemoteEvent, RemoteSubscription,
};
use std::path::PathBuf;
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
            "dot-logger-tc015-net-{}-{nanos}-{}",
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

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// A subscription to every channel; `next` retries after a local wait.
struct Subscriber {
    rt: tokio::runtime::Runtime,
    cancel: Cancellation,
    _client: RemoteClient,
    stream: RemoteSubscription,
}

impl Subscriber {
    fn connect(logger: &Logger, budget: &QueryBudget, record_bytes: usize) -> Self {
        Self::connect_with(logger, budget, record_bytes, 16)
    }
    fn connect_with(
        logger: &Logger,
        budget: &QueryBudget,
        record_bytes: usize,
        records: usize,
    ) -> Self {
        Self::connect_mode(logger, budget, record_bytes, records, EpochMarkers::Off).unwrap()
    }
    fn connect_mode(
        logger: &Logger,
        budget: &QueryBudget,
        record_bytes: usize,
        records: usize,
        markers: EpochMarkers,
    ) -> Result<Self, ClientError> {
        Self::connect_full(
            logger,
            budget,
            record_bytes,
            records,
            markers,
            OverflowPolicy::Gap,
        )
    }
    fn connect_full(
        logger: &Logger,
        budget: &QueryBudget,
        record_bytes: usize,
        records: usize,
        markers: EpochMarkers,
        overflow: OverflowPolicy,
    ) -> Result<Self, ClientError> {
        let address = logger.remote_addr().expect("remote declared");
        let rt = runtime();
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{address}"));
        // One RPC deadline for connect, subscribe and every `next` wait. Every
        // caller below retries on `TimedOut` under its own overall bound, none
        // reads it as "nothing arrived", so it is generous.
        config.timeout = Duration::from_secs(5);
        let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
        client.epoch_markers(markers);
        let stream = rt.block_on(client.subscribe(
            budget,
            SubscriptionFilter {
                channel: None,
                minimum_level: Level::Trace,
                originals: true,
                overflow,
            },
            ReceiverConfig {
                records,
                record_bytes,
                ttl: Duration::from_secs(10),
            },
            &cancel,
        ))?;
        Ok(Self {
            rt,
            cancel,
            _client: client,
            stream,
        })
    }

    /// The next event other than a local wait timeout, within five seconds.
    /// A record is handed off (accepted) and shown as `Record(payload)`.
    fn event(&mut self) -> String {
        let begun = Instant::now();
        loop {
            assert!(begun.elapsed() < Duration::from_secs(5), "no event");
            match self.rt.block_on(self.stream.next(&self.cancel)) {
                Err(ClientError::Remote(RemoteError::TimedOut)) => {}
                Ok(Some(RemoteEvent::Record(record))) => {
                    let mut payload = Vec::new();
                    self.rt
                        .block_on(self.stream.handoff(
                            record,
                            |_, bytes| {
                                payload = bytes.to_vec();
                                true
                            },
                            &self.cancel,
                        ))
                        .unwrap();
                    return format!("Record({payload:?})");
                }
                Ok(Some(RemoteEvent::Epoch {
                    epoch,
                    enabled,
                    boundary,
                    ..
                })) => return format!("Epoch({epoch}, {enabled}, {boundary:?})"),
                Ok(Some(RemoteEvent::Gap { first, last })) => {
                    return format!("Gap({first}, {last})");
                }
                Ok(Some(RemoteEvent::End {
                    reason,
                    server_cut,
                    server_unacked,
                    ack_unknown,
                    ..
                })) => {
                    return format!(
                        "End({reason:?}, {server_cut}, {server_unacked}, {ack_unknown})"
                    );
                }
                other => return format!("{:?}", other.map(|e| e.map(|_| "event"))),
            }
        }
    }

    /// Send the ACKs the client has batched.
    fn flush(&mut self) {
        self.rt.block_on(self.stream.flush(&self.cancel)).unwrap();
    }

    /// The next record as (channel, payload), `None` after a local wait.
    /// A Gap fails the test: these tests pace the writer so none occurs.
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

fn server() -> ServerConfig {
    ServerConfig {
        enabled: true,
        ..Default::default()
    }
}

/// One file output `f` and the network output `n`; channel `both` goes to
/// both, `net` only to the network (observer-only), `file` only to the file.
fn logger(temp: &Temp) -> Logger {
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output_named("f", &temp.0, Retention::ring(256 * MIB as u64))
        .network_output("n", NetworkOutput::new(server()))
        .channel_with::<[u8]>("both", ChannelOptions::new().outputs_named(&["f", "n"]))
        .channel_with::<[u8]>("net", ChannelOptions::new().outputs_named(&["n"]))
        .channel::<[u8]>("file")
        .writer("w")
        .start()
        .unwrap()
}

/// Poll `Health` until a fresh reading is `ok`, at most five seconds.
fn until(logger: &Logger, what: &str, ok: impl Fn(&NetworkHealth) -> bool) -> Health {
    let begun = Instant::now();
    loop {
        let health = logger.health();
        let network = health.network.as_ref().expect("network output declared");
        // The ring adds up with L1 in a fresh reading only.
        assert!(network.stale || network.ring.is_conserved(), "{network:?}");
        assert!(network.subscriptions.is_conserved(), "{network:?}");
        assert!(network.observed.is_conserved(), "{network:?}");
        if !network.stale && ok(network) {
            return health;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "{what}: {network:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Records on routes to the network output reach the subscriber, are
/// acknowledged, and each stage counts them once: L1 observed = copied,
/// L2 dispatched, L3 targeted = enqueued = sent = acked. Records routed only
/// to the file are not observed.
#[test]
fn a_subscriber_receives_the_network_routes_and_every_stage_conserves() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let budget = client_budget();
    let mut subscriber = Subscriber::connect(&logger, &budget, 64);
    let channels = ["both", "net", "file"].map(|t| logger.channel::<[u8]>(t).unwrap());
    let mut writer = logger.take_writer("w").unwrap();
    let mut expected = Vec::new();
    let mut received = Vec::new();
    let begun = Instant::now();
    for i in 0..20_u32 {
        for (index, channel) in channels.iter().enumerate() {
            let payload = [&i.to_le_bytes()[..], &[index as u8]].concat();
            send(&mut writer, *channel, &payload);
            if index != 2 {
                expected.push((index as u32 + 1, payload));
            }
        }
        while received.len() < expected.len() {
            assert!(begun.elapsed() < Duration::from_secs(20), "{received:?}");
            if let Some(record) = subscriber.next() {
                received.push(record);
            }
        }
    }
    assert_eq!(received, expected);
    subscriber.flush();
    let health = until(&logger, "every copy acknowledged", |n| {
        n.subscriptions.acked.records == 40
    });
    assert_eq!(
        health.durability,
        Durability::File {
            sync_every: Duration::from_millis(20)
        }
    );
    let n = health.network.unwrap();
    let bytes = 40 * 5;
    assert_eq!(
        (n.observed.observed.records, n.observed.copied.records),
        (40, 40)
    );
    assert_eq!(n.observed.observed.bytes, bytes);
    assert_eq!(n.ring.dispatched.records, 40);
    assert_eq!(n.ring.ring_pending.records, 0);
    let s = n.subscriptions;
    for (name, v) in [
        ("targeted", s.targeted),
        ("enqueued", s.enqueued),
        ("sent", s.sent),
    ] {
        assert_eq!((v.records, v.bytes), (40, bytes), "{name}");
    }
    assert_eq!(s.gap.records + s.cut.records + s.unacked.records, 0);
    assert_eq!(n.recent.len(), 1);
    assert!(!n.recent[0].ended && !n.failed && !n.stale);
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
    // The legacy tap's accounting is not the network output's.
    assert!(report.tap.is_none(), "{report:?}");
}

/// Without a subscription each observed original is `no_subscriber`; the
/// first item after a subscription joined is `dispatched` to it.
#[test]
fn records_without_a_subscriber_count_no_subscriber() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for _ in 0..5 {
        send(&mut writer, net, &[1; 3]);
    }
    until(&logger, "no subscriber", |n| {
        n.ring.no_subscriber.records == 5
    });
    let budget = client_budget();
    let mut subscriber = Subscriber::connect(&logger, &budget, 64);
    // The server admits the stream before the client sees its opening frame.
    until(&logger, "joined", |n| n.recent.len() == 1);
    send(&mut writer, net, &[2; 3]);
    let begun = Instant::now();
    while subscriber.next().is_none() {
        assert!(begun.elapsed() < Duration::from_secs(5));
    }
    let n = until(&logger, "dispatched", |n| n.ring.dispatched.records == 1)
        .network
        .unwrap();
    assert_eq!(n.subscriptions.targeted.records, 1);
    drop(writer);
    drop(subscriber);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// A subscriber that stops reading and goes away: its copies end as `cut`
/// (queued) or `unacked` (sent, never acknowledged), the stream is listed as
/// ended, and nothing is lost twice.
#[test]
fn a_subscriber_that_goes_away_ends_its_copies_as_cut_or_unacked() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let budget = client_budget();
    let subscriber = Subscriber::connect(&logger, &budget, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    for i in 0..6_u8 {
        send(&mut writer, net, &[i; 4]);
    }
    until(&logger, "queued", |n| n.subscriptions.enqueued.records == 6);
    drop(subscriber);
    let n = until(&logger, "ended", |n| {
        n.recent.first().is_some_and(|r| r.ended)
    })
    .network
    .unwrap();
    let s = n.subscriptions;
    assert_eq!(
        s.cut.records + s.unacked.records + s.acked.records,
        6,
        "{s:?}"
    );
    assert_eq!((s.in_queue.records, s.ack_pending.records), (0, 0));
    assert_eq!(n.recent[0].counts, s);
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// K11: the host wakes the network thread after a turn that copied. A record
/// logged while the thread is parked is taken and counted.
///
/// The wake itself is proven by what happened, not by time, in the crate's
/// `logger/tests.rs` test
/// `a_copied_record_wakes_the_network_thread_without_its_fallback_wait` (the
/// fallback wait is made endless there, so only a wake can deliver). This
/// test keeps the end-to-end round trip through the public API and bounds it
/// only for survival: each round's record must be taken, the whole test well
/// inside 10 s per round; how fast the wake was is not asserted.
#[test]
fn the_network_thread_wakes_on_a_copy_not_on_its_fallback_wait() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    // Park reference: the thread copies this record, then parks.
    send(&mut writer, net, &[1; 2]);
    until(&logger, "primed", |n| n.ring.no_subscriber.records == 1);
    for round in 1..=3_u64 {
        let round_begun = Instant::now();
        // The thread emptied the ring and parked (fallback: one second).
        std::thread::sleep(Duration::from_millis(150));
        let begun = Instant::now();
        send(&mut writer, net, &[1; 2]);
        until(&logger, "taken", |n| {
            n.ring.no_subscriber.records == round + 1
        });
        let waited = begun.elapsed();
        let total = round_begun.elapsed();
        assert!(
            total < Duration::from_secs(10),
            "round {round}: {total:?} from the sleep start"
        );
        assert!(
            waited < Duration::from_secs(10),
            "round {round}: {waited:?}"
        );
    }
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// MS-013 C5: a `remote()`-only logger has no network output and no
/// network accounting.
#[test]
fn a_remote_only_logger_has_no_network_health() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .remote(server())
        .channel::<[u8]>("file")
        .writer("w")
        .start()
        .unwrap();
    let health = logger.health();
    assert!(health.network.is_none());
    assert!(matches!(health.durability, Durability::File { .. }));
    // RV-266 file + legacy tap: Closed after the listener is joined, with
    // no network accounting (tap copies are outside it).
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("closes");
    };
    assert!(
        report.is_success() && report.network.is_none(),
        "{report:?}"
    );
    assert_eq!(report.is_lossless(), report.files_complete());
}

/// TASK-050 S2: small records flow through the network output on every CI
/// platform (EV-128 saw Windows sleep resolution limit small records). The
/// rate is printed for the EV; the bound only catches a stalled path.
#[test]
fn small_records_flow_through_the_network_output_on_every_platform() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let budget = client_budget();
    let mut subscriber = Subscriber::connect_with(&logger, &budget, 64, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let total = 2_048_u32; // 64 bursts of 32
    let mut received = 0_u32;
    let begun = Instant::now();
    let mut sent = 0_u32;
    while sent < total {
        // Bursts of 32 stay inside the 64-record subscription window once
        // the previous burst's ACKs are flushed.
        for _ in 0..32 {
            send(&mut writer, net, &sent.to_le_bytes());
            sent += 1;
        }
        while received < sent {
            assert!(
                begun.elapsed() < Duration::from_secs(60),
                "{received}/{sent}"
            );
            if let Some((_, payload)) = subscriber.next() {
                assert_eq!(payload, received.to_le_bytes());
                received += 1;
            }
        }
        // Return the window: the server holds sent copies until their ACK.
        subscriber.flush();
    }
    let elapsed = begun.elapsed();
    let rate = f64::from(total) / elapsed.as_secs_f64();
    println!(
        "network output small records: {total} in {elapsed:?} = {rate:.0} records/s ({})",
        std::env::consts::OS
    );
    assert!(rate > 100.0, "{rate:.0} records/s");
    subscriber.flush();
    let n = until(&logger, "acknowledged", |n| {
        n.subscriptions.acked.records == u64::from(total)
    })
    .network
    .unwrap();
    assert_eq!(n.subscriptions.gap.records, 0);
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// MS-013 K14 (feature `profiling`): every measuring point of the network
/// path runs for each record. Values are process-wide and other tests add
/// to them, so this checks lower bounds of differences and prints the
/// per-record breakdown of its own run.
#[cfg(feature = "profiling")]
#[test]
fn profiling_measures_every_point_of_the_network_path() {
    use dot_logger::profiling::{Counter, Section, count, timing};
    let temp = Temp::new();
    let logger = logger(&temp);
    let budget = client_budget();
    let mut subscriber = Subscriber::connect_with(&logger, &budget, 64, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let sections = Section::ALL.map(timing);
    let counters = Counter::ALL.map(count);
    let total = 256_u32;
    let mut received = 0_u32;
    let mut sent = 0_u32;
    let begun = Instant::now();
    while sent < total {
        for _ in 0..32 {
            send(&mut writer, net, &[7; 16]);
            sent += 1;
        }
        while received < sent {
            assert!(begun.elapsed() < Duration::from_secs(30));
            if subscriber.next().is_some() {
                received += 1;
            }
        }
        subscriber.flush();
    }
    until(&logger, "acknowledged", |n| {
        n.subscriptions.acked.records == u64::from(total)
    });
    let n = u64::from(total);
    for (section, before) in Section::ALL.iter().zip(sections) {
        let after = timing(*section);
        let runs = after.count - before.count;
        let ns = after.total_ns - before.total_ns;
        // Every record passes each section at least once, except the ACK
        // request and the per-RPC client stages, which settle a batch, and
        // the stages of raw slots and file batches, which this small-record,
        // network-only run never enters.
        let floor = match section {
            Section::ServerAck
            | Section::ClientAckQueue
            | Section::ClientAckRpc
            | Section::ClientAckReapLag
            | Section::ClientAckCycle => 1,
            Section::RawLoaned
            | Section::RawQueued
            | Section::RawInUse
            | Section::RawReturnPending
            | Section::TargetQueue
            | Section::BatchHold
            | Section::BatchWrite => 0,
            _ => n,
        };
        assert!(runs >= floor, "{section:?}: {runs} runs");
        println!(
            "K14 {section:?}: {runs} runs, {:.0} ns/record, max {} ns",
            ns as f64 / n as f64,
            after.max_ns
        );
    }
    for (counter, before) in Counter::ALL.iter().zip(counters) {
        let delta = count(*counter) - before;
        let floor = match counter {
            Counter::NetworkParks
            | Counter::HubLockContended
            | Counter::AcquireRefusedPool
            | Counter::AcquireRefusedOther
            | Counter::AcquireRefusedLoaned
            | Counter::AcquireRefusedQueued
            | Counter::AcquireRefusedInUse
            | Counter::AcquireRefusedReturnPending
            | Counter::RawRefusedQueue
            | Counter::RawRefusedCompletion
            | Counter::FileBatches
            | Counter::FileBatchRecords => 0,
            Counter::NetworkWakes | Counter::AckRequests | Counter::ClientAckRequests => 1,
            _ => n,
        };
        assert!(delta >= floor, "{counter:?}: {delta}");
        println!(
            "K14 {counter:?}: {delta} ({:.2}/record)",
            delta as f64 / n as f64
        );
    }
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// TASK-058: a default network output accepts the 128-record receive window
/// for 64 KiB records (8 MiB) and delivers a full-size record, whatever its
/// writer slots: the derived window is at least 128 records and
/// min(128 x the largest slot, 8 MiB). Before, it was the slots' sum capped at
/// 4 MiB, so both subscriptions were refused (`InvalidInput`): 128 raw slots
/// (8 MiB) hit the cap, 64 raw slots (68 records, 4 MiB) the slot sum.
#[test]
fn the_default_window_accepts_128_records_of_64_kib() {
    for raw_slots in [128, 64] {
        receive_128_records_of_64_kib(raw_slots);
    }
}

fn receive_128_records_of_64_kib(raw_slots: usize) {
    const RECORD: usize = 64 * 1024;
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(256 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(4, 256).with_raw(raw_slots, RECORD)),
        )
        .network_output("n", NetworkOutput::new(server()))
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap();
    let budget = client_budget();
    let mut subscriber = Subscriber::connect_mode(&logger, &budget, RECORD, 128, EpochMarkers::Off)
        .unwrap_or_else(|e| {
            panic!("{raw_slots} raw slots: 128 x 64 KiB must fit the default window: {e:?}")
        });
    until(&logger, "joined", |n| n.recent.len() == 1);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    // A full 64 KiB original through the raw path (the `Channel::metadata` way).
    let payload = vec![7_u8; RECORD];
    let metadata = net.metadata(writer.now_ns(), 0);
    let mut producer = writer.producer();
    let mut loan = producer
        .try_acquire(RECORD, dot_logger::capture::Importance::Normal)
        .unwrap();
    loan.payload_mut().copy_from_slice(&payload);
    assert!(matches!(
        producer.try_record_raw(metadata, loan),
        Ok(dot_logger::pool::RawRecordOutcome::Accepted(_))
    ));
    let begun = Instant::now();
    let received = loop {
        assert!(begun.elapsed() < Duration::from_secs(10), "no record");
        if let Some(record) = subscriber.next() {
            break record;
        }
    };
    assert_eq!(received, (1, payload), "{raw_slots} raw slots");
    subscriber.flush();
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("closes");
    };
    assert!(report.is_lossless(), "{raw_slots} raw slots: {report:?}");
}

/// TASK-058 S1b: the server admits subscriptions within the window
/// `NetworkOutput::window` sets — 16 records and 8 x 64 KiB here — and
/// refuses one over either value as `InvalidInput`, although the default
/// would admit 128 records and 8 MiB: 17 small records exceed only the
/// record count, 16 records of 64 KiB only the bytes.
#[test]
fn a_smaller_window_is_what_the_server_admits() {
    const RECORD: usize = 64 * 1024;
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(256 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(4, 256).with_raw(128, RECORD)),
        )
        .network_output("n", NetworkOutput::new(server()).window(16, 8 * RECORD))
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap();
    let budget = client_budget();
    for (record_bytes, records, what) in [(1024, 17, "records"), (RECORD, 16, "bytes")] {
        assert!(
            matches!(
                Subscriber::connect_mode(
                    &logger,
                    &budget,
                    record_bytes,
                    records,
                    EpochMarkers::Off
                ),
                Err(ClientError::Remote(RemoteError::InvalidInput))
            ),
            "{records} x {record_bytes} B must exceed the window's {what}"
        );
    }
    let subscriber = Subscriber::connect_mode(&logger, &budget, RECORD, 8, EpochMarkers::Off)
        .unwrap_or_else(|e| panic!("8 x 64 KiB fits the window: {e:?}"));
    until(&logger, "joined", |n| n.recent.len() == 1);
    drop(subscriber);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// A larger window needs both sides: the default refuses 256 records, and
/// `NetworkOutput::window` admits them.
#[test]
fn a_larger_window_admits_what_the_default_refuses() {
    const RECORD: usize = 4096;
    let ask = |network: NetworkOutput| {
        let logger = Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, RECORD)),
            )
            .network_output("n", network)
            .channel::<[u8]>("net")
            .writer("w")
            .start()
            .unwrap();
        let answer =
            Subscriber::connect_mode(&logger, &client_budget(), RECORD, 256, EpochMarkers::Off)
                .map(drop);
        let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
        answer
    };
    assert!(matches!(
        ask(NetworkOutput::new(server())),
        Err(ClientError::Remote(RemoteError::InvalidInput))
    ));
    ask(NetworkOutput::new(server()).window(256, 256 * RECORD)).unwrap();
}

fn network_only() -> Logger {
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .network_output("n", NetworkOutput::new(server()))
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap()
}

/// MS-013 §5.9 network-only mode: every copy is acknowledged before the
/// thread ends, so the report is final and lossless — the files side is
/// vacuous (`files_late = Some(false)`, no publication time).
#[test]
fn a_network_only_shutdown_with_every_copy_acknowledged_is_lossless() {
    let logger = network_only();
    let budget = client_budget();
    let mut subscriber = Subscriber::connect(&logger, &budget, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for i in 0..8_u8 {
        send(&mut writer, net, &[i; 4]);
    }
    let mut received = 0;
    let begun = Instant::now();
    while received < 8 {
        assert!(begun.elapsed() < Duration::from_secs(10));
        if subscriber.next().is_some() {
            received += 1;
        }
    }
    subscriber.flush();
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(5)).unwrap() else {
        panic!("closes");
    };
    assert_eq!(report.files_late, Some(false));
    assert!(report.files_closed_at.is_none());
    assert!(
        report.files_settled() && report.files_complete(),
        "{report:?}"
    );
    let network = report.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed, "{network:?}");
    let s = network.counts.subscriptions;
    assert_eq!(
        (s.acked.records, s.cut.records, s.unacked.records),
        (8, 0, 0)
    );
    assert_eq!(report.network_loss().unwrap().records, 0, "{report:?}");
    assert!(report.is_lossless(), "{report:?}");
}

/// RV-263: a subscriber that holds its copies without acknowledging them
/// keeps the network side open until the deadline. The deadline report is
/// Incomplete; the host then cancels the ACK wait and settles, so the final
/// report counts them as cut or unacked and is not lossless.
#[test]
fn a_silent_subscriber_is_settled_at_the_deadline() {
    let logger = network_only();
    let budget = client_budget();
    let subscriber = Subscriber::connect(&logger, &budget, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    for i in 0..6_u8 {
        send(&mut writer, net, &[i; 4]);
    }
    until(&logger, "queued", |n| n.subscriptions.enqueued.records == 6);
    drop(writer);
    let begun = Instant::now();
    let first = logger.shutdown(Duration::from_millis(300)).unwrap();
    let Shutdown::Incomplete { report, pending } = first else {
        panic!("the ACK wait outlasts the deadline: {first:?}");
    };
    assert!(begun.elapsed() >= Duration::from_millis(300));
    // The files side is vacuous and settled already.
    assert!(report.files_settled() && report.files_complete());
    let Ok(Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("settled after the deadline, the shutdown closes");
    };
    let network = last.network.as_ref().unwrap();
    assert!(network.finalized && network.reclaimed, "{network:?}");
    let s = network.counts.subscriptions;
    assert_eq!(s.cut.records + s.unacked.records, 6, "{s:?}");
    assert_eq!((s.in_queue.records, s.ack_pending.records), (0, 0));
    assert!(s.is_conserved());
    assert!(!last.is_lossless());
    assert!(last.is_success(), "the files side still succeeded");
    drop(subscriber);
}

/// RV-266 file + legacy tap: a client that keeps its connection open holds
/// the listener's stop for up to its two-second grace. The deadline report
/// is Incomplete with the files already settled; Closed follows once the
/// listener thread is joined.
#[test]
fn a_lingering_tap_client_delays_closed_but_not_the_file_verdict() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .remote(server())
        .channel::<[u8]>("file")
        .writer("w")
        .start()
        .unwrap();
    let budget = client_budget();
    // Connected, never polled again: the connection stays open.
    let subscriber = Subscriber::connect(&logger, &budget, 64);
    // One second: the file IO thread publishes well inside it on a slow
    // runner, and the listener still outlasts it (its stop grace is two).
    let first = logger.shutdown(Duration::from_secs(1)).unwrap();
    let Shutdown::Incomplete { report, pending } = first else {
        panic!("the listener outlasts the deadline: {first:?}");
    };
    assert!(
        report.files_settled() && report.files_complete(),
        "{report:?}"
    );
    let Ok(Shutdown::Closed(last)) = pending.wait(Duration::from_secs(10)) else {
        panic!("closes after the listener's grace");
    };
    assert!(last.is_success() && last.network.is_none(), "{last:?}");
    drop(subscriber);
}

/// TASK-052 S1 (API §25.4, REV-092 RV-345): `output_state` counts active
/// subscriptions as one published value — 1 after a join, 0 after the
/// subscriber leaves — and the switch decides what a subscriber receives:
/// records logged while off never arrive, the first one after switching on
/// is at least the receipt's boundary.
#[test]
fn the_switch_gates_a_real_subscriber_and_counts_it() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let budget = client_budget();
    let state = |logger: &Logger| logger.output_state("n").unwrap();
    assert_eq!(state(&logger).subscribers, 0);
    let mut subscriber = Subscriber::connect(&logger, &budget, 64);
    until(&logger, "joined", |n| n.recent.len() == 1);
    assert_eq!(state(&logger).subscribers, 1);

    let off = logger
        .set_output_enabled("n", false, Duration::from_secs(5), &mut [])
        .unwrap();
    assert_eq!((off.epoch, off.changed), (1, true));
    for i in 0..3_u8 {
        send(&mut writer, net, &[i; 4]);
    }
    until(&logger, "off", |n| n.observed.switched_off.records == 3);
    let mut boundary = vec![0; state(&logger).producers];
    let on = logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut boundary)
        .unwrap();
    let after = match writer.try_log(net, &[9_u8; 4][..]) {
        Ok(dot_logger::logger::Logged::Accepted(receipt)) => receipt,
        other => panic!("{other:?}"),
    };
    assert_eq!(on.epoch, 2);
    assert!(after.accepted_seq >= boundary[after.producer_id as usize]);
    let begun = Instant::now();
    let first = loop {
        if let Some(record) = subscriber.next() {
            break record;
        }
        assert!(begun.elapsed() < Duration::from_secs(5), "nothing arrived");
    };
    assert_eq!(
        first.1,
        vec![9_u8; 4],
        "records logged while off never arrive"
    );
    subscriber.flush();

    drop(subscriber);
    until(&logger, "left", |n| {
        n.recent.first().is_some_and(|r| r.ended)
    });
    // `ended` and the published count are two reads of the server's state;
    // wait for the count rather than assume the order.
    let left = Instant::now();
    while state(&logger).subscribers != 0 {
        assert!(
            left.elapsed() < Duration::from_secs(10),
            "{:?}",
            state(&logger)
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(10)).unwrap();
}

/// TASK-052 S4 (MS-013 §5.6): a Preferred marker subscription on a network
/// output. The first event is the initial marker; each switch arrives as a
/// marker with the receipt's boundary, between the records before and after
/// it; records logged while off never arrive; shutdown ends the stream with
/// End{Shutdown, 0, 0} and nothing unknown, then `next` is `Ok(None)`.
#[test]
fn a_marker_subscription_sees_switches_in_place_and_ends_with_end() {
    let logger = network_only();
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let budget = client_budget();
    let mut subscriber =
        Subscriber::connect_mode(&logger, &budget, 64, 16, EpochMarkers::Preferred).unwrap();
    assert!(subscriber.stream.has_epoch_markers());
    until(&logger, "joined", |n| n.recent.len() == 1);
    let producers = logger.output_state("n").unwrap().producers;
    let initial = subscriber.event();
    assert!(initial.starts_with("Epoch(0, true, "), "{initial}");

    send(&mut writer, net, &[1; 4]);
    assert_eq!(subscriber.event(), "Record([1, 1, 1, 1])");
    let mut off = vec![0; producers];
    logger
        .set_output_enabled("n", false, Duration::from_secs(5), &mut off)
        .unwrap();
    send(&mut writer, net, &[2; 4]);
    until(&logger, "off", |n| n.observed.switched_off.records == 1);
    // The stream has one control place: the OFF marker must reach the
    // subscriber before the next change, or the stream ends with
    // `MarkerOverflow` (API §25.4) — a slow runner showed exactly that
    // when the ON came right after the OFF (TASK-057 verification).
    assert_eq!(subscriber.event(), format!("Epoch(1, false, {off:?})"));
    let mut on = vec![0; producers];
    logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut on)
        .unwrap();
    send(&mut writer, net, &[3; 4]);
    assert_eq!(subscriber.event(), format!("Epoch(2, true, {on:?})"));
    assert_eq!(subscriber.event(), "Record([3, 3, 3, 3])");
    subscriber
        .rt
        .block_on(subscriber.stream.flush(&subscriber.cancel))
        .unwrap();
    drop(writer);

    let closing = std::thread::spawn(move || logger.shutdown(Duration::from_secs(5)));
    assert_eq!(subscriber.event(), "End(Shutdown, 0, 0, 0)");
    assert!(matches!(
        subscriber
            .rt
            .block_on(subscriber.stream.next(&subscriber.cancel)),
        Ok(None)
    ));
    assert_eq!(subscriber.stream.acknowledged(), 2);
    let Ok(Shutdown::Closed(report)) = closing.join().unwrap() else {
        panic!("closes");
    };
    assert!(report.is_lossless(), "{report:?}");
}

/// TASK-052 S4 (MS-013 §5.6 RV-254·264): the server ends a Required marker
/// subscription whose ACK window overflowed under the Disconnect policy. The
/// held record's ACK is then refused (Gone): handoff or flush reports
/// AcknowledgementUnknown, the stream stays open, and the client still reads
/// the overflow Gap and End{Limit} with the record counted unknown on both
/// sides.
#[test]
fn a_refused_ack_after_the_server_ended_the_subscription_still_reads_end() {
    let logger = network_only();
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let budget = client_budget();
    let mut subscriber = Subscriber::connect_full(
        &logger,
        &budget,
        64,
        1,
        EpochMarkers::Required,
        OverflowPolicy::Disconnect,
    )
    .unwrap();
    until(&logger, "joined", |n| n.recent.len() == 1);
    assert!(subscriber.event().starts_with("Epoch(0, true, "));
    send(&mut writer, net, &[1; 4]);
    let record = loop {
        match subscriber
            .rt
            .block_on(subscriber.stream.next(&subscriber.cancel))
        {
            Ok(Some(RemoteEvent::Record(record))) => break record,
            Err(ClientError::Remote(RemoteError::TimedOut)) => {}
            _ => panic!("record expected"),
        }
    };
    // The window of one holds the unacknowledged record: the next overflows.
    send(&mut writer, net, &[2; 4]);
    until(&logger, "ended", |n| {
        n.recent.first().is_some_and(|r| r.ended)
    });
    let Subscriber {
        rt, stream, cancel, ..
    } = &mut subscriber;
    let handed = rt.block_on(stream.handoff(record, |_, _| true, cancel));
    let flushed = rt.block_on(stream.flush(cancel));
    assert!(
        [handed, flushed].contains(&Err(ClientError::AcknowledgementUnknown)),
        "{handed:?} {flushed:?}"
    );
    assert_eq!(subscriber.event(), "Gap(2, 2)");
    assert_eq!(subscriber.event(), "End(Limit, 0, 1, 1)");
    assert_eq!(subscriber.stream.acknowledged(), 0);
    drop(writer);
    let _ = logger.shutdown(Duration::from_secs(5)).unwrap();
}

/// TASK-052 S4 (API §25.4 S3): on a logger with only the legacy `remote()`
/// tap (no switch), Required fails with Unsupported and Preferred falls back
/// to a plain subscription.
#[test]
fn the_legacy_tap_refuses_required_and_downgrades_preferred() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .remote(server())
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap();
    let budget = client_budget();
    assert!(matches!(
        Subscriber::connect_mode(&logger, &budget, 64, 16, EpochMarkers::Required),
        Err(ClientError::Remote(RemoteError::Unsupported))
    ));
    let preferred =
        Subscriber::connect_mode(&logger, &budget, 64, 16, EpochMarkers::Preferred).unwrap();
    assert!(!preferred.stream.has_epoch_markers());
    drop(preferred);
    let _ = logger.shutdown(Duration::from_secs(5)).unwrap();
}
