// TASK-052 S4: marker subscriptions on the client (MS-013 §5.6 「End·ACK·EOF
// 순서」, 「End와 ACK 오류의 우선순위」, 「구독 상태와 공개 메서드」,
// `AckGone` 기한, wire 시험 목록). Frames and ACK replies are scripted and the
// tokio clock is paused, so every order and deadline here is fixed by the test,
// not by the runner's scheduling.
#![allow(clippy::unwrap_used)]
use super::*;
use dot_logger::{
    capture::*,
    config::*,
    platform::{PlatformCapabilities, Requirement},
};
use tokio::sync::{mpsc, oneshot};

const TIMEOUT: Duration = Duration::from_secs(5);
type Reply = oneshot::Sender<Result<(), ClientError>>;

/// A small validated plan for receiver budgets in unit tests.
pub(super) fn plan() -> ValidatedConfig {
    let mib = 1024 * 1024;
    SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 8 * mib,
            input_bytes: mib,
            raw_bytes: 0,
            output_bytes: mib,
            external_bytes: 4 * mib,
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
    .unwrap()
}
/// A record with the given sequence and payload length.
pub(super) fn record(seq: u64, payload_len: usize) -> CapturedRecord {
    CapturedRecord {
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
            real_ns: 1,
            source_time: None,
            level: Level::Info,
            importance: Some(Importance::Normal),
        },
        revision: 1,
        payload_len,
    }
}
fn paused() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
}
fn frame(kind: u32) -> wire::Frame {
    wire::Frame {
        major: PROTOCOL_MAJOR,
        subscription: 1,
        kind,
        ..wire::Frame::default()
    }
}
// One fragment of the record with sequence `seq` and complete payload `data`.
fn fragment(seq: u64, data: &[u8], offset: usize, len: usize) -> wire::Frame {
    let chunk = Chunk::single(1, seq, 1, record(seq, data.len()), data, false);
    let r = chunk.record;
    wire::Frame {
        transfer: chunk.transfer,
        generation: chunk.generation,
        record: Some(wire::Record {
            session: r.receipt.session_id.to_le_bytes().to_vec(),
            producer: r.receipt.producer_id,
            sequence: r.receipt.accepted_seq,
            channel: r.metadata.channel_id,
            schema: r.metadata.schema_id.to_le_bytes().to_vec(),
            schema_version: r.metadata.schema_version,
            revision: r.revision,
            mono: r.metadata.mono_ns,
            real: r.metadata.real_ns,
            source: None,
            level: 2,
            importance: 0,
            payload_length: data.len() as u64,
        }),
        total: chunk.total,
        offset: offset as u64,
        checksum: chunk.checksum,
        data: data[offset..offset + len].to_vec(),
        ..frame(wire::KIND_CHUNK)
    }
}
fn chunk(seq: u64) -> wire::Frame {
    fragment(seq, &[9], 0, 1)
}
fn marker(epoch: u64, enabled: bool, boundary: &[u64]) -> wire::Frame {
    let mut bytes = Vec::new();
    for (producer, next) in boundary.iter().enumerate() {
        bytes.extend_from_slice(&(producer as u32).to_le_bytes());
        bytes.extend_from_slice(&next.to_le_bytes());
    }
    wire::Frame {
        marker: Some(wire::EpochMarker {
            epoch,
            enabled,
            at_ns: 1000 + epoch,
            boundary: bytes,
        }),
        ..frame(wire::KIND_MARKER)
    }
}
fn end(reason: u32, cut: u64, unacked: u64) -> wire::Frame {
    wire::Frame {
        end: Some(wire::StreamEnd {
            reason,
            cut,
            unacked,
        }),
        ..frame(wire::KIND_END)
    }
}
fn gone() -> Result<(), ClientError> {
    Err(ClientError::Remote(RemoteError::Gone))
}
fn ended(reason: EndReason, server_cut: u64, server_unacked: u64, ack_unknown: u64) -> String {
    format!("End({reason:?}, {server_cut}, {server_unacked}, {ack_unknown})")
}
fn show(event: Result<Option<RemoteEvent>, ClientError>) -> String {
    match event {
        Ok(Some(RemoteEvent::Record(_))) => "Record".into(),
        Ok(Some(RemoteEvent::Gap { first, last })) => format!("Gap({first}, {last})"),
        Ok(Some(RemoteEvent::Epoch {
            epoch,
            enabled,
            boundary,
            ..
        })) => format!("Epoch({epoch}, {enabled}, {boundary:?})"),
        Ok(Some(RemoteEvent::End {
            reason,
            server_cut,
            server_unacked,
            ack_unknown,
        })) => ended(reason, server_cut, server_unacked, ack_unknown),
        Ok(None) => "None".into(),
        Err(error) => format!("{error:?}"),
    }
}

// A subscription fed by scripted frames whose ACK RPCs the test answers.
struct Script {
    sub: RemoteSubscription,
    frames: mpsc::UnboundedSender<Result<wire::Frame, tonic::Status>>,
    acks: mpsc::UnboundedReceiver<(u64, Reply)>,
    cancel: Cancellation,
}
// Must run inside the runtime (the lazy channel is never used).
fn script(markers: bool) -> Script {
    let (frames, source) = mpsc::unbounded_channel();
    let (rpcs, acks) = mpsc::unbounded_channel();
    let mut receiver = ClientReceiver::new();
    let id = receiver
        .begin_connection(
            &QueryBudget::new(&plan()),
            ReceiverConfig {
                records: 8,
                record_bytes: 16,
                ttl: Duration::from_secs(3600),
            },
        )
        .unwrap();
    Script {
        sub: RemoteSubscription {
            stream: Some(Frames::Script(source)),
            grpc: Grpc::new(Endpoint::from_static("http://127.0.0.1:9").connect_lazy()),
            token: None,
            state: Arc::new(ConnectionState::new()),
            timeout: TIMEOUT,
            receiver,
            id,
            subscription: 1,
            acks: Vec::new(),
            oldest: None,
            in_flight: std::collections::VecDeque::new(),
            batch: ACK_BATCH,
            markers,
            phase: Phase::Open,
            handed: 0,
            confirmed: Arc::new(AtomicU64::new(0)),
            ack_script: Some(rpcs),
            #[cfg(feature = "profiling")]
            prof: Default::default(),
        },
        frames,
        acks,
        cancel: Cancellation::new(),
    }
}
impl Script {
    fn send(&self, frame: wire::Frame) {
        self.frames.send(Ok(frame)).unwrap();
    }
    // The server ends the stream (EOF) after the frames already sent.
    fn eof(&mut self) {
        let (closed, _) = mpsc::unbounded_channel();
        drop(std::mem::replace(&mut self.frames, closed));
    }
    async fn next(&mut self) -> String {
        show(self.sub.next(&self.cancel).await)
    }
    // Receive `n` records sent as single-chunk frames with sequences 1..=n.
    async fn records(&mut self, n: u64) -> Vec<PendingRecord> {
        let mut out = Vec::new();
        for seq in 1..=n {
            self.send(chunk(seq));
            let Ok(Some(RemoteEvent::Record(record))) = self.sub.next(&self.cancel).await else {
                panic!("record {seq}")
            };
            out.push(record);
        }
        out
    }
    // Hand a record off; the consumer accepts and records that it was called.
    async fn handoff(&mut self, record: PendingRecord) -> (Result<(), ClientError>, bool) {
        let mut called = false;
        let result = self
            .sub
            .handoff(
                record,
                |_, _| {
                    called = true;
                    true
                },
                &self.cancel,
            )
            .await;
        (result, called)
    }
    // The next ACK RPC the subscription sent: its record count and reply slot.
    async fn rpc(&mut self) -> (u64, Reply) {
        self.acks.recv().await.unwrap()
    }
    // Let the oldest ACK RPC task, just answered, finish (no clock movement).
    async fn settle(&self) {
        while !self
            .sub
            .in_flight
            .front()
            .is_none_or(|rpc| rpc.is_finished())
        {
            tokio::task::yield_now().await;
        }
    }
    // flush, answering the one ACK RPC it sends with `reply`.
    async fn flush_answering(&mut self, records: u64, reply: Result<(), ClientError>) -> String {
        let Script {
            sub, acks, cancel, ..
        } = self;
        let (flushed, ()) = tokio::join!(sub.flush(cancel), async {
            let (n, slot) = acks.recv().await.unwrap();
            assert_eq!(n, records);
            slot.send(reply).unwrap();
        });
        format!("{flushed:?}")
    }
}

// RV-259 rows 「ACK RPC 응답 대기 중」 and 「End 뒤 늦은 ACK 응답」, RV-264
// `Ended` row: End read while the only ACK reply is pending counts the record
// unknown; the late reply changes nothing; then next/handoff/flush/acknowledged.
#[test]
fn end_while_an_ack_reply_is_pending_freezes_the_counts() {
    paused().block_on(async {
        let mut s = script(true);
        let mut records = s.records(2).await;
        let second = records.pop().unwrap();
        let (handed, _) = s.handoff(records.pop().unwrap()).await;
        assert_eq!(handed, Ok(()));
        let (n, reply) = s.rpc().await;
        assert_eq!(n, 1);
        // The server applied it, so its own count has no unacked copy.
        s.send(end(wire::END_SHUTDOWN, 0, 0));
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 0, 1));
        // The RPC was abandoned at End: its late success is not counted, also
        // when its task completes on another worker right after End was read.
        let _ = reply.send(Ok(()));
        tokio::task::yield_now().await;
        s.sub.confirmed.fetch_add(1, Ordering::Relaxed);
        assert_eq!(s.sub.acknowledged(), 0);
        // The EOF after End is read by the next call (REV-096 RV-387).
        s.eof();
        assert_eq!(s.next().await, "None");
        assert!(s.sub.stream.is_none());
        assert_eq!(s.next().await, "None");
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        // Not handed off before End: not in ack_unknown, consumer not called.
        let (late, called) = s.handoff(second).await;
        assert_eq!(late, Err(ClientError::Disconnected));
        assert!(!called);
        assert_eq!(s.sub.acknowledged() + 1, s.sub.handed);
    });
}

// RV-259 rows 「handoff했으나 ACK 미전송」 and 「handoff 전」: a queued ACK is
// unknown at End; a record received but not handed off is not counted.
#[test]
fn end_counts_queued_acks_but_not_records_never_handed_off() {
    paused().block_on(async {
        let mut s = script(true);
        let mut records = s.records(3).await.into_iter();
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        let (_, first) = s.rpc().await;
        // An RPC is outstanding, so the second ACK only queues.
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        assert_eq!(s.sub.acks.len(), 1);
        first.send(Ok(())).unwrap();
        s.settle().await;
        s.send(end(wire::END_LEASE, 1, 1));
        // `next` sends the queued ACK as the pipeline is idle, then reads End
        // while that reply is pending.
        assert_eq!(s.next().await, ended(EndReason::Lease, 1, 1, 1));
        assert_eq!(s.sub.acknowledged(), 1);
        let (n, _late) = s.rpc().await;
        assert_eq!(n, 1);
        // The third record was never handed off.
        let (third, called) = s.handoff(records.next().unwrap()).await;
        assert_eq!((third, called), (Err(ClientError::Disconnected), false));
    });
}

// Every ACK confirmed before End: ack_unknown 0, flush Ok, the invariant.
#[test]
fn end_after_every_ack_was_confirmed_leaves_nothing_unknown() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(Ok(())).unwrap();
        s.settle().await;
        s.send(end(wire::END_SHUTDOWN, 0, 0));
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 0, 0));
        assert_eq!(s.sub.acknowledged(), 1);
        assert_eq!(s.sub.flush(&s.cancel).await, Ok(()));
    });
}

// 「한 next()에서 ACK 실패와 End가 함께 준비」 with a Gone failure, and a
// heartbeat before End: the ACK result is observed first, the Gone is absorbed
// into End, and the heartbeat is not reported.
#[test]
fn a_gone_reply_and_end_both_ready_yield_end() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        s.send(frame(wire::KIND_HEARTBEAT));
        s.send(end(wire::END_MARKER_OVERFLOW, 0, 1));
        assert_eq!(s.next().await, ended(EndReason::MarkerOverflow, 0, 1, 1));
        assert_eq!(s.sub.acknowledged(), 0);
    });
}

// The same with a failure other than Gone (here an RPC timeout, as a lost
// reply surfaces): AcknowledgementUnknown, no End, and it stays.
#[test]
fn a_non_gone_reply_before_end_fails_without_end() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply
            .send(Err(ClientError::Remote(RemoteError::TimedOut)))
            .unwrap();
        s.settle().await;
        s.send(end(wire::END_SHUTDOWN, 0, 1));
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
    });
}

// RV-259 row 「묶음 ACK 부분 반영 뒤 Gone」 and RV-264 「flush()가 Gone을 먼저
// 받은 뒤 next()의 End」: the whole batch is unknown, the server's count only
// the part it could not apply; flush reports at once and the stream stays.
#[test]
fn a_batch_refused_as_gone_through_flush_is_unknown_as_a_whole() {
    paused().block_on(async {
        let mut s = script(true);
        let mut records = s.records(3).await.into_iter();
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        let (_, first) = s.rpc().await;
        for record in records.by_ref().take(2) {
            assert_eq!(s.handoff(record).await.0, Ok(()));
        }
        first.send(Ok(())).unwrap();
        s.settle().await;
        assert_eq!(
            s.flush_answering(2, gone()).await,
            "Err(AcknowledgementUnknown)"
        );
        assert!(s.sub.stream.is_some(), "a Gone refusal keeps the stream");
        // Again at once: no new RPC, no wait.
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        assert!(s.acks.try_recv().is_err());
        s.send(end(wire::END_SHUTDOWN, 0, 1));
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 1, 2));
        assert_eq!(s.sub.acknowledged() + 2, 3);
    });
}

// RV-264 `AckGone` rows for handoff: the call that observes Gone reports
// unknown without closing; a later handoff still delivers the data but sends
// no ACK, and that record is in End's ack_unknown.
#[test]
fn handoff_after_gone_delivers_without_an_ack() {
    paused().block_on(async {
        let mut s = script(true);
        let mut records = s.records(3).await.into_iter();
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        // This handoff queues its ACK, then observes the Gone.
        let (observed, called) = s.handoff(records.next().unwrap()).await;
        assert_eq!(
            (observed, called),
            (Err(ClientError::AcknowledgementUnknown), true)
        );
        assert!(s.sub.stream.is_some());
        let (later, called) = s.handoff(records.next().unwrap()).await;
        assert_eq!(
            (later, called),
            (Err(ClientError::AcknowledgementUnknown), true)
        );
        assert!(s.acks.try_recv().is_err(), "no ACK after Gone");
        s.send(end(wire::END_SHUTDOWN, 0, 1));
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 1, 3));
    });
}

// RV-264: EOF after a Gone refusal, with no End, fails and stays failed.
#[test]
fn eof_after_gone_fails() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        s.eof();
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert_eq!(s.next().await, "AcknowledgementUnknown");
    });
}

// RV-264: a failure other than Gone observed by flush closes the stream; the
// End already sent is never read.
#[test]
fn a_non_gone_failure_through_flush_closes_without_end() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        s.send(end(wire::END_SHUTDOWN, 0, 1));
        reply
            .send(Err(ClientError::Remote(RemoteError::Transport)))
            .unwrap();
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        assert!(s.sub.stream.is_none());
        assert_eq!(s.next().await, "AcknowledgementUnknown");
    });
}

// RV-267: the AckGone deadline is first Gone + timeout and is not extended by
// events `next` returns meanwhile. End read before it is End; once it passed,
// acknowledged() changes nothing and the next call fails without reading.
#[test]
fn the_ack_gone_deadline_is_fixed_at_the_first_gone() {
    paused().block_on(async {
        for end_at in [4, 5] {
            let mut s = script(true);
            let record = s.records(1).await.pop().unwrap();
            assert_eq!(s.handoff(record).await.0, Ok(()));
            let (_, reply) = s.rpc().await;
            reply.send(gone()).unwrap();
            s.settle().await;
            let gone_at = tokio::time::Instant::now();
            assert_eq!(
                s.sub.flush(&s.cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );
            tokio::time::advance(Duration::from_secs(3)).await;
            s.send(marker(1, false, &[4]));
            assert_eq!(s.next().await, "Epoch(1, false, [4])");
            tokio::time::advance(Duration::from_secs(end_at - 3)).await;
            assert_eq!(s.sub.acknowledged(), 0);
            s.send(end(wire::END_SHUTDOWN, 0, 1));
            let expected = if end_at < 5 {
                ended(EndReason::Shutdown, 0, 1, 1)
            } else {
                "AcknowledgementUnknown".into()
            };
            assert_eq!(s.next().await, expected, "End read at +{end_at} s");
            assert_eq!(gone_at.elapsed(), Duration::from_secs(end_at));
        }
    });
}

// RV-267: a later Gone refusal (another ACK RPC) does not move the deadline.
#[test]
fn a_second_gone_does_not_move_the_ack_gone_deadline() {
    paused().block_on(async {
        let mut s = script(true);
        let mut records = s.records(2).await.into_iter();
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
        // Send the queued ACK as a second RPC while the first is pending.
        s.sub.send_acks().await.unwrap();
        let (_, first) = s.rpc().await;
        let (_, second) = s.rpc().await;
        first.send(gone()).unwrap();
        s.settle().await;
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        tokio::time::advance(Duration::from_secs(3)).await;
        second.send(gone()).unwrap();
        s.settle().await;
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        tokio::time::advance(Duration::from_secs(2)).await;
        s.send(end(wire::END_SHUTDOWN, 0, 2));
        assert_eq!(s.next().await, "AcknowledgementUnknown");
    });
}

// RV-267: once the AckGone deadline passed, handoff and flush fail the
// subscription without reading or delivering: the consumer is not called.
#[test]
fn handoff_and_flush_after_the_ack_gone_deadline_fail() {
    paused().block_on(async {
        for flush_first in [true, false] {
            let mut s = script(true);
            let mut records = s.records(2).await.into_iter();
            assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
            let (_, reply) = s.rpc().await;
            reply.send(gone()).unwrap();
            s.settle().await;
            assert_eq!(
                s.sub.flush(&s.cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );
            tokio::time::advance(TIMEOUT).await;
            if flush_first {
                assert_eq!(
                    s.sub.flush(&s.cancel).await,
                    Err(ClientError::AcknowledgementUnknown)
                );
            } else {
                let (late, called) = s.handoff(records.next().unwrap()).await;
                assert_eq!(
                    (late, called),
                    (Err(ClientError::AcknowledgementUnknown), false)
                );
            }
            assert_eq!(s.sub.phase, Phase::Failed);
            assert!(s.sub.stream.is_none());
        }
    });
}

// RV-269: `next` itself observes the first Gone mid-wait. Its own timeout ends
// first (retryable TimedOut, still AckGone); a later call gets End that comes
// between the two deadlines, or fails at the AckGone deadline without one.
#[test]
fn a_call_timeout_before_the_ack_gone_deadline_is_retryable() {
    paused().block_on(async {
        for end_comes in [true, false] {
            let mut s = script(true);
            let record = s.records(1).await.pop().unwrap();
            assert_eq!(s.handoff(record).await.0, Ok(()));
            let (_, reply) = s.rpc().await;
            let start = tokio::time::Instant::now();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(4)).await;
                reply.send(gone()).unwrap();
            });
            assert_eq!(s.next().await, "Remote(TimedOut)");
            assert_eq!(start.elapsed(), TIMEOUT);
            assert!(matches!(s.sub.phase, Phase::AckGone { .. }));
            tokio::time::advance(Duration::from_secs(1)).await;
            if end_comes {
                let frames = s.frames.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    frames.send(Ok(end(wire::END_SHUTDOWN, 0, 1))).unwrap();
                });
                assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 1, 1));
                assert_eq!(start.elapsed(), Duration::from_secs(7));
            } else {
                assert_eq!(s.next().await, "AcknowledgementUnknown");
                assert_eq!(start.elapsed(), Duration::from_secs(9));
            }
        }
    });
}

// RV-269 ③: a call starting at the first Gone has both deadlines at the same
// instant; the AckGone deadline wins, so it fails instead of TimedOut.
#[test]
fn equal_deadlines_fail_instead_of_timing_out() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        let start = tokio::time::Instant::now();
        assert_eq!(
            s.sub.flush(&s.cancel).await,
            Err(ClientError::AcknowledgementUnknown)
        );
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert_eq!(start.elapsed(), TIMEOUT);
    });
}

// Markers between records keep their place; a multi-chunk record right before
// End arrives whole, then End.
#[test]
fn markers_and_a_multi_chunk_record_come_in_stream_order_before_end() {
    paused().block_on(async {
        let mut s = script(true);
        s.send(marker(0, true, &[]));
        s.send(chunk(1));
        s.send(marker(1, false, &[2, 0]));
        let data = [1, 2, 3, 4];
        s.send(fragment(2, &data, 0, 2));
        s.send(fragment(2, &data, 2, 2));
        s.send(end(wire::END_SHUTDOWN, 0, 0));
        assert_eq!(s.next().await, "Epoch(0, true, [])");
        assert_eq!(s.next().await, "Record");
        assert_eq!(s.next().await, "Epoch(1, false, [2, 0])");
        assert_eq!(s.next().await, "Record");
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 0, 0));
        s.eof();
        assert_eq!(s.next().await, "None");
    });
}

// A plain subscription (Off, or Preferred on a server without markers) treats
// marker, heartbeat and End frames as corrupt, as before.
#[test]
fn a_plain_subscription_rejects_marker_frames() {
    paused().block_on(async {
        for kind in [wire::KIND_MARKER, wire::KIND_HEARTBEAT, wire::KIND_END] {
            let mut s = script(false);
            let mut sent = frame(kind);
            sent.marker = marker(0, true, &[]).marker;
            sent.end = end(wire::END_SHUTDOWN, 0, 0).end;
            s.send(sent);
            assert_eq!(s.next().await, "Remote(Corrupt)", "kind {kind}");
        }
    });
}

// A Gone refusal on a plain subscription still fails it at once.
#[test]
fn gone_on_a_plain_subscription_closes_it() {
    paused().block_on(async {
        let mut s = script(false);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert!(s.sub.stream.is_none());
    });
}

// Malformed marker and End frames are corrupt: a boundary that is not 12 B
// per producer or not in producer order, a missing body, an unknown reason.
#[test]
fn malformed_marker_and_end_frames_are_corrupt() {
    paused().block_on(async {
        let mut short = marker(1, true, &[3]);
        short.marker.as_mut().unwrap().boundary.pop();
        let mut swapped = marker(1, true, &[3, 4]);
        swapped.marker.as_mut().unwrap().boundary[0] = 1;
        for bad in [
            short,
            swapped,
            frame(wire::KIND_MARKER),
            frame(wire::KIND_END),
            end(0, 0, 0),
            end(5, 0, 0),
        ] {
            let mut s = script(true);
            s.send(bad.clone());
            assert_eq!(s.next().await, "Remote(Corrupt)", "{bad:?}");
        }
    });
}

// Each End reason code maps to its EndReason.
#[test]
fn end_reason_codes_map_one_to_one() {
    for (code, reason) in [
        (wire::END_SHUTDOWN, EndReason::Shutdown),
        (wire::END_MARKER_OVERFLOW, EndReason::MarkerOverflow),
        (wire::END_LIMIT, EndReason::Limit),
        (wire::END_LEASE, EndReason::Lease),
    ] {
        assert_eq!(end_reason(code), Ok(reason));
    }
}

// The handshake answer against the requested mode (MS-013 §5.6 wire): an old
// server never sends the flag.
#[test]
fn the_handshake_answer_is_checked_against_the_mode() {
    use EpochMarkers::*;
    let unsupported = Err(ClientError::Remote(RemoteError::Unsupported));
    let corrupt = Err(ClientError::Remote(RemoteError::Corrupt));
    for (mode, granted, expected) in [
        (Off, false, Ok(false)),
        (Off, true, corrupt),
        (Preferred, false, Ok(false)),
        (Preferred, true, Ok(true)),
        (Required, false, unsupported),
        (Required, true, Ok(true)),
    ] {
        assert_eq!(granted_markers(mode, granted), expected, "{mode:?}");
    }
}

// Wait until the ACK RPC at `index` has finished (no clock movement).
async fn finished(s: &Script, index: usize) {
    while !s.sub.in_flight[index].is_finished() {
        tokio::task::yield_now().await;
    }
}
// Two ACK RPCs in flight: hand off two records and send the second ACK as its
// own RPC while the first is pending. Returns both reply slots.
async fn two_rpcs(s: &mut Script) -> (Reply, Reply) {
    let mut records = s.records(2).await.into_iter();
    assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
    assert_eq!(s.handoff(records.next().unwrap()).await.0, Ok(()));
    s.sub.send_acks().await.unwrap();
    let (_, first) = s.rpc().await;
    let (_, second) = s.rpc().await;
    (first, second)
}

// REV-096 RV-384: a failed ACK RPC that finished behind one still pending is
// observed before End (plain: before the next frame). A Gone there is
// absorbed into End.
#[test]
fn a_finished_failure_behind_a_pending_rpc_comes_before_end() {
    paused().block_on(async {
        for (markers, failure, expected) in [
            (
                true,
                Err(ClientError::Remote(RemoteError::Transport)),
                "AcknowledgementUnknown".to_string(),
            ),
            (true, gone(), ended(EndReason::Shutdown, 0, 2, 2)),
            (
                false,
                Err(ClientError::Remote(RemoteError::Transport)),
                "AcknowledgementUnknown".to_string(),
            ),
        ] {
            let mut s = script(markers);
            let (_first, second) = two_rpcs(&mut s).await;
            second.send(failure).unwrap();
            finished(&s, 1).await;
            s.send(if markers {
                end(wire::END_SHUTDOWN, 0, 2)
            } else {
                chunk(3)
            });
            assert_eq!(s.next().await, expected, "markers {markers}, {failure:?}");
        }
    });
}

// REV-096 RV-384: the ACK RPC fails while `next` is already waiting, and End
// arrives before `next` is polled again: the ACK result still comes first.
#[test]
fn an_ack_failure_that_lands_with_end_during_a_wait_comes_first() {
    paused().block_on(async {
        for (failure, expected) in [
            (
                Err(ClientError::Remote(RemoteError::Transport)),
                "AcknowledgementUnknown".to_string(),
            ),
            (gone(), ended(EndReason::Shutdown, 0, 1, 1)),
        ] {
            let mut s = script(true);
            let record = s.records(1).await.pop().unwrap();
            assert_eq!(s.handoff(record).await.0, Ok(()));
            let (_, reply) = s.rpc().await;
            let Script {
                sub,
                frames,
                cancel,
                ..
            } = &mut s;
            let mut waiting = std::pin::pin!(sub.next(cancel));
            let first = std::future::poll_fn(|cx| Poll::Ready(waiting.as_mut().poll(cx))).await;
            assert!(first.is_pending());
            reply.send(failure).unwrap();
            frames.send(Ok(end(wire::END_SHUTDOWN, 0, 1))).unwrap();
            // Let the RPC task finish before the wait is polled again.
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            assert_eq!(show(waiting.await), expected, "{failure:?}");
        }
    });
}

// REV-096 RV-385: with four ACK RPCs pending and a fifth ACK due, `next` does
// not wait for window room: the End already sent is read at once and every
// handoff is unknown.
#[test]
fn a_full_ack_window_does_not_hold_back_end() {
    paused().block_on(async {
        let mut s = script(true);
        let records = s.records(5).await;
        let mut replies = Vec::new();
        for (index, record) in records.into_iter().enumerate() {
            assert_eq!(s.handoff(record).await.0, Ok(()));
            if index < 4 {
                s.sub.send_acks().await.unwrap();
                replies.push(s.rpc().await.1);
            }
        }
        assert_eq!((s.sub.in_flight.len(), s.sub.acks.len()), (4, 1));
        tokio::time::advance(ACK_DELAY).await;
        s.send(end(wire::END_SHUTDOWN, 0, 5));
        let start = tokio::time::Instant::now();
        assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 5, 5));
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert!(s.acks.try_recv().is_err(), "no fifth RPC");
    });
}

// An ACK RPC that finishes while later ACKs are queued and no frame arrives
// (the server's window is full) is observed at once: the queued ACKs go out
// then, not when the ACK delay ends, and a failure is reported then too.
#[test]
fn a_finished_ack_rpc_is_observed_while_queued_acks_wait() {
    paused().block_on(async {
        for (reply, fails) in [
            (Ok(()), false),
            (Err(ClientError::Remote(RemoteError::Transport)), true),
        ] {
            let mut s = script(false);
            for record in s.records(3).await {
                assert_eq!(s.handoff(record).await.0, Ok(()));
            }
            let (n, first) = s.rpc().await;
            assert_eq!((n, s.sub.acks.len()), (1, 2));
            let start = tokio::time::Instant::now();
            let Script {
                sub, acks, cancel, ..
            } = &mut s;
            let (event, second) = tokio::join!(sub.next(cancel), async {
                first.send(reply).unwrap();
                if fails {
                    return None;
                }
                let (n, slot) = acks.recv().await.unwrap();
                let waited = start.elapsed();
                slot.send(Err(ClientError::Remote(RemoteError::Transport)))
                    .unwrap();
                Some((n, waited))
            });
            assert_eq!(show(event), "AcknowledgementUnknown");
            assert_eq!(start.elapsed(), Duration::ZERO, "fails: {fails}");
            assert_eq!(second, (!fails).then_some((2, Duration::ZERO)));
        }
    });
}

// REV-096 RV-386: `next` itself observes the first Gone at the instant it
// starts, so both deadlines are equal: it fails at that instant, not TimedOut.
#[test]
fn a_gone_observed_by_next_at_its_start_fails_at_the_equal_deadline() {
    paused().block_on(async {
        let mut s = script(true);
        let record = s.records(1).await.pop().unwrap();
        assert_eq!(s.handoff(record).await.0, Ok(()));
        let (_, reply) = s.rpc().await;
        reply.send(gone()).unwrap();
        s.settle().await;
        let start = tokio::time::Instant::now();
        assert_eq!(s.next().await, "AcknowledgementUnknown");
        assert_eq!(start.elapsed(), TIMEOUT);
        assert_eq!(s.sub.phase, Phase::Failed);
    });
}

// REV-096 RV-387: a marker stream that ends without End is a transport
// failure (no handoff pending); after End, an error status instead of the
// EOF reads as its status does anywhere (once), a further frame is Corrupt
// once, then None; End's counts stay.
#[test]
fn a_marker_stream_must_end_with_end_then_eof() {
    paused().block_on(async {
        let mut s = script(true);
        s.send(marker(0, true, &[]));
        s.eof();
        assert_eq!(s.next().await, "Epoch(0, true, [])");
        assert_eq!(s.next().await, "Remote(Transport)");

        // After End, an error status reads as it would before End (REV-096
        // follow-up: a reset is a transport error, the server's own status
        // keeps its meaning); only a frame there breaks the protocol.
        for (after, read) in [
            (
                Err(tonic::Status::internal("connection reset")),
                "Remote(Transport)",
            ),
            (
                Err(tonic::Status::not_found("subscription gone")),
                "Remote(Gone)",
            ),
            (Ok(marker(1, false, &[])), "Remote(Corrupt)"),
        ] {
            let mut s = script(true);
            let record = s.records(1).await.pop().unwrap();
            assert_eq!(s.handoff(record).await.0, Ok(()));
            let (_, reply) = s.rpc().await;
            reply.send(Ok(())).unwrap();
            s.settle().await;
            s.send(end(wire::END_SHUTDOWN, 0, 0));
            s.frames.send(after).unwrap();
            assert_eq!(s.next().await, ended(EndReason::Shutdown, 0, 0, 0));
            assert_eq!(s.next().await, read);
            assert_eq!(s.next().await, "None");
            assert_eq!(s.sub.acknowledged(), 1);
            assert_eq!(s.sub.flush(&s.cancel).await, Ok(()));
        }

        // The EOF after End not here yet: a retryable local wait.
        let mut s = script(true);
        s.send(end(wire::END_LEASE, 0, 0));
        assert_eq!(s.next().await, ended(EndReason::Lease, 0, 0, 0));
        assert_eq!(s.next().await, "Remote(TimedOut)");
        s.eof();
        assert_eq!(s.next().await, "None");
    });
}
