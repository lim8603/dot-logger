//! TC-015 stage 4 wire compatibility (TASK-052 S5, MS-013 §6 wire 행, K9):
//! the v0.1.1 release against this version, both ways, in every marker mode.
//!
//! The v0.1.1 side speaks that release's own protobuf types:
//! `wire_v0_1_1/wire.rs` is `crates/dot-logger-client/src/wire.rs` at tag
//! v0.1.1, byte for byte (`git show v0.1.1:crates/dot-logger-client/src/wire.rs
//! | cmp - crates/dot-logger-client/tests/wire_v0_1_1/wire.rs`). Never edit it.
//!
//! | client | server | marker modes | test |
//! |---|---|---|---|
//! | v0.1.1 | this, network output (switch) | none to ask (no field) | `a_v0_1_1_client_on_a_switch_output_reads_only_v0_1_1_frames` |
//! | v0.1.1 | this, network output, window overflow, Gap | none to ask | `a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows` |
//! | v0.1.1 | this, network output, window overflow, Disconnect | none to ask | `a_v0_1_1_client_on_a_switch_output_is_ended_when_its_window_overflows` |
//! | v0.1.1 | this, legacy tap `remote()` | none to ask | `a_v0_1_1_client_on_the_legacy_tap_reads_only_v0_1_1_frames` |
//! | this | v0.1.1 (stand-in on v0.1.1 types) | Off, Preferred, Required | `this_client_on_a_v0_1_1_server_in_each_marker_mode` |
//! | this | this (switch, legacy tap) | Off, Preferred, Required | `tc_015_network.rs` (S4), `marker_wire_tests.rs` (S3) |
//!
//! A v0.1.1 client must get no field it does not know: every frame it reads
//! decodes with the v0.1.1 types and encodes back to the same bytes, so no
//! marker, heartbeat or End field (16-18) and no kind 3-5 reaches it. The
//! v0.1.1 server is a stand-in that answers as v0.1.1's server did (its
//! handshake, chunk and ACK reply code, copied below): it ignores the new
//! request field, as protobuf does for an unknown field.
#![cfg(all(feature = "remote", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[allow(dead_code, unreachable_pub)]
#[path = "wire_v0_1_1/wire.rs"]
mod v0_1_1;

use dot_logger::adapters::remote::{
    Chunk, OverflowPolicy, PROTOCOL_MAJOR, RemoteError, ServerConfig, SubscriptionFilter,
};
use dot_logger::capture::{CaptureReceipt, CapturedRecord, Importance, Level, RecordMetadata};
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use dot_logger::logger::{
    Budget, Channel, Logger, NetworkHealth, NetworkOutput, Retention, Shutdown, Writer, WriterQuota,
};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::query::QueryBudget;
use dot_logger_client::{
    Cancellation, ClientError, EpochMarkers, ReceiverConfig, RemoteClient, RemoteConfig,
    RemoteEvent,
};
use prost::Message;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tonic::codec::{Codec, DecodeBuf, Decoder, ProstCodec};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::codegen::{BoxFuture, BoxStream, Context, Poll, Service, http};
use tonic::transport::Endpoint;
use tonic::{Code, Request, Response, Status};

/// The records window v0.1.1's request asks for; its byte window is
/// `WINDOW * 64`, which 4-byte records never reach.
const WINDOW: u64 = 16;
const MIB: usize = 1024 * 1024;
const SUBSCRIBE: &str = "/dot_logger.remote.v1.Logger/Subscribe";
const ACK: &str = "/dot_logger.remote.v1.Logger/Ack";

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dot-logger-tc015-compat-{}-{nanos}-{}",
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

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn server() -> ServerConfig {
    ServerConfig {
        enabled: true,
        ..Default::default()
    }
}

fn budget() -> Budget {
    Budget::new()
        .memory_bytes(64 * MIB)
        .drop_deadline(Duration::from_secs(3))
        .writer_quota(WriterQuota::small(64, 64))
}

fn send(writer: &mut Writer, channel: Channel<[u8]>, payload: &[u8]) {
    while let Err(error) = writer.try_log(channel, payload) {
        assert!(error.is_capacity(), "{error:?}");
        std::thread::yield_now();
    }
}

/// Poll the network output's health until `ok`, at most five seconds.
fn until(logger: &Logger, what: &str, ok: impl Fn(&NetworkHealth) -> bool) {
    let begun = Instant::now();
    loop {
        let health = logger.health();
        let network = health.network.as_ref().expect("network output declared");
        if ok(network) {
            return;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "{what}: {network:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

// ---------------------------------------------------------------------------
// The v0.1.1 client: its request and ACK types, its frames read as raw bytes.

/// Subscribe with v0.1.1's request; frames come back as raw bytes so each
/// can be checked against the v0.1.1 type (see [`OldClient::next`]).
struct RawFrames;
impl Codec for RawFrames {
    type Encode = v0_1_1::SubscribeRequest;
    type Decode = Vec<u8>;
    type Encoder = <ProstCodec<v0_1_1::SubscribeRequest, v0_1_1::Frame> as Codec>::Encoder;
    type Decoder = RawDecoder;
    fn encoder(&mut self) -> Self::Encoder {
        ProstCodec::<v0_1_1::SubscribeRequest, v0_1_1::Frame>::default().encoder()
    }
    fn decoder(&mut self) -> Self::Decoder {
        RawDecoder
    }
}
struct RawDecoder;
impl Decoder for RawDecoder {
    type Item = Vec<u8>;
    type Error = Status;
    fn decode(&mut self, buf: &mut DecodeBuf<'_>) -> Result<Option<Vec<u8>>, Status> {
        use prost::bytes::Buf;
        Ok(Some(buf.copy_to_bytes(buf.remaining()).to_vec()))
    }
}

struct OldClient {
    grpc: tonic::client::Grpc<tonic::transport::Channel>,
    frames: tonic::Streaming<Vec<u8>>,
}
impl OldClient {
    /// What a v0.1.1 `RemoteClient::subscribe` sends: no `epoch_markers`
    /// field exists for it to set.
    async fn subscribe(address: std::net::SocketAddr) -> Self {
        Self::subscribe_with(address, false).await
    }
    /// [`subscribe`](Self::subscribe) with v0.1.1's `disconnect` flag: its
    /// overflow policy (`false`: Gap, `true`: Disconnect).
    async fn subscribe_with(address: std::net::SocketAddr, disconnect: bool) -> Self {
        let channel = Endpoint::from_shared(format!("http://{address}"))
            .unwrap()
            .connect()
            .await
            .unwrap();
        let mut grpc = tonic::client::Grpc::new(channel);
        grpc.ready().await.unwrap();
        let frames = grpc
            .server_streaming(
                Request::new(v0_1_1::SubscribeRequest {
                    major: PROTOCOL_MAJOR,
                    channel: None,
                    minimum_level: Level::Trace as u32,
                    originals: true,
                    disconnect,
                    records: WINDOW as u32,
                    bytes: WINDOW * 64,
                    age_ms: 10_000,
                }),
                PathAndQuery::from_static(SUBSCRIBE),
                RawFrames,
            )
            .await
            .unwrap()
            .into_inner();
        Self { grpc, frames }
    }
    /// The next frame within ten seconds. v0.1.1 knows all of it: it decodes
    /// with the v0.1.1 type and encodes back to the very same bytes (an
    /// unknown field would be dropped and the bytes would differ), and its
    /// kind is one v0.1.1 reads (handshake, chunk, gap).
    async fn next(&mut self) -> Result<Option<v0_1_1::Frame>, Status> {
        let bytes = tokio::time::timeout(Duration::from_secs(10), self.frames.message())
            .await
            .expect("a frame or the end in time")?;
        Ok(bytes.map(|bytes| {
            let frame = v0_1_1::Frame::decode(&bytes[..]).unwrap();
            assert_eq!(
                frame.encode_to_vec(),
                bytes,
                "a field v0.1.1 does not know: {frame:?}"
            );
            assert!(frame.kind <= 2, "a kind v0.1.1 does not know: {frame:?}");
            frame
        }))
    }
    /// v0.1.1's single-item ACK of one whole chunk.
    async fn ack(&mut self, chunk: &v0_1_1::Frame) {
        let record = chunk.record.as_ref().unwrap();
        self.grpc.ready().await.unwrap();
        let reply: v0_1_1::Reply = self
            .grpc
            .unary(
                Request::new(v0_1_1::AckRequest {
                    major: PROTOCOL_MAJOR,
                    subscription: chunk.subscription,
                    transfer: chunk.transfer,
                    generation: chunk.generation,
                    session: record.session.clone(),
                    producer: record.producer,
                    sequence: record.sequence,
                    items: Vec::new(),
                }),
                PathAndQuery::from_static(ACK),
                ProstCodec::default(),
            )
            .await
            .unwrap()
            .into_inner();
        assert_eq!(reply.major, PROTOCOL_MAJOR);
    }
}

/// The payload of a whole chunk.
fn whole(frame: &v0_1_1::Frame) -> &[u8] {
    assert_eq!(frame.kind, 1, "{frame:?}");
    assert_eq!((frame.offset, frame.total), (0, frame.data.len() as u64));
    &frame.data
}

/// MS-013 §6 wire 행 (v0.1.1 client × this server, switch output): records
/// logged while the switch is off never arrive, and the switches themselves
/// send the v0.1.1 client nothing — no marker, heartbeat or End, no field it
/// does not know. Its ACKs settle the copies, and shutdown ends its stream
/// with the error status v0.1.1 knows (the same as the legacy tap's below),
/// not an End frame.
#[test]
fn a_v0_1_1_client_on_a_switch_output_reads_only_v0_1_1_frames() {
    let logger = Logger::builder()
        .budget(budget())
        .network_output("n", NetworkOutput::new(server()))
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap();
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let rt = runtime();
    let mut old = rt.block_on(OldClient::subscribe(logger.remote_addr().unwrap()));
    let handshake = rt.block_on(old.next()).unwrap().unwrap();
    assert_eq!((handshake.major, handshake.kind), (PROTOCOL_MAJOR, 0));
    until(&logger, "joined", |n| n.recent.len() == 1);

    let mut boundary = vec![0; logger.output_state("n").unwrap().producers];
    send(&mut writer, net, &[1; 4]);
    logger
        .set_output_enabled("n", false, Duration::from_secs(5), &mut boundary)
        .unwrap();
    send(&mut writer, net, &[2; 4]);
    until(&logger, "off", |n| n.observed.switched_off.records == 1);
    logger
        .set_output_enabled("n", true, Duration::from_secs(5), &mut boundary)
        .unwrap();
    send(&mut writer, net, &[3; 4]);
    for expected in [[1_u8; 4], [3; 4]] {
        let chunk = rt.block_on(old.next()).unwrap().unwrap();
        assert_eq!(whole(&chunk), expected);
        rt.block_on(old.ack(&chunk));
    }
    until(&logger, "acknowledged", |n| {
        n.subscriptions.acked.records == 2
    });
    drop(writer);

    let closing = std::thread::spawn(move || logger.shutdown(Duration::from_secs(5)));
    let end = rt.block_on(old.next());
    assert_eq!(
        end.as_ref().map_err(Status::code).err(),
        Some(V0_1_1_ENDING),
        "{end:?}"
    );
    let Ok(Shutdown::Closed(report)) = closing.join().unwrap() else {
        panic!("closes");
    };
    assert!(report.is_lossless(), "{report:?}");
}

/// How a v0.1.1 client sees its subscription end when the logger shuts
/// down: the stream's error status (v0.1.1's `RemoteError::Gone`).
const V0_1_1_ENDING: Code = Code::NotFound;

/// MS-013 §6 wire 행 (v0.1.1 client × this server, legacy tap): the tap's
/// frames are v0.1.1's whole, and its stream ends as v0.1.1's did.
#[test]
fn a_v0_1_1_client_on_the_legacy_tap_reads_only_v0_1_1_frames() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .budget(budget().sync_every(Duration::from_millis(20)))
        .file_output(&temp.0, Retention::ring(256 * MIB as u64))
        .remote(server())
        .channel::<[u8]>("net")
        .writer("w")
        .start()
        .unwrap();
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let rt = runtime();
    let mut old = rt.block_on(OldClient::subscribe(logger.remote_addr().unwrap()));
    let handshake = rt.block_on(old.next()).unwrap().unwrap();
    assert_eq!((handshake.major, handshake.kind), (PROTOCOL_MAJOR, 0));
    // The tap has no health to poll; retry until the subscription sees one,
    // at most five seconds (REV-097 RV-389).
    let begun = Instant::now();
    let chunk = loop {
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "the tap delivered no record"
        );
        send(&mut writer, net, &[1; 4]);
        let waited = rt
            .block_on(async { tokio::time::timeout(Duration::from_millis(100), old.next()).await });
        if let Ok(frame) = waited {
            break frame.unwrap().unwrap();
        }
    };
    assert_eq!(whole(&chunk), [1; 4]);
    rt.block_on(old.ack(&chunk));
    drop(writer);

    let closing = std::thread::spawn(move || logger.shutdown(Duration::from_secs(5)));
    // Records sent before the first arrived may follow; then the ending.
    let end = loop {
        match rt.block_on(old.next()) {
            Ok(Some(frame)) => assert_eq!(whole(&frame), [1; 4]),
            end => break end,
        }
    };
    assert_eq!(
        end.as_ref().map_err(Status::code).err(),
        Some(V0_1_1_ENDING),
        "{end:?}"
    );
    assert!(matches!(closing.join().unwrap(), Ok(Shutdown::Closed(_))));
}

/// A switch output with a v0.1.1 client that has joined and read its
/// handshake: `old` has `disconnect` as its overflow policy.
struct Overflowing {
    logger: Logger,
    net: Channel<[u8]>,
    writer: Writer,
    rt: tokio::runtime::Runtime,
    old: OldClient,
}
impl Overflowing {
    fn start(disconnect: bool) -> Self {
        let logger = Logger::builder()
            .budget(budget())
            .network_output("n", NetworkOutput::new(server()))
            .channel::<[u8]>("net")
            .writer("w")
            .start()
            .unwrap();
        let net = logger.channel::<[u8]>("net").unwrap();
        let writer = logger.take_writer("w").unwrap();
        let rt = runtime();
        let mut old = rt.block_on(OldClient::subscribe_with(
            logger.remote_addr().unwrap(),
            disconnect,
        ));
        let handshake = rt.block_on(old.next()).unwrap().unwrap();
        assert_eq!((handshake.major, handshake.kind), (PROTOCOL_MAJOR, 0));
        until(&logger, "joined", |n| n.recent.len() == 1);
        Self {
            logger,
            net,
            writer,
            rt,
            old,
        }
    }
    /// Log `count` records of `[first; 4]`, `[first + 1; 4]`, ...; the old
    /// client reads and acknowledges nothing meanwhile.
    fn log(&mut self, first: u8, count: u64) {
        for i in 0..count {
            send(&mut self.writer, self.net, &[first + i as u8; 4]);
        }
    }
}

/// MS-013 §6 wire 행 (v0.1.1 client × this server, switch output, overflow
/// policy Gap — REV-097 follow-up). The client acknowledges nothing, so its
/// window of `WINDOW` records fills; the three records logged after that
/// overflow it. The overflow is judged by the output's own counters (`gap`
/// reaches 3), never by a delay. The client then reads the `WINDOW` records,
/// one Gap frame (kind 2) that names exactly the three missing transfers,
/// and — once it acknowledges and frees the window — the next record. Every
/// frame is v0.1.1's own (no field 16-18, no kind 3-5, see `OldClient::next`).
#[test]
fn a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows() {
    let mut t = Overflowing::start(false);
    t.log(1, WINDOW + 3);
    until(&t.logger, "overflowed", |n| {
        n.subscriptions.gap.records == 3
    });

    let mut chunks = Vec::new();
    for i in 0..WINDOW {
        let chunk = t.rt.block_on(t.old.next()).unwrap().unwrap();
        assert_eq!(whole(&chunk), [1 + i as u8; 4]);
        chunks.push(chunk);
    }
    // The three missing records may come as one Gap frame or as several
    // back to back: the server's stream takes the pending range whenever it
    // runs, so an offer after that take starts a new range (REV-101 RV-406).
    // Together they must cover exactly the three, in order, with no hole.
    let mut next_missing = chunks[0].transfer + WINDOW;
    let mut missing = 0;
    let mut gap_last = 0;
    while missing < 3 {
        let gap = t.rt.block_on(t.old.next()).unwrap().unwrap();
        assert_eq!(gap.kind, 2, "{gap:?}");
        assert_eq!(gap.subscription, chunks[0].subscription);
        assert_eq!(gap.gap_reason, 1, "{gap:?}");
        assert_eq!(gap.gap_first, next_missing, "contiguous {gap:?}");
        assert!(gap.gap_last >= gap.gap_first, "{gap:?}");
        missing += gap.gap_last - gap.gap_first + 1;
        next_missing = gap.gap_last + 1;
        gap_last = gap.gap_last;
    }
    assert_eq!(missing, 3, "missing count");

    // The window is full until the client acknowledges, so only now can a
    // later record get in.
    for chunk in &chunks {
        t.rt.block_on(t.old.ack(chunk));
    }
    until(&t.logger, "acknowledged", |n| {
        n.subscriptions.acked.records == WINDOW
    });
    t.log(100, 1);
    let later = t.rt.block_on(t.old.next()).unwrap().unwrap();
    assert_eq!(whole(&later), [100; 4]);
    assert_eq!(later.transfer, gap_last + 1, "{later:?}");
    t.rt.block_on(t.old.ack(&later));
    until(&t.logger, "later acknowledged", |n| {
        n.subscriptions.acked.records == WINDOW + 1
    });
    let health = t.logger.health();
    let network = health.network.as_ref().unwrap();
    assert!(network.subscriptions.is_conserved(), "{network:?}");
    assert_eq!(network.subscriptions.gap.records, 3, "{network:?}");

    let Overflowing {
        logger,
        writer,
        rt,
        mut old,
        ..
    } = t;
    drop(writer);
    let closing = std::thread::spawn(move || logger.shutdown(Duration::from_secs(5)));
    let end = rt.block_on(old.next());
    assert_eq!(
        end.as_ref().map_err(Status::code).err(),
        Some(V0_1_1_ENDING),
        "{end:?}"
    );
    assert!(matches!(closing.join().unwrap(), Ok(Shutdown::Closed(_))));
}

/// MS-013 §6 wire 행 (v0.1.1 client × this server, switch output, overflow
/// policy Disconnect — REV-097 follow-up). The overflow (the record after
/// the full window, seen as `gap` 1 and the subscription `ended` in the
/// output's counters) ends the stream with the status v0.1.1's server gave
/// then (`Gone`, [`V0_1_1_ENDING`]), as the plain stream's end: no Gap frame
/// and no frame v0.1.1 does not know. Records the server had already handed
/// to the connection may arrive first — in order, whole, and never more
/// than the window — the queued rest is cut.
#[test]
fn a_v0_1_1_client_on_a_switch_output_is_ended_when_its_window_overflows() {
    let mut t = Overflowing::start(true);
    t.log(1, WINDOW + 1);
    until(&t.logger, "overflowed", |n| {
        n.subscriptions.gap.records == 1 && n.recent.first().is_some_and(|r| r.ended)
    });

    let mut received = 0_u8;
    let end = loop {
        match t.rt.block_on(t.old.next()) {
            Ok(Some(frame)) => {
                received += 1;
                assert_eq!(whole(&frame), [received; 4], "{frame:?}");
            }
            end => break end,
        }
    };
    assert!(u64::from(received) <= WINDOW, "{received}");
    assert_eq!(
        end.as_ref().map_err(Status::code).err(),
        Some(V0_1_1_ENDING),
        "{end:?}"
    );
    let health = t.logger.health();
    let network = health.network.as_ref().unwrap();
    let counts = &network.subscriptions;
    assert!(counts.is_conserved(), "{network:?}");
    // Every record before the overflow was either sent or cut, none lost
    // silently; the overflowing one is the gap.
    assert_eq!(
        counts.sent.records + counts.cut.records,
        WINDOW,
        "{network:?}"
    );
    assert!(counts.sent.records >= u64::from(received), "{network:?}");

    let Overflowing { logger, writer, .. } = t;
    drop(writer);
    assert!(matches!(
        logger.shutdown(Duration::from_secs(5)),
        Ok(Shutdown::Closed(_))
    ));
}

// ---------------------------------------------------------------------------
// The v0.1.1 server: a stand-in on v0.1.1's types that answers as v0.1.1's
// server did.

/// v0.1.1's `wire::record` (`crates/dot-logger/src/adapters/remote/wire.rs`
/// at tag v0.1.1).
fn v0_1_1_record(r: CapturedRecord) -> v0_1_1::Record {
    v0_1_1::Record {
        session: r.receipt.session_id.to_le_bytes().to_vec(),
        producer: r.receipt.producer_id,
        sequence: r.receipt.accepted_seq,
        channel: r.metadata.channel_id,
        schema: r.metadata.schema_id.to_le_bytes().to_vec(),
        schema_version: r.metadata.schema_version,
        revision: r.revision,
        mono: r.metadata.mono_ns,
        real: r.metadata.real_ns,
        source: r.metadata.source_time.map(|s| v0_1_1::Source {
            ticks: s.ticks,
            clock_domain: s.clock_domain,
        }),
        level: r.metadata.level as u32,
        importance: u32::from(r.metadata.importance == Some(Importance::Important)),
        payload_length: r.payload_len as u64,
    }
}
/// v0.1.1's `wire::Frame::chunk` (same file and tag).
fn v0_1_1_chunk(c: Chunk) -> v0_1_1::Frame {
    v0_1_1::Frame {
        major: PROTOCOL_MAJOR,
        subscription: c.subscription,
        transfer: c.transfer,
        generation: c.generation,
        record: Some(v0_1_1_record(c.record)),
        total: c.total,
        offset: c.offset,
        checksum: c.checksum,
        data: c.data,
        original: c.original,
        late: c.late,
        gap_first: 0,
        gap_last: 0,
        kind: 1,
        gap_reason: 0,
    }
}

const SUBSCRIPTION: u64 = 7;

fn record(seq: u64) -> CapturedRecord {
    CapturedRecord {
        receipt: CaptureReceipt {
            session_id: 42,
            producer_id: 0,
            accepted_seq: seq,
        },
        metadata: RecordMetadata {
            channel_id: 0,
            schema_id: 99,
            schema_version: 1,
            mono_ns: seq,
            real_ns: seq as i64,
            source_time: None,
            level: Level::Info,
            importance: Some(Importance::Normal),
        },
        revision: 1,
        payload_len: 4,
    }
}

/// What the stand-in saw: subscriptions and acknowledged sequences.
#[derive(Default)]
struct Seen {
    subscriptions: usize,
    acked: Vec<u64>,
}

#[derive(Clone)]
struct OldServer(Arc<Mutex<Seen>>);
struct OldSubscribe(OldServer);
struct OldAck(OldServer);
impl Service<http::Request<tonic::body::Body>> for OldServer {
    type Response = http::Response<tonic::body::Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;
    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }
    fn call(&mut self, request: http::Request<tonic::body::Body>) -> Self::Future {
        let server = self.clone();
        Box::pin(async move {
            Ok(match request.uri().path() {
                SUBSCRIBE => {
                    tonic::server::Grpc::new(ProstCodec::default())
                        .server_streaming(OldSubscribe(server), request)
                        .await
                }
                ACK => {
                    tonic::server::Grpc::new(ProstCodec::default())
                        .unary(OldAck(server), request)
                        .await
                }
                _ => Status::unimplemented("unknown remote method").into_http(),
            })
        })
    }
}
/// v0.1.1's Subscribe: the handshake (kind 0, no marker answer — v0.1.1 has
/// no such field), whole chunks of records 1 and 2, then the error status
/// v0.1.1 sent when its subscription was gone.
impl tonic::server::ServerStreamingService<v0_1_1::SubscribeRequest> for OldSubscribe {
    type Response = v0_1_1::Frame;
    type ResponseStream = BoxStream<v0_1_1::Frame>;
    type Future = BoxFuture<Response<Self::ResponseStream>, Status>;
    fn call(&mut self, request: Request<v0_1_1::SubscribeRequest>) -> Self::Future {
        assert_eq!(request.get_ref().major, PROTOCOL_MAJOR);
        self.0.0.lock().unwrap().subscriptions += 1;
        let mut frames = vec![Ok(v0_1_1::Frame {
            major: PROTOCOL_MAJOR,
            subscription: SUBSCRIPTION,
            kind: 0,
            ..v0_1_1::Frame::default()
        })];
        for seq in 1..=2_u8 {
            frames.push(Ok(v0_1_1_chunk(Chunk::single(
                SUBSCRIPTION,
                u64::from(seq),
                0,
                record(u64::from(seq)),
                &[seq; 4],
                true,
            ))));
        }
        frames.push(Err(Status::not_found("remote subscription is gone")));
        let stream: BoxStream<v0_1_1::Frame> = Box::pin(tonic::codegen::tokio_stream::iter(frames));
        Box::pin(async move { Ok(Response::new(stream)) })
    }
}
/// v0.1.1's Ack: settle the items, answer with the major only.
impl tonic::server::UnaryService<v0_1_1::AckRequest> for OldAck {
    type Response = v0_1_1::Reply;
    type Future = BoxFuture<Response<v0_1_1::Reply>, Status>;
    fn call(&mut self, request: Request<v0_1_1::AckRequest>) -> Self::Future {
        let r = request.into_inner();
        let mut seen = self.0.0.lock().unwrap();
        if r.items.is_empty() {
            seen.acked.push(r.sequence);
        } else {
            seen.acked.extend(r.items.iter().map(|i| i.sequence));
        }
        Box::pin(async {
            Ok(Response::new(v0_1_1::Reply {
                major: PROTOCOL_MAJOR,
                ..v0_1_1::Reply::default()
            }))
        })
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

/// MS-013 §5.6 wire·§6 (this client × v0.1.1 server): the v0.1.1 server
/// never answers the marker request, so
/// - Off reads records and ACKs them as before;
/// - Preferred goes on without markers (`has_epoch_markers()` false) — the
///   same records and ACKs, no marker or End event;
/// - Required fails with `Unsupported` before any record.
///
/// Off and Preferred end as before, on the v0.1.1 error status (`Gone`).
#[test]
fn this_client_on_a_v0_1_1_server_in_each_marker_mode() {
    let rt = runtime();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let incoming = rt
        .block_on(async {
            tonic::transport::server::TcpIncoming::bind("127.0.0.1:0".parse().unwrap())
        })
        .unwrap();
    let address = incoming.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = rt.spawn(
        tonic::transport::Server::builder().serve_with_incoming_shutdown(
            OldServer(Arc::clone(&seen)),
            incoming,
            async {
                let _ = stopped.await;
            },
        ),
    );
    let budget = client_budget();

    for mode in [
        EpochMarkers::Off,
        EpochMarkers::Preferred,
        EpochMarkers::Required,
    ] {
        seen.lock().unwrap().acked.clear();
        let cancel = Cancellation::new();
        let mut config = RemoteConfig::new(format!("http://{address}"));
        config.timeout = Duration::from_secs(5);
        let mut client = rt.block_on(RemoteClient::connect(config, &cancel)).unwrap();
        client.epoch_markers(mode);
        let subscribed = rt.block_on(client.subscribe(
            &budget,
            SubscriptionFilter {
                channel: None,
                minimum_level: Level::Trace,
                originals: true,
                overflow: OverflowPolicy::Gap,
            },
            ReceiverConfig {
                records: 16,
                record_bytes: 64,
                ttl: Duration::from_secs(10),
            },
            &cancel,
        ));
        if mode == EpochMarkers::Required {
            assert!(
                matches!(
                    subscribed,
                    Err(ClientError::Remote(RemoteError::Unsupported))
                ),
                "{:?}",
                subscribed.map(|_| "subscribed")
            );
            continue;
        }
        let mut stream = subscribed.unwrap();
        assert!(!stream.has_epoch_markers(), "{mode:?}");
        for seq in 1..=2_u8 {
            match rt.block_on(stream.next(&cancel)) {
                Ok(Some(RemoteEvent::Record(record))) => {
                    let mut payload = Vec::new();
                    rt.block_on(stream.handoff(
                        record,
                        |r, bytes| {
                            assert_eq!(r.receipt.accepted_seq, u64::from(seq));
                            payload = bytes.to_vec();
                            true
                        },
                        &cancel,
                    ))
                    .unwrap();
                    assert_eq!(payload, [seq; 4], "{mode:?}");
                }
                other => panic!(
                    "{mode:?}: record {seq} expected, got {:?}",
                    other.map(|e| e.map(|_| "event"))
                ),
            }
        }
        rt.block_on(stream.flush(&cancel)).unwrap();
        assert_eq!(seen.lock().unwrap().acked, [1, 2], "{mode:?}");
        assert_eq!(stream.acknowledged(), 2, "{mode:?}");
        assert!(
            matches!(
                rt.block_on(stream.next(&cancel)),
                Err(ClientError::Remote(RemoteError::Gone))
            ),
            "{mode:?}"
        );
    }
    // The v0.1.1 server read every request whole, the new field ignored.
    assert_eq!(seen.lock().unwrap().subscriptions, 3);
    let _ = stop.send(());
    rt.block_on(serving).unwrap().unwrap();
}
