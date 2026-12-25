//! TASK-052 S3: the marker stream's wire (MS-013 §5.6) — the subscribe
//! request's `epoch_markers`, the handshake's answer, the marker, heartbeat
//! and End frames, End → EOF, and the start check of the worst frame.
#![allow(clippy::unwrap_used)]
use super::hub::{EndCause, EndValues, MARKER_ENTRY_BYTES};
use super::wire::*;
use super::*;
use crate::routing::Volume;
use crate::{capture::*, config::*, platform::*, query::QueryBudget};
use prost::Message;
use std::time::Duration;

/// Producers of the switch hubs here.
const P: usize = 2;

fn limits() -> RemoteLimits {
    RemoteLimits {
        connections: 4,
        subscriptions: 4,
        commands: 4,
        message_bytes: MAX_CHUNK_BYTES + 1024,
        record_bytes: 1024 * 1024,
        subscription_records: 4,
        subscription_bytes: 2 * 1024 * 1024,
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(1),
    }
}
fn budget() -> QueryBudget {
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 260 * 1024 * 1024,
            input_bytes: 1024 * 1024,
            raw_bytes: 0,
            output_bytes: 1024 * 1024,
            external_bytes: 256 * 1024 * 1024,
            control_bytes: 1024 * 1024,
            worker_bytes: 1024 * 1024,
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

/// Each `EndCause` has its own wire reason; the counts go as given.
#[test]
fn the_end_frame_carries_its_reason_code_and_counts() {
    for (cause, code) in [
        (EndCause::Shutdown, END_SHUTDOWN),
        (EndCause::MarkerOverflow, END_MARKER_OVERFLOW),
        (EndCause::Limit, END_LIMIT),
        (EndCause::Lease, END_LEASE),
    ] {
        let f = Frame::end(
            9,
            EndValues {
                cause,
                cut: 3,
                unacked: 4,
            },
        );
        assert_eq!(
            (f.major, f.subscription, f.kind),
            (PROTOCOL_MAJOR, 9, KIND_END)
        );
        assert_eq!(
            f.end,
            Some(StreamEnd {
                reason: code,
                cut: 3,
                unacked: 4,
            }),
            "{cause:?}"
        );
        assert!(f.record.is_none() && f.marker.is_none() && f.data.is_empty());
    }
}

/// MS-013 §5.6 인코딩 상한: the start check measures the real encoder
/// over worst values, gRPC prefix included. A real marker frame is never
/// longer; the packed boundary is shorter than the frame it travels in, so
/// one marker in flight — the frame and its encoding — fits the two
/// messages each subscription reserves (REV-093 follow-up ①). At the
/// smallest `message_bytes` there is a largest producer count that fits,
/// and one more does not.
#[test]
fn the_worst_marker_frame_is_measured_and_bounds_every_real_one() {
    for producers in [0, 1, P, 100] {
        let worst = marker_frame_bytes(producers).unwrap();
        let boundary: Vec<u8> = (0..producers)
            .flat_map(|p| {
                let mut e = (p as u32).to_le_bytes().to_vec();
                e.extend_from_slice(&u64::MAX.to_le_bytes());
                e
            })
            .collect();
        assert_eq!(boundary.len(), producers * MARKER_ENTRY_BYTES);
        let real = Frame::marker(1, u64::MAX, false, u64::MAX, boundary.clone());
        assert!(real.encoded_len() + 5 <= worst, "{producers}");
        assert!(boundary.len() < worst);
        for other in [
            Frame::handshake(u64::MAX, true),
            Frame::heartbeat(u64::MAX),
            Frame::end(
                u64::MAX,
                EndValues {
                    cause: EndCause::Lease,
                    cut: u64::MAX,
                    unacked: u64::MAX,
                },
            ),
        ] {
            assert!(other.encoded_len() + 5 <= worst);
        }
    }
    let mut l = limits();
    l.message_bytes = 2048;
    assert!(
        l.reservation().is_ok(),
        "the smallest message the limits allow"
    );
    let fit = (0..1000)
        .take_while(|&p| marker_frames_fit(&l, p))
        .last()
        .unwrap();
    // By hand: 5 prefix + 2 major + 11 subscription + 2 kind + 2 tag + 2
    // length + 24 (epoch, enabled, at_ns) + 1 tag + 2 length + 12 × 166
    // = 2043; one more producer is 2055.
    assert_eq!(fit, 166, "producers that fit 2 KiB");
    assert!(marker_frame_bytes(fit).unwrap() <= 2048);
    assert!(marker_frame_bytes(fit + 1).unwrap() > 2048);
    assert!(!marker_frames_fit(&l, fit + 1));
    assert_eq!(marker_frame_bytes(usize::MAX), None, "overflow is refused");
    assert!(!marker_frames_fit(&l, usize::MAX));
}

/// REV-095 RV-378: Subscribe's encoder joins ready frames only up to a
/// share of the message size. At the smallest one every frame of this
/// sequence reaches that limit: three chunks and a marker come out as four
/// pieces, each within one message; Tonic's default encoder would join them
/// into one piece of more than two messages.
#[test]
// The stream items are `Result<Frame, Status>`, as Tonic takes them.
#[allow(clippy::result_large_err)]
fn the_subscribe_encoder_does_not_join_frames_past_its_limit() {
    use std::task::{Context, Poll, Waker};
    use tonic::codec::{Codec, EncodeBody, ProstCodec};
    use tonic::codegen::{Body, tokio_stream};
    let max = 2048;
    let frames = || {
        let mut v: Vec<Result<Frame, tonic::Status>> = (1..=3)
            .map(|transfer| {
                Ok(Frame {
                    major: PROTOCOL_MAJOR,
                    subscription: 1,
                    transfer,
                    record: Some(Record::default()),
                    data: vec![7; 1024],
                    kind: KIND_CHUNK,
                    ..Frame::default()
                })
            })
            .collect();
        let boundary = vec![0xff; 166 * MARKER_ENTRY_BYTES];
        v.push(Ok(Frame::marker(1, u64::MAX, true, u64::MAX, boundary)));
        tokio_stream::iter(v)
    };
    fn pieces<E>(
        encoder: E,
        source: impl tokio_stream::Stream<Item = Result<Frame, tonic::Status>>,
        max: usize,
    ) -> Vec<usize>
    where
        E: tonic::codec::Encoder<Item = Frame, Error = tonic::Status>,
    {
        let body = EncodeBody::new_client(encoder, source, None, Some(max));
        let mut body = std::pin::pin!(body);
        let mut cx = Context::from_waker(Waker::noop());
        let mut out = Vec::new();
        loop {
            match body.as_mut().poll_frame(&mut cx) {
                Poll::Ready(Some(Ok(frame))) => {
                    if let Ok(data) = frame.into_data() {
                        out.push(data.len());
                    }
                }
                Poll::Ready(None) => return out,
                other => panic!("{other:?}"),
            }
        }
    }
    let ours = pieces(super::server::subscribe_encoder(max), frames(), max);
    assert_eq!(ours.len(), 4, "{ours:?}");
    assert!(ours.iter().all(|&n| n <= max), "{ours:?}");
    let joined = pieces(
        ProstCodec::<Frame, SubscribeRequest>::default().encoder(),
        frames(),
        max,
    );
    assert_eq!(joined.len(), 1, "the default joins them: {joined:?}");
    assert!(joined[0] > 2 * max);
}

/// Ready frames go to HTTP/2 joined, because it writes each piece to the
/// socket on its own: 64 records of 4 KiB leave in a few pieces. A piece ends
/// at the first frame that reaches the joining limit, so it never holds more
/// than the limit and one message, and a stream with nothing more to give
/// hands on what it has.
#[test]
#[allow(clippy::result_large_err)]
fn ready_frames_leave_in_joined_pieces_and_never_wait_for_more() {
    use std::task::{Context, Poll, Waker};
    use tonic::codec::EncodeBody;
    use tonic::codegen::Body;
    let max = MAX_CHUNK_BYTES + 1024;
    let limit = super::server::join_limit(max);
    let one = chunk_frame(1, 4096).encoded_len() + 5;
    let mut given = 0;
    // Twenty frames are ready, then none for one poll, then five more.
    let source = PollFn(move |_: &mut Context<'_>| {
        given += 1;
        match given {
            21 => Poll::Pending,
            1..=26 => Poll::Ready(Some(Ok(chunk_frame(1, 4096)))),
            _ => Poll::Ready(None),
        }
    });
    let mut body = std::pin::pin!(EncodeBody::new_client(
        super::server::subscribe_encoder(max),
        source,
        None,
        Some(max),
    ));
    let mut cx = Context::from_waker(Waker::noop());
    let mut pieces = Vec::new();
    while let Poll::Ready(Some(Ok(frame))) = body.as_mut().poll_frame(&mut cx) {
        pieces.extend(frame.into_data().map(|data| data.len()));
    }
    let full = limit.div_ceil(one) * one;
    let mut expected = vec![full; 20 * one / full];
    expected.extend((20 * one % full != 0).then_some(20 * one % full));
    expected.push(5 * one);
    assert_eq!(pieces, expected);
    assert!(full > 4 * one && full < limit + one);
}
pub(super) struct PollFn<F>(pub(super) F);
impl<T, F> tonic::codegen::tokio_stream::Stream for PollFn<F>
where
    F: FnMut(&mut std::task::Context<'_>) -> std::task::Poll<Option<T>> + Unpin,
{
    type Item = T;
    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<T>> {
        (self.0)(cx)
    }
}

/// The encoder's block never grows. It cannot move back to its start while the
/// piece before is shorter than what it holds, so the worst starts are a short
/// piece handed on alone and pieces just past the joining limit. After them
/// come a frame just short of the limit and one of exactly `max` bytes.
#[test]
#[allow(clippy::result_large_err)]
fn no_first_piece_makes_the_encoders_block_grow() {
    use std::task::{Context, Poll, Waker};
    use tonic::codec::EncodeBody;
    use tonic::codegen::Body;
    /// A frame that takes exactly `bytes` with gRPC's prefix.
    fn frame(bytes: usize) -> Frame {
        // One field more or less closes the gaps where a length grows a byte.
        [1, 1 << 7, 1 << 14]
            .into_iter()
            .flat_map(|transfer| {
                let data = (bytes - 120..bytes).rev();
                data.map(move |data| (transfer, data))
            })
            .map(|(transfer, data)| chunk_frame(transfer, data))
            .find(|f| f.encoded_len() + 5 == bytes)
            .unwrap()
    }
    for max in [2048, 4096, 32 * 1024, MAX_CHUNK_BYTES + 1024] {
        let limit = super::server::join_limit(max);
        let starts = std::iter::once((Frame::heartbeat(1), true))
            .chain((0..=6).map(|over| (frame(limit + over), false)));
        for (first, pause) in starts {
            let start = first.encoded_len() + 5;
            let mut frames = std::collections::VecDeque::from([Some(first)]);
            frames.extend(pause.then_some(None));
            frames.extend([Some(frame(limit - 1)), Some(frame(max + 5))]);
            let (sent, peak) = crate::test_alloc::peak_bytes(|| {
                let source = PollFn(|_: &mut Context<'_>| match frames.pop_front() {
                    Some(Some(frame)) => Poll::Ready(Some(Ok(frame.clone()))),
                    Some(None) => Poll::Pending,
                    None => Poll::Ready(None),
                });
                let mut body = std::pin::pin!(EncodeBody::new_client(
                    super::server::subscribe_encoder(max),
                    source,
                    None,
                    Some(max),
                ));
                let mut cx = Context::from_waker(Waker::noop());
                let mut sent = 0;
                while let Poll::Ready(Some(Ok(piece))) = body.as_mut().poll_frame(&mut cx) {
                    sent += piece.into_data().map_or(0, |data| data.len());
                }
                sent
            });
            assert_eq!(sent, start + limit - 1 + max + 5);
            // The block and one frame being encoded, plus small fixed state.
            let bound = super::server::joining_block(max) + max + 1024;
            assert!(
                peak <= bound as u64,
                "message {max}, first piece {start}: peak {peak} > {bound}"
            );
        }
    }
}

/// The most bytes the Subscribe encoder path holds at once for messages of
/// at most `max`, over `count` frames from `frame(i)` (each made when
/// polled): the frame being encoded, the encoding buffer, and the copied
/// piece before, which HTTP/2 may still hold (REV-095 RV-378).
#[allow(clippy::result_large_err)]
fn encoder_peak(max: usize, count: u64, frame: impl FnMut(u64) -> Frame) -> u64 {
    use std::task::{Context, Poll, Waker};
    use tonic::codec::EncodeBody;
    use tonic::codegen::{Body, Bytes, tokio_stream};
    let mut frame = frame;
    let (_, peak) = crate::test_alloc::peak_bytes(|| {
        let source = tokio_stream::iter((0..count).map(move |i| Ok::<_, tonic::Status>(frame(i))));
        // As the server sends it: each piece copied, the encoder's dropped.
        let body = super::server::CopyData::new(
            EncodeBody::new_client(
                super::server::subscribe_encoder(max),
                source,
                None,
                Some(max),
            ),
            max,
        );
        let mut body = std::pin::pin!(body);
        let mut cx = Context::from_waker(Waker::noop());
        let mut before: Option<Bytes> = None;
        loop {
            match body.as_mut().poll_frame(&mut cx) {
                Poll::Ready(Some(Ok(piece))) => {
                    if let Ok(data) = piece.into_data() {
                        let most = super::server::frame_bytes(max);
                        assert!(data.len() <= most, "one HTTP/2 frame");
                        before = Some(data);
                    }
                }
                Poll::Ready(None) => break,
                // `tokio_stream::iter` yields every 32 items; poll again.
                Poll::Pending => {}
                other => panic!("{other:?}"),
            }
        }
        drop(before);
    });
    peak
}
/// Producers whose worst marker fits `max`.
fn most_producers(max: usize) -> usize {
    let limits = RemoteLimits {
        message_bytes: max,
        ..limits()
    };
    (0..100_000)
        .take_while(|&p| marker_frames_fit(&limits, p))
        .last()
        .unwrap()
}
fn chunk_frame(transfer: u64, data: usize) -> Frame {
    Frame {
        major: PROTOCOL_MAJOR,
        subscription: 1,
        transfer,
        generation: 1,
        record: Some(Record {
            session: vec![0xff; 16],
            schema: vec![0xff; 16],
            ..Record::default()
        }),
        checksum: u32::MAX,
        data: vec![7; data],
        kind: KIND_CHUNK,
        ..Frame::default()
    }
}
fn marker_frame(producers: usize, epoch: u64, enabled: bool, at_ns: u64) -> Frame {
    // Exact capacity, as the hub's `packed` builds it.
    let mut boundary = Vec::with_capacity(producers * MARKER_ENTRY_BYTES);
    for p in 0..producers {
        boundary.extend_from_slice(&(p as u32).to_le_bytes());
        boundary.extend_from_slice(&1u64.to_le_bytes());
    }
    Frame::marker(1, epoch, enabled, at_ns, boundary)
}

/// REV-095 RV-378: at every message size the encoder path stays within the
/// share each subscription reserves for sending (`send_share`, in
/// `RemoteLimits::reservation`): worst markers and chunks alternating, the
/// reviewer's sequence at 2,115 B (it overran the share before the encoder
/// reserved each frame's length), and mixed sequences of markers,
/// heartbeats and chunks of any length.
#[test]
#[cfg_attr(miri, ignore)]
fn the_encoder_path_stays_within_each_subscriptions_send_share() {
    // Within the reservation, and within the design's own bound (REV-095
    // RV-378 §7): the frame being encoded, the encoder's one block, the copy
    // being filled and the one before, plus fixed stream state (the boxed
    // body, `Bytes` headers: measured under 500 B at every size).
    let share = |max: usize| {
        let share = super::types::send_share(max).unwrap() as u64;
        let piece = super::server::frame_bytes(max);
        let block = super::server::joining_block(max);
        share.min((max + 5 + block + 2 * piece) as u64 + 1024)
    };
    for max in [
        2048,
        2115,
        2991,
        4096,
        32 * 1024,
        64 * 1024,
        MAX_CHUNK_BYTES + 1024,
        1024 * 1024,
    ] {
        let producers = most_producers(max);
        let data = RemoteLimits {
            message_bytes: max,
            ..limits()
        }
        .chunk_bytes();
        // A frame of exactly `max` bytes, the longest the encoder takes.
        let full = (0..max)
            .rev()
            .find(|&d| chunk_frame(1, d).encoded_len() <= max)
            .unwrap();
        assert_eq!(chunk_frame(1, full).encoded_len(), max);
        let worst = encoder_peak(max, 12, |i| {
            if i % 3 == 2 {
                chunk_frame(1, full)
            } else if i % 3 == 0 {
                Frame::marker(
                    u64::MAX,
                    u64::MAX,
                    true,
                    u64::MAX,
                    vec![0xff; producers * MARKER_ENTRY_BYTES],
                )
            } else {
                chunk_frame(u64::MAX, data)
            }
        });
        assert!(
            worst <= share(max),
            "message {max}: peak {worst} > share {}",
            share(max)
        );
        // Mixed: a small generator, the same sequence on every run.
        for seed in 1..=4u64 {
            let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut next = move |bound: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state % bound
            };
            let mut transfer = 0;
            let peak = encoder_peak(max, 300, |i| {
                if i == 0 {
                    return Frame::handshake(1, true);
                }
                match next(4) {
                    0 => marker_frame(producers, i, i % 2 == 0, i * 1_000_000_000),
                    1 => Frame::heartbeat(1),
                    _ => {
                        transfer += 1;
                        chunk_frame(transfer, next(data as u64 + 1) as usize)
                    }
                }
            });
            assert!(
                peak <= share(max),
                "message {max} seed {seed}: peak {peak} > share {}",
                share(max)
            );
        }
    }
    // The reviewer's sequence (REV-095 §6): 2,115 B, 172 producers.
    let max = 2115;
    let producers = most_producers(max);
    assert_eq!(producers, 172);
    let sequence = [
        Frame::handshake(1, true),
        marker_frame(producers, 0, true, 0),
        chunk_frame(2, 1091),
        marker_frame(producers, 3, false, 4_000_000_000),
        marker_frame(producers, 4, true, 5_000_000_000),
        Frame::heartbeat(1),
        chunk_frame(7, 293),
        Frame::heartbeat(1),
        chunk_frame(9, 377),
        chunk_frame(10, 1091),
        marker_frame(producers, 10, true, 11_000_000_000),
    ];
    let peak = encoder_peak(max, sequence.len() as u64, |i| sequence[i as usize].clone());
    assert!(
        peak <= share(max),
        "the reviewer's sequence: peak {peak} > share {}",
        share(max)
    );
    // The reviewer's third sequence (REV-095 §7): 4,806 B, 396 producers;
    // the header's block and the body's growth overran the share before.
    let max = 4806;
    let producers = most_producers(max);
    assert_eq!(producers, 396);
    let marker_at = |epoch: u64, enabled: bool, at_ns: u64, seq: u64| {
        let mut boundary = Vec::with_capacity(producers * MARKER_ENTRY_BYTES);
        for p in 0..producers {
            boundary.extend_from_slice(&(p as u32).to_le_bytes());
            boundary.extend_from_slice(&seq.to_le_bytes());
        }
        Frame::marker(1, epoch, enabled, at_ns, boundary)
    };
    let chunk_at = |transfer: u64, data: usize| Frame {
        total: data as u64,
        ..chunk_frame(transfer, data)
    };
    let sequence = [
        Frame::handshake(1, true),
        marker_at(0, true, 0, 0),
        chunk_at(1, 2909),
        marker_at(1, true, 21_000_000_000, 1),
        marker_at(2, false, 22_000_000_000, 1),
        chunk_at(2, 3345),
        marker_at(3, true, 24_000_000_000, 1),
    ];
    let peak = encoder_peak(max, sequence.len() as u64, |i| sequence[i as usize].clone());
    assert!(
        peak <= share(max),
        "the reviewer's sequence: peak {peak} > share {}",
        share(max)
    );
}

#[cfg(not(miri))]
mod sockets {
    use super::*;
    use tonic::{
        Request, Status, client::Grpc, codegen::http::uri::PathAndQuery, transport::Endpoint,
    };
    type Task = tokio::task::JoinHandle<Result<(), RemoteError>>;

    struct Served {
        hub: RemoteHub,
        _inbox: CommandInbox,
        address: std::net::SocketAddr,
        stop: tokio::sync::oneshot::Sender<()>,
        task: Task,
        _budget: QueryBudget,
    }
    /// A server on a switch hub (`P` producers, switch on), or on a legacy
    /// hub without one.
    async fn serve(switch: bool) -> Served {
        let b = budget();
        let (hub, inbox) = if switch {
            RemoteHub::accounting(&b, limits(), Some((P, true))).unwrap()
        } else {
            RemoteHub::new(&b, limits()).unwrap()
        };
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
        let (stop, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(server.serve(async {
            let _ = rx.await;
        }));
        Served {
            hub,
            _inbox: inbox,
            address,
            stop,
            task,
            _budget: b,
        }
    }
    impl Served {
        async fn stop(self) {
            let _ = self.stop.send(());
            tokio::time::timeout(Duration::from_secs(3), self.task)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
        }
        /// One whole ring item through the hub's accounting path.
        fn item(&self, seq: u64) {
            let r = CapturedRecord {
                receipt: CaptureReceipt {
                    session_id: 42,
                    producer_id: 0,
                    accepted_seq: seq,
                },
                metadata: RecordMetadata {
                    channel_id: 7,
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
            };
            let mut owed = [0u64; 8];
            let n = self.hub.begin_item(&r, false, &mut owed).unwrap();
            for &id in &owed[..n] {
                self.hub.offer_item(id, r, &[seq as u8; 4], false).unwrap();
            }
            self.hub.end_item().unwrap();
        }
        fn marker(&self, epoch: u64, enabled: bool, boundary: [u64; P]) {
            let le: Vec<u8> = boundary.iter().flat_map(|v| v.to_le_bytes()).collect();
            let mut ids = [0u64; 8];
            self.hub
                .take_marker(epoch, enabled, epoch * 10, &le, &mut ids)
                .unwrap();
        }
    }
    async fn subscribe(
        address: std::net::SocketAddr,
        epoch_markers: u32,
        age_ms: u64,
    ) -> Result<tonic::Streaming<Frame>, Status> {
        let mut c = Grpc::new(
            Endpoint::from_shared(format!("http://{address}"))
                .unwrap()
                .connect()
                .await
                .unwrap(),
        );
        c.ready().await.unwrap();
        c.server_streaming(
            Request::new(SubscribeRequest {
                major: PROTOCOL_MAJOR,
                originals: true,
                records: 4,
                bytes: 1024 * 1024,
                age_ms,
                epoch_markers,
                ..SubscribeRequest::default()
            }),
            PathAndQuery::from_static("/dot_logger.remote.v1.Logger/Subscribe"),
            tonic::codec::ProstCodec::default(),
        )
        .await
        .map(tonic::Response::into_inner)
    }
    async fn frame(s: &mut tonic::Streaming<Frame>) -> Frame {
        // A missing frame fails in time, and the end of stream is a failure.
        tokio::time::timeout(Duration::from_secs(10), s.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    }
    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
    }
    /// `(epoch, enabled, at_ns, boundary)` of a marker frame.
    fn marker(f: &Frame) -> (u64, bool, u64, Vec<u64>) {
        assert_eq!(f.kind, KIND_MARKER, "{f:?}");
        assert!(f.record.is_none() && f.end.is_none());
        let m = f.marker.as_ref().unwrap();
        (m.epoch, m.enabled, m.at_ns, unpack_boundary(&m.boundary))
    }

    /// A stream that does not ask (an old client) gets no markers on a
    /// switch hub; Preferred and Required get the handshake's `true` and the
    /// ring-position marker first, then markers among the records.
    #[test]
    fn only_a_stream_that_asks_gets_markers() {
        runtime().block_on(async {
            let served = serve(true).await;
            let mut off = subscribe(served.address, MARKERS_OFF, 5000).await.unwrap();
            let mut preferred = subscribe(served.address, MARKERS_PREFERRED, 5000)
                .await
                .unwrap();
            let mut required = subscribe(served.address, MARKERS_REQUIRED, 5000)
                .await
                .unwrap();
            let hello = frame(&mut off).await;
            assert_eq!((hello.kind, hello.epoch_markers), (KIND_HANDSHAKE, false));
            for s in [&mut preferred, &mut required] {
                let hello = frame(s).await;
                assert_eq!((hello.kind, hello.epoch_markers), (KIND_HANDSHAKE, true));
                assert_eq!(marker(&frame(s).await), (0, true, 0, vec![0; P]));
            }
            served.item(1);
            served.marker(1, false, [2, 0]);
            served.item(2);
            let first = frame(&mut off).await;
            assert_eq!(
                (first.kind, first.record.unwrap().sequence),
                (KIND_CHUNK, 1)
            );
            let second = frame(&mut off).await;
            assert_eq!(
                (second.kind, second.record.unwrap().sequence),
                (KIND_CHUNK, 2),
                "no marker between them"
            );
            for s in [&mut preferred, &mut required] {
                assert_eq!(frame(s).await.record.unwrap().sequence, 1);
                assert_eq!(marker(&frame(s).await), (1, false, 10, vec![2, 0]));
                assert_eq!(frame(s).await.record.unwrap().sequence, 2);
            }
            drop((off, preferred, required));
            served.stop().await;
        });
    }

    /// A hub without a switch (the legacy tap): Preferred streams go on
    /// without markers; Required is refused as UNIMPLEMENTED (the client's
    /// `Unsupported`). An unknown mode is invalid on either hub.
    #[test]
    fn a_hub_without_a_switch_refuses_required_and_serves_preferred_plainly() {
        runtime().block_on(async {
            let served = serve(false).await;
            let mut preferred = subscribe(served.address, MARKERS_PREFERRED, 5000)
                .await
                .unwrap();
            let hello = frame(&mut preferred).await;
            assert_eq!((hello.kind, hello.epoch_markers), (KIND_HANDSHAKE, false));
            let refused = subscribe(served.address, MARKERS_REQUIRED, 5000)
                .await
                .err()
                .unwrap();
            assert_eq!(refused.code(), tonic::Code::Unimplemented);
            let invalid = subscribe(served.address, 3, 5000).await.err().unwrap();
            assert_eq!(invalid.code(), tonic::Code::InvalidArgument);
            drop(preferred);
            served.stop().await;
            let switched = serve(true).await;
            let invalid = subscribe(switched.address, 3, 5000).await.err().unwrap();
            assert_eq!(invalid.code(), tonic::Code::InvalidArgument);
            switched.stop().await;
        });
    }

    /// MS-013 §5.6 End·ACK·EOF: at the seal a marker stream gets the End
    /// frame — reason and the hub's own counts — and then a clean end of
    /// stream (EOF, no error status). A stream that did not ask keeps
    /// today's ending: an error status, no End.
    #[test]
    fn the_end_frame_is_the_last_frame_then_the_stream_ends_cleanly() {
        runtime().block_on(async {
            let served = serve(true).await;
            let mut marked = subscribe(served.address, MARKERS_REQUIRED, 5000)
                .await
                .unwrap();
            let mut plain = subscribe(served.address, MARKERS_OFF, 5000).await.unwrap();
            let _ = (frame(&mut marked).await, frame(&mut plain).await);
            let _ = marker(&frame(&mut marked).await);
            served.item(1);
            let sent = frame(&mut marked).await;
            assert_eq!(sent.kind, KIND_CHUNK, "sent, never acknowledged");
            let _ = frame(&mut plain).await;
            // The server's streams take the ledger too, and a busy ledger
            // refuses the seal: the caller tries again, as the host does.
            let begun = std::time::Instant::now();
            while !served.hub.try_seal(Volume::default()) {
                assert!(begun.elapsed() < Duration::from_secs(10), "never sealed");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            let end = frame(&mut marked).await;
            assert_eq!(end.kind, KIND_END);
            assert_eq!(
                end.end,
                Some(StreamEnd {
                    reason: END_SHUTDOWN,
                    cut: 0,
                    unacked: 1,
                })
            );
            let eof = tokio::time::timeout(Duration::from_secs(10), marked.message())
                .await
                .unwrap();
            assert!(matches!(eof, Ok(None)), "EOF after the End: {eof:?}");
            let gone = tokio::time::timeout(Duration::from_secs(10), plain.message())
                .await
                .unwrap()
                .err()
                .unwrap();
            assert_eq!(gone.code(), tonic::Code::NotFound, "today's Gone");
            served.stop().await;
        });
    }

    /// H3 on the wire: an idle marker stream gets heartbeats from the
    /// server's timer and outlives its age; a plain stream with the same age
    /// ends with DEADLINE_EXCEEDED. The age is a time contract, so the lower
    /// bound is real time (the stream lived past its age); the waits are
    /// upper bounds only. The hub reads `std::time::Instant` while the
    /// server's timer is tokio's, so a paused tokio clock cannot drive this
    /// path; the heartbeat judgement itself is decided by an injected time in
    /// `ledger_tests` (`next_at`).
    #[test]
    fn an_idle_marker_stream_gets_heartbeats_and_outlives_its_age() {
        runtime().block_on(async {
            let served = serve(true).await;
            let age_ms = 200;
            let mut marked = subscribe(served.address, MARKERS_REQUIRED, age_ms)
                .await
                .unwrap();
            let mut plain = subscribe(served.address, MARKERS_OFF, age_ms)
                .await
                .unwrap();
            let _ = (frame(&mut marked).await, frame(&mut plain).await);
            let _ = marker(&frame(&mut marked).await);
            let begun = std::time::Instant::now();
            // Heartbeats come at least half an age apart, so four of them
            // mean the stream lived two ages with nothing else to send.
            for _ in 0..4 {
                let f = frame(&mut marked).await;
                assert_eq!(
                    (f.kind, f.subscription != 0),
                    (KIND_HEARTBEAT, true),
                    "{f:?}"
                );
            }
            // The client started counting after the marker was sent, so allow
            // for the time the frame spent on its way: the stream still has
            // to have outlived its age (a heartbeat timer gone wrong would
            // deliver four heartbeats at once).
            assert!(
                begun.elapsed() > Duration::from_millis(age_ms),
                "four heartbeats in {:?}",
                begun.elapsed()
            );
            let timed_out = tokio::time::timeout(Duration::from_secs(10), plain.message())
                .await
                .unwrap()
                .err()
                .unwrap();
            assert_eq!(timed_out.code(), tonic::Code::DeadlineExceeded);
            served.item(1);
            // A late test thread may see one more heartbeat before the chunk;
            // the stream stays open until the chunk arrives. A server that
            // never sends the chunk fails here, not by heartbeats forever
            // (REV-100 RV-402).
            let waiting = std::time::Instant::now();
            let mut next = frame(&mut marked).await;
            while next.kind == KIND_HEARTBEAT {
                assert!(
                    waiting.elapsed() < Duration::from_secs(10),
                    "only heartbeats, no chunk"
                );
                next = frame(&mut marked).await;
            }
            assert_eq!(next.kind, KIND_CHUNK, "still open");
            drop((marked, plain));
            served.stop().await;
        });
    }
}
