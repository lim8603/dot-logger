use super::{
    RemoteHub,
    hub::{Event, Subscription},
    types::*,
    wire,
};
use std::{
    convert::Infallible,
    future::Future,
    net::SocketAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
};
use tonic::{
    Request, Response, Status,
    codegen::{BoxFuture, Service, http, tokio_stream::Stream},
    transport::{
        Server,
        server::{Connected, TcpConnectInfo},
    },
};

/// Explicitly bound gRPC server. The host supplies and owns the Tokio runtime.
/// Dropping/cancelling serve closes subscriptions but never cancels actual host IO.
pub struct RemoteServer {
    listener: TcpListener,
    builder: Server,
    hub: RemoteHub,
    security: Arc<Security>,
}
struct Security {
    anonymous: bool,
    tokens: Vec<Credential>,
}
// Normalize stored secrets once; comparison never loops over their actual length.
// This protects the comparison primitive, not the timing of the entire RPC.
struct Credential {
    bytes: [u8; 256],
    length: u16,
    permission: Permission,
}
impl From<AccessToken> for Credential {
    fn from(token: AccessToken) -> Self {
        let mut bytes = [0u8; 256];
        bytes[..token.value.len()].copy_from_slice(token.value.as_bytes());
        Self {
            bytes,
            length: token.value.len() as u16,
            permission: token.permission,
        }
    }
}
impl Credential {
    fn matches(&self, supplied: &[u8]) -> bool {
        // The peer already knows its own supplied length. Stored length is secret.
        if supplied.len() > 256 {
            return false;
        }
        let mut padded = [0u8; 256];
        padded[..supplied.len()].copy_from_slice(supplied);
        bool::from(self.bytes.ct_eq(&padded) & self.length.ct_eq(&(supplied.len() as u16)))
    }
}
impl Security {
    fn check<T>(&self, request: &Request<T>, manage: bool) -> Result<SocketAddr, RemoteError> {
        let peer = request.remote_addr().ok_or(RemoteError::PermissionDenied)?;
        let supplied = request.metadata().contains_key("authorization");
        let token = request
            .metadata()
            .get("authorization")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "));
        let permission = token.and_then(|value| {
            self.tokens
                .iter()
                .find(|t| t.matches(value.as_bytes()))
                .map(|t| t.permission)
        });
        match permission {
            Some(Permission::Manage) => Ok(peer),
            Some(Permission::Read) if !manage => Ok(peer),
            None if !supplied && self.anonymous && !manage => Ok(peer),
            _ => Err(RemoteError::PermissionDenied),
        }
    }
}
fn status(e: RemoteError) -> Status {
    match e {
        RemoteError::Version => Status::failed_precondition(e.to_string()),
        RemoteError::InvalidInput => Status::invalid_argument(e.to_string()),
        RemoteError::Corrupt => Status::data_loss(e.to_string()),
        RemoteError::Limit => Status::resource_exhausted(e.to_string()),
        RemoteError::PermissionDenied => Status::permission_denied(e.to_string()),
        RemoteError::TimedOut => Status::deadline_exceeded(e.to_string()),
        RemoteError::Unsupported => Status::unimplemented(e.to_string()),
        RemoteError::Gone => Status::not_found(e.to_string()),
        RemoteError::Conflict => Status::aborted(e.to_string()),
        // Shared gRPC codes carry a fixed reason so clients never read a busy
        // revision as transport loss or a restart requirement as a version skew.
        RemoteError::Busy => reasoned(tonic::Code::Unavailable, e, "busy"),
        RemoteError::RestartRequired => {
            reasoned(tonic::Code::FailedPrecondition, e, "restart_required")
        }
        _ => Status::unavailable(e.to_string()),
    }
}
/// Fixed metadata key for reasons that share a gRPC code with another failure.
pub const REASON_KEY: &str = "dot-logger-reason";
fn reasoned(code: tonic::Code, e: RemoteError, reason: &'static str) -> Status {
    let mut metadata = tonic::metadata::MetadataMap::new();
    metadata.insert(
        REASON_KEY,
        tonic::metadata::MetadataValue::from_static(reason),
    );
    Status::with_metadata(code, e.to_string(), metadata)
}
impl RemoteServer {
    /// Bind only after explicit enable, security validation and TLS parsing.
    pub async fn bind(mut config: ServerConfig, hub: RemoteHub) -> Result<Self, RemoteError> {
        if !config.enabled {
            return Err(RemoteError::Disabled);
        }
        config.validate()?;
        let mut builder = Server::builder();
        if let Some(tls) = config.tls.take() {
            builder = builder
                .tls_config(tonic::transport::ServerTlsConfig::new().identity(
                    tonic::transport::Identity::from_pem(tls.certificate, tls.private_key),
                ))
                .map_err(|_| RemoteError::InvalidInput)?;
        }
        let security = Arc::new(Security {
            anonymous: config.address.ip().is_loopback() && config.anonymous_loopback_read,
            tokens: config.tokens.into_iter().map(Credential::from).collect(),
        });
        let listener = TcpListener::bind(config.address)
            .await
            .map_err(|_| RemoteError::Transport)?;
        Ok(Self {
            listener,
            builder,
            hub,
            security,
        })
    }
    /// Actual bound address, including an OS-selected ephemeral port.
    pub fn local_addr(&self) -> Result<SocketAddr, RemoteError> {
        self.listener
            .local_addr()
            .map_err(|_| RemoteError::Transport)
    }
    /// Serve until host shutdown. No detached application worker is created.
    ///
    /// On a current-thread runtime, build it with `event_interval(1)` as the
    /// default `Logger` does. With Tokio's default of 61 a server busy sending
    /// leaves arrived ACKs unread for milliseconds, and a subscriber whose
    /// window fills up meanwhile gets a Gap.
    ///
    /// Returns only after every server-side request and stream task has dropped
    /// its hub handle; host-owned commands keep theirs until the host drops them.
    pub async fn serve(self, shutdown: impl Future<Output = ()> + Send) -> Result<(), RemoteError> {
        struct Close(RemoteHub);
        impl Drop for Close {
            fn drop(&mut self) {
                self.0.close();
            }
        }
        let _close = Close(self.hub.clone());
        let limits = &self.hub.shared.limits;
        let incoming = Incoming::new(self.listener, limits.connections);
        // Never sent on: recv() ends once the last server-side clone is dropped.
        let (drain, mut drained) = mpsc::channel(1);
        let service = RpcService {
            hub: self.hub.clone(),
            security: self.security,
            _drain: drain,
        };
        let close_hub = self.hub.clone();
        let served = self
            .builder
            .concurrency_limit_per_connection(limits.commands)
            .max_concurrent_streams((limits.commands + limits.subscriptions) as u32)
            .initial_stream_window_size(limits.message_bytes.min(1024 * 1024) as u32)
            .initial_connection_window_size((limits.message_bytes * 2).min(2 * 1024 * 1024) as u32)
            .http2_adaptive_window(Some(false))
            .http2_max_header_list_size(8192)
            .http2_max_pending_accept_reset_streams(Some(32))
            .max_frame_size(Some(16384))
            .max_connection_age(Duration::from_secs(86400))
            .serve_with_incoming_shutdown(service, incoming, async move {
                shutdown.await;
                close_hub.close();
            })
            .await
            .map_err(|_| RemoteError::Transport);
        // Hyper runs each HTTP/2 stream on its own task, which may still hold
        // the hub reservation after the connection future tonic awaits ends.
        if served.is_ok() {
            let _ = drained.recv().await;
        }
        served
    }
}
/// The single-thread runtime the default `Logger` serves on.
///
/// It looks for arrived bytes after every task it runs. By default a runtime
/// that never idles looks only every 61 tasks; while the server was sending a
/// steady stream that left ACKs unread for about 3 ms, and the subscriber's
/// window filled up meanwhile.
pub(crate) fn serving_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .event_interval(1)
        .build()
}
struct LimitedIo {
    stream: TcpStream,
    _permit: OwnedSemaphorePermit,
}
impl Connected for LimitedIo {
    type ConnectInfo = TcpConnectInfo;
    fn connect_info(&self) -> Self::ConnectInfo {
        self.stream.connect_info()
    }
}
impl AsyncRead for LimitedIo {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}
impl AsyncWrite for LimitedIo {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }
    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[std::io::IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
    }
    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
struct Incoming {
    listener: TcpListener,
    permits: Arc<Semaphore>,
    retry: Pin<Box<tokio::time::Sleep>>,
    cooling: bool,
}
impl Incoming {
    fn new(listener: TcpListener, connections: usize) -> Self {
        Self {
            listener,
            permits: Arc::new(Semaphore::new(connections)),
            retry: Box::pin(tokio::time::sleep(Duration::ZERO)),
            cooling: false,
        }
    }
}
impl Stream for Incoming {
    type Item = Result<LimitedIo, std::io::Error>;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            if self.cooling {
                std::task::ready!(self.retry.as_mut().poll(cx));
                self.cooling = false;
            }
            match self.listener.poll_accept(cx) {
                Poll::Ready(Ok((stream, _))) => match self.permits.clone().try_acquire_owned() {
                    Ok(permit) => {
                        // Small frames and ACK replies must not wait for Nagle
                        // coalescing (EV-100, ADR-015); bulk rate is unchanged.
                        if let Err(error) = stream.set_nodelay(true) {
                            return Poll::Ready(Some(Err(error)));
                        }
                        return Poll::Ready(Some(Ok(LimitedIo {
                            stream,
                            _permit: permit,
                        })));
                    }
                    Err(_) => {
                        drop(stream);
                        // Preserve excess-connection rejection, but register a timer
                        // wake instead of continuously repolling a ready backlog.
                        self.retry
                            .as_mut()
                            .reset(tokio::time::Instant::now() + Duration::from_millis(10));
                        self.cooling = true;
                    }
                },
                Poll::Ready(Err(e)) => return Poll::Ready(Some(Err(e))),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}
#[derive(Clone)]
struct RpcService {
    hub: RemoteHub,
    security: Arc<Security>,
    _drain: mpsc::Sender<()>,
}
impl Service<http::Request<tonic::body::Body>> for RpcService {
    type Response = http::Response<tonic::body::Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;
    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }
    fn call(&mut self, request: http::Request<tonic::body::Body>) -> Self::Future {
        let method = request
            .uri()
            .path()
            .strip_prefix("/dot_logger.remote.v1.Logger/")
            .map(str::to_owned);
        let service = self.clone();
        let max = self.hub.shared.limits.message_bytes;
        Box::pin(async move {
            macro_rules! grpc {
                () => {
                    tonic::server::Grpc::new(tonic::codec::ProstCodec::default())
                        .max_decoding_message_size(max)
                        .max_encoding_message_size(max)
                };
            }
            match method.as_deref() {
                Some("Subscribe") => Ok(tonic::server::Grpc::new(SubscribeCodec { max })
                    .max_decoding_message_size(max)
                    .max_encoding_message_size(max)
                    .server_streaming(SubscribeRpc(service), request)
                    .await
                    .map(|body| tonic::body::Body::new(CopyData::new(body, max)))),
                Some("Ack") => Ok(grpc!().unary(AckRpc(service), request).await),
                Some(
                    name @ ("GetStatus" | "Query" | "ReadBlob" | "Replay" | "GetCompletion"
                    | "ApplyConfig" | "PlanCheck" | "RunCheck" | "Compare"),
                ) => Ok(grpc!()
                    .unary(
                        UnaryRpc {
                            service,
                            method: name.to_owned(),
                        },
                        request,
                    )
                    .await),
                _ => Ok(Status::unimplemented("unknown remote method").into_http()),
            }
        })
    }
}
/// Subscribe's codec (REV-095 RV-378): the default decoder and
/// [`SubscribeEncoder`].
struct SubscribeCodec {
    max: usize,
}
impl tonic::codec::Codec for SubscribeCodec {
    type Encode = wire::Frame;
    type Decode = wire::SubscribeRequest;
    type Encoder = SubscribeEncoder;
    type Decoder = <tonic::codec::ProstCodec<wire::Frame, wire::SubscribeRequest> as tonic::codec::Codec>::Decoder;
    fn encoder(&mut self) -> Self::Encoder {
        subscribe_encoder(self.max)
    }
    fn decoder(&mut self) -> Self::Decoder {
        tonic::codec::ProstCodec::<wire::Frame, wire::SubscribeRequest>::default().decoder()
    }
}
/// Subscribe's encoder (REV-095 RV-378). It joins ready frames up to
/// [`join_limit`] and reserves each frame's length before prost writes it.
/// With [`CopyData`] releasing every piece, its buffer is always its own block
/// again before the next piece, so it never grows past [`joining_block`] or
/// gets a second block: one stream holds the frame being encoded, this block,
/// the copy being filled and the copy HTTP/2 holds, within `send_share` in
/// `RemoteLimits::reservation`.
pub(super) struct SubscribeEncoder {
    max: usize,
}
impl tonic::codec::Encoder for SubscribeEncoder {
    type Item = wire::Frame;
    type Error = Status;
    fn encode(
        &mut self,
        item: Self::Item,
        dst: &mut tonic::codec::EncodeBuf<'_>,
    ) -> Result<(), Self::Error> {
        use prost::Message;
        dst.reserve(item.encoded_len());
        item.encode(dst)
            .map_err(|_| Status::internal("frame encoding"))
    }
    fn buffer_settings(&self) -> tonic::codec::BufferSettings {
        tonic::codec::BufferSettings::new(joining_block(self.max), join_limit(self.max))
    }
}
/// Bytes of ready frames the Subscribe encoder joins before it hands them on.
/// HTTP/2 writes each piece to the socket on its own, so handing on every
/// 4 KiB record alone cost more than all other work of the stream. Frames are
/// joined only while more are ready; none waits. The share of the message
/// size keeps [`joining_block`] and two pieces within `send_share`.
pub(super) fn join_limit(message_bytes: usize) -> usize {
    (32 * 1024).min(message_bytes.saturating_sub(1024) / 2)
}
/// The encoder's one block. It moves back to its start only when the piece
/// before covers what it holds, so it must take a piece in front that does not:
/// at most `join_limit + 4` bytes, then frames of `join_limit - 1`, and the
/// prefix (Tonic writes it before the message's own room is reserved) and
/// longest message on top.
pub(super) fn joining_block(message_bytes: usize) -> usize {
    join_limit(message_bytes)
        .saturating_mul(2)
        .saturating_add(message_bytes)
        .saturating_add(2 * GRPC_PREFIX)
}
/// gRPC's message prefix (compression flag and length).
const GRPC_PREFIX: usize = 5;
/// The Subscribe response body (REV-095 RV-378): DATA goes on as copies and the
/// encoder's piece is dropped before the next is asked for. Tonic cuts a piece
/// from its encoding buffer, sharing that block; while HTTP/2 held it, the next
/// frame needed a new block, which `bytes` sizes and grows by its own rules (up
/// to doubling, with a moving reallocation). The copy costs one `memcpy`.
///
/// The copies are whole HTTP/2 frames ([`frame_bytes`]) while more is ready.
/// What is left when nothing is goes at once.
///
/// The body also lets its connection run every [`YIELD_BYTES`]. Only here does
/// a yield reach HTTP/2: Tonic turns the stream's own `Pending` into a piece
/// while its buffer holds frames, and then asks for more at once.
pub(super) struct CopyData<B: tonic::codegen::Body> {
    body: Pin<Box<B>>,
    /// Bytes handed on since the last `Pending`.
    given: usize,
    /// Size of a whole piece.
    frame: usize,
    /// The part of the encoder's piece not copied yet.
    data: tonic::codegen::Bytes,
    /// The piece being filled.
    piece: Vec<u8>,
    /// The body ended and must not be asked again.
    done: bool,
    /// Trailers or an error, kept until the data before them is gone.
    last: Option<Result<http_body::Frame<tonic::codegen::Bytes>, B::Error>>,
}
/// Size of the pieces a Subscribe body hands on. HTTP/2 writes every DATA frame
/// to the socket on its own and splits what is longer than the peer's limit,
/// 16 KiB unless the peer asks for more, which Tonic's client does not. Joined
/// 4 KiB records ended a few hundred bytes past it, so every other write
/// carried only those. Smaller messages reserve less: two pieces stay within
/// what `send_share` counts for them.
pub(super) fn frame_bytes(message_bytes: usize) -> usize {
    (16 * 1024).min(join_limit(message_bytes).saturating_add(message_bytes / 2))
}
impl<B: tonic::codegen::Body> CopyData<B> {
    /// `max` is the longest message, as for [`subscribe_encoder`].
    pub(super) fn new(body: B, max: usize) -> Self {
        Self {
            body: Box::pin(body),
            given: 0,
            frame: frame_bytes(max),
            data: tonic::codegen::Bytes::new(),
            piece: Vec::new(),
            done: false,
            last: None,
        }
    }
    /// Move bytes of the encoder's piece into the piece being filled, and let
    /// go of the encoder's block with the last of them.
    fn fill(&mut self) {
        let count = self.data.len().min(self.frame - self.piece.len());
        if self.piece.capacity() - self.piece.len() < count {
            // A lone record or heartbeat takes only its own size.
            let short = self.piece.is_empty() && count < self.frame / 2;
            let room = if short { count } else { self.frame };
            self.piece.reserve_exact(room - self.piece.len());
        }
        let now = if count == self.data.len() {
            std::mem::take(&mut self.data)
        } else {
            self.data.split_to(count)
        };
        self.piece.extend_from_slice(&now);
    }
}
/// Bytes a Subscribe body gives in one go before it lets the connection run.
///
/// The body and its HTTP/2 connection are tasks of one thread. A body that
/// kept going while it had records left the connection neither writing nor
/// reading ACKs until about 400 KiB were queued. More bytes per go bring that
/// back; fewer cost a task switch each. Of 16, 32, 64 and 128 KiB this gave the
/// best throughput over 256 B, 4 KiB and 64 KiB records together.
pub(super) const YIELD_BYTES: usize = 64 * 1024;
impl<B> tonic::codegen::Body for CopyData<B>
where
    B: tonic::codegen::Body<Data = tonic::codegen::Bytes>,
    B::Error: Unpin,
{
    type Data = tonic::codegen::Bytes;
    type Error = B::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        if self.given >= YIELD_BYTES {
            self.given = 0;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        while self.piece.len() < self.frame {
            if !self.data.is_empty() {
                self.fill();
                continue;
            }
            if self.done || self.last.is_some() {
                break;
            }
            match self.body.as_mut().poll_frame(cx) {
                Poll::Ready(Some(Ok(frame))) => match frame.into_data() {
                    Ok(data) if data.is_empty() => {}
                    Ok(data) => self.data = data,
                    Err(trailers) => self.last = Some(Ok(trailers)),
                },
                Poll::Ready(Some(Err(error))) => self.last = Some(Err(error)),
                Poll::Ready(None) => self.done = true,
                Poll::Pending if self.piece.is_empty() => {
                    self.given = 0;
                    return Poll::Pending;
                }
                Poll::Pending => break,
            }
        }
        if self.piece.is_empty() {
            return Poll::Ready(self.last.take());
        }
        self.given += self.piece.len();
        let piece = std::mem::take(&mut self.piece);
        Poll::Ready(Some(Ok(http_body::Frame::data(piece.into()))))
    }
    fn is_end_stream(&self) -> bool {
        self.piece.is_empty()
            && self.data.is_empty()
            && self.last.is_none()
            && (self.done || self.body.is_end_stream())
    }
}
/// The Subscribe encoder for messages of at most `max` bytes.
pub(super) fn subscribe_encoder(max: usize) -> SubscribeEncoder {
    SubscribeEncoder { max }
}
struct UnaryRpc {
    service: RpcService,
    method: String,
}
impl tonic::server::UnaryService<wire::Request> for UnaryRpc {
    type Response = wire::Reply;
    type Future = BoxFuture<Response<Self::Response>, Status>;
    fn call(&mut self, request: Request<wire::Request>) -> Self::Future {
        let s = self.service.clone();
        let method = self.method.clone();
        Box::pin(async move {
            s.security
                .check(
                    &request,
                    matches!(method.as_str(), "ApplyConfig" | "RunCheck"),
                )
                .map_err(status)?;
            let max = s.hub.shared.limits.message_bytes;
            let native = request.into_inner().native(&method, max).map_err(status)?;
            let reply = s.hub.request(native).await.map_err(status)?;
            let wire = wire::Reply::native(reply, &method, max, 1000).map_err(status)?;
            Ok(Response::new(wire))
        })
    }
}
struct AckRpc(RpcService);
impl tonic::server::UnaryService<wire::AckRequest> for AckRpc {
    type Response = wire::Reply;
    type Future = BoxFuture<Response<Self::Response>, Status>;
    fn call(&mut self, request: Request<wire::AckRequest>) -> Self::Future {
        let s = self.0.clone();
        Box::pin(async move {
            let peer = s.security.check(&request, false).map_err(status)?;
            // The server-wide window bounds decoding; the subscription's own
            // window bounds the batch. Items settle in order and stop at the
            // first failure; earlier items stay acknowledged and later ones
            // remain pending until their TTL (ADR-015).
            let max = s.hub.shared.limits.subscription_records;
            let acks = request.into_inner().native(max).map_err(status)?;
            let _ack = crate::profiling::span(crate::profiling::Section::ServerAck);
            crate::profiling::add(crate::profiling::Counter::AckRequests, 1);
            crate::profiling::add(crate::profiling::Counter::AcksReceived, acks.len() as u64);
            s.hub.ack_batch(acks, peer).map_err(status)?;
            Ok(Response::new(wire::Reply {
                major: PROTOCOL_MAJOR,
                ..wire::Reply::default()
            }))
        })
    }
}
struct SubscribeRpc(RpcService);
impl tonic::server::ServerStreamingService<wire::SubscribeRequest> for SubscribeRpc {
    type Response = wire::Frame;
    type ResponseStream = SubscriptionStream;
    type Future = BoxFuture<Response<Self::ResponseStream>, Status>;
    fn call(&mut self, request: Request<wire::SubscribeRequest>) -> Self::Future {
        let s = self.0.clone();
        Box::pin(async move {
            let peer = s.security.check(&request, false).map_err(status)?;
            let r = request.into_inner();
            wire::version(r.major).map_err(status)?;
            let filter = SubscriptionFilter {
                channel: r.channel,
                minimum_level: wire::level(r.minimum_level).map_err(status)?,
                originals: r.originals,
                overflow: if r.disconnect {
                    OverflowPolicy::Disconnect
                } else {
                    OverflowPolicy::Gap
                },
            };
            let age = Duration::from_millis(r.age_ms);
            // MS-013 §5.6: markers, heartbeats and the End frame only on a
            // stream that asked for them; a hub without a switch (the legacy
            // tap) has none to give.
            let markers = match r.epoch_markers {
                wire::MARKERS_OFF => false,
                wire::MARKERS_PREFERRED => s.hub.has_switch(),
                wire::MARKERS_REQUIRED if s.hub.has_switch() => true,
                wire::MARKERS_REQUIRED => return Err(status(RemoteError::Unsupported)),
                _ => return Err(status(RemoteError::InvalidInput)),
            };
            let sub = s
                .hub
                .subscribe(
                    peer,
                    filter,
                    r.records as usize,
                    usize::try_from(r.bytes).map_err(|_| status(RemoteError::Limit))?,
                    age,
                    markers,
                )
                .map_err(status)?;
            Ok(Response::new(SubscriptionStream::new(
                sub,
                s._drain.clone(),
                age,
            )))
        })
    }
}
pub(super) struct SubscriptionStream {
    sub: Arc<Subscription>,
    _drain: mpsc::Sender<()>,
    started: bool,
    finished: bool,
    timer: Pin<Box<tokio::time::Sleep>>,
    age: Duration,
}
impl SubscriptionStream {
    /// Must run inside the runtime that polls it.
    pub(super) fn new(sub: Arc<Subscription>, drain: mpsc::Sender<()>, age: Duration) -> Self {
        Self {
            sub,
            _drain: drain,
            started: false,
            finished: false,
            timer: Box::pin(tokio::time::sleep(age)),
            age,
        }
    }
}
impl Drop for SubscriptionStream {
    fn drop(&mut self) {
        self.sub.close();
    }
}
impl Stream for SubscriptionStream {
    type Item = Result<wire::Frame, Status>;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.poll_frame(cx)
    }
}
impl SubscriptionStream {
    fn poll_frame(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<wire::Frame, Status>>> {
        if self.finished {
            return Poll::Ready(None);
        }
        if !self.started {
            self.started = true;
            let markers = self.sub.markers();
            return Poll::Ready(Some(Ok(wire::Frame::handshake(self.sub.id, markers))));
        }
        // A marker stream's timer is its next heartbeat: when it fires, the
        // second pass gives the heartbeat. Other streams end after `age`
        // without an event.
        for _ in 0..2 {
            let mut due = None;
            match self.sub.next_due(cx.waker(), &mut due) {
                Ok(Some(event)) => {
                    if !self.sub.markers() {
                        let age = self.age;
                        self.timer.as_mut().reset(tokio::time::Instant::now() + age);
                    }
                    return Poll::Ready(Some(Ok(match event {
                        Event::Chunk(c) => {
                            let _encode =
                                crate::profiling::span(crate::profiling::Section::ServerEncode);
                            wire::Frame::chunk(c)
                        }
                        Event::Gap {
                            subscription,
                            first,
                            last,
                        } => wire::Frame::gap(subscription, first, last),
                        Event::Marker {
                            subscription,
                            epoch,
                            enabled,
                            at_ns,
                            boundary,
                        } => wire::Frame::marker(subscription, epoch, enabled, at_ns, boundary),
                        Event::Heartbeat { subscription } => wire::Frame::heartbeat(subscription),
                        // The last frame; the stream then ends (EOF).
                        Event::End { subscription, end } => {
                            self.finished = true;
                            wire::Frame::end(subscription, end)
                        }
                    })));
                }
                Err(e) => {
                    self.finished = true;
                    return Poll::Ready(Some(Err(status(e))));
                }
                Ok(None) => {}
            }
            if self.sub.markers() {
                let Some(due) = due else {
                    return Poll::Pending;
                };
                self.timer
                    .as_mut()
                    .reset(tokio::time::Instant::from_std(due));
                if self.timer.as_mut().poll(cx).is_pending() {
                    return Poll::Pending;
                }
                continue;
            }
            if self.timer.as_mut().poll(cx).is_ready() {
                self.sub.close();
                self.finished = true;
                return Poll::Ready(Some(Err(status(RemoteError::TimedOut))));
            }
            return Poll::Pending;
        }
        // The timer fired twice without a heartbeat being due (the clocks
        // disagreed): wake again soon instead of spinning.
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod admission_tests {
    use super::*;
    #[cfg(not(miri))]
    use std::{
        future::poll_fn,
        sync::atomic::{AtomicUsize, Ordering},
        task::{Wake, Waker},
    };

    #[cfg(not(miri))]
    struct CountWake {
        count: AtomicUsize,
        parent: Waker,
    }
    #[cfg(not(miri))]
    impl Wake for CountWake {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.count.fetch_add(1, Ordering::Relaxed);
            self.parent.wake_by_ref();
        }
    }

    #[test]
    #[cfg(not(miri))]
    fn saturated_listener_waits_without_self_wake_and_recovers() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                let address = listener.local_addr().unwrap();
                let mut incoming = Incoming::new(listener, 1);
                let first_client = TcpStream::connect(address).await.unwrap();
                let first = poll_fn(|cx| Pin::new(&mut incoming).poll_next(cx))
                    .await
                    .unwrap()
                    .unwrap();
                let mut surplus = TcpStream::connect(address).await.unwrap();
                tokio::time::timeout(
                    Duration::from_secs(2),
                    poll_fn(|cx| {
                        let wake = Arc::new(CountWake {
                            count: AtomicUsize::new(0),
                            parent: cx.waker().clone(),
                        });
                        let waker = Waker::from(wake.clone());
                        let mut context = Context::from_waker(&waker);
                        assert!(Pin::new(&mut incoming).poll_next(&mut context).is_pending());
                        assert_eq!(
                            wake.count.load(Ordering::Relaxed),
                            0,
                            "admission must wait for an external event"
                        );
                        let mut bytes = [0u8; 1];
                        let mut buf = ReadBuf::new(&mut bytes);
                        match Pin::new(&mut surplus).poll_read(cx, &mut buf) {
                            Poll::Ready(Ok(())) if buf.filled().is_empty() => Poll::Ready(()),
                            Poll::Ready(result) => {
                                panic!("surplus connection was not closed: {result:?}")
                            }
                            Poll::Pending => Poll::Pending,
                        }
                    }),
                )
                .await
                .unwrap();
                assert_eq!(incoming.permits.available_permits(), 0);
                drop(first);
                let next_client = TcpStream::connect(address).await.unwrap();
                let next = tokio::time::timeout(
                    Duration::from_secs(2),
                    poll_fn(|cx| Pin::new(&mut incoming).poll_next(cx)),
                )
                .await
                .unwrap()
                .unwrap()
                .unwrap();
                assert_eq!(incoming.permits.available_permits(), 0);
                drop(next);
                assert_eq!(incoming.permits.available_permits(), 1);
                drop((first_client, surplus, next_client));
            });
    }

    /// One record leaves as frame head and payload. Unless the socket says it
    /// takes both in one write, HTTP/2 spends a system call on each.
    #[test]
    #[cfg(not(miri))]
    fn an_accepted_connection_writes_several_buffers_at_once() {
        serving_runtime().unwrap().block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let mut incoming = Incoming::new(listener, 1);
            let _client = TcpStream::connect(address).await.unwrap();
            let mut io = poll_fn(|cx| Pin::new(&mut incoming).poll_next(cx))
                .await
                .unwrap()
                .unwrap();
            assert!(io.is_write_vectored());
            let parts = [
                std::io::IoSlice::new(b"head"),
                std::io::IoSlice::new(b"payload"),
            ];
            let written = poll_fn(|cx| Pin::new(&mut io).poll_write_vectored(cx, &parts))
                .await
                .unwrap();
            assert_eq!(written, 11);
        });
    }

    /// Bytes that arrived are read although another task never lets the
    /// thread go idle: a server busy sending still sees the ACKs that open its
    /// window. Counts turns of the busy task, not time.
    #[test]
    #[cfg(not(miri))]
    fn a_busy_serving_thread_still_reads_what_arrived() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        const ROUNDS: usize = 10;
        serving_runtime().unwrap().block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let mut client = TcpStream::connect(address).await.unwrap();
            let (mut served, _) = listener.accept().await.unwrap();
            let read = Arc::new(AtomicUsize::new(0));
            let seen = read.clone();
            tokio::spawn(async move {
                while served.read_u8().await.is_ok() {
                    seen.fetch_add(1, Ordering::Relaxed);
                }
            });
            for round in 0..ROUNDS {
                client.write_all(b"a").await.unwrap();
                let read = read.clone();
                // A spawned task that is always ready again, so the runtime
                // never parks. Each turn lasts long enough for the loopback to
                // deliver.
                let mut turns = 0;
                let busy = tokio::spawn(poll_fn(move |cx| {
                    if read.load(Ordering::Relaxed) > round || turns >= 100 {
                        return Poll::Ready(turns);
                    }
                    turns += 1;
                    std::thread::sleep(Duration::from_millis(1));
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }));
                let turns = busy.await.unwrap();
                assert!(turns < 10, "round {round}: read after {turns} turns");
            }
        });
    }

    #[test]
    fn credential_comparison_rejects_length_padding_and_content_mismatches() {
        let token = AccessToken::new("test-only-read-credential".into(), Permission::Read).unwrap();
        let credential = Credential::from(token);
        assert!(credential.matches(b"test-only-read-credential"));
        for candidate in [
            &b""[..],
            &b"test-only-read-credentiaL"[..],
            &b"test-only-read-credentia"[..],
            &b"test-only-read-credential!"[..],
            &b"test-only-read-credential\0"[..],
            &[b'x'; 257][..],
        ] {
            assert!(!credential.matches(candidate));
        }
        let maximum =
            Credential::from(AccessToken::new("x".repeat(256), Permission::Manage).unwrap());
        assert!(maximum.matches(&[b'x'; 256]));
        assert!(!maximum.matches(&[b'x'; 255]));
        let minimum = Credential::from(AccessToken::new("x".repeat(16), Permission::Read).unwrap());
        assert!(minimum.matches(&[b'x'; 16]));
    }
}
