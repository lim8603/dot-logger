use crate::{
    Acknowledgement, Cancellation, ClientError, ClientReceiver, ConnectionId, PendingRecord,
    ReceiverConfig, codec, wire,
};
use dot_logger::{adapters::remote::*, capture::CapturedRecord, query::QueryBudget};
use std::{
    io,
    net::IpAddr,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};
use tonic::{
    client::Grpc,
    codegen::http::{Uri, uri::PathAndQuery},
    metadata::{Ascii, MetadataValue},
    transport::{Certificate, Channel, ClientTlsConfig, Endpoint},
};

/// Explicit remote endpoint and finite operation/codec limits. Deliberately not
/// Debug: the bearer token and CA bytes must not appear in diagnostics.
#[derive(Clone)]
pub struct RemoteConfig {
    /// Absolute HTTP(S) authority, with no userinfo, query or RPC path.
    pub endpoint: String,
    /// Optional 16..256 printable bearer credential; never logged.
    pub token: Option<String>,
    /// Explicit trusted CA PEM for HTTPS (mandatory for HTTPS).
    pub ca_certificate: Option<Vec<u8>>,
    /// Optional TLS certificate DNS identity, e.g. localhost for a fixture IP.
    pub tls_domain: Option<String>,
    /// Finite connect/RPC/next-call wait, up to one hour. A local `next` timeout
    /// leaves the subscription open; server lease expiry remains terminal.
    pub timeout: Duration,
    /// Encoded request/reply cap: 2048..=16 MiB; decode/runtime headroom is separate.
    pub message_bytes: usize,
}
impl RemoteConfig {
    /// The endpoint as `scheme://host:port` after the syntax check that
    /// [`RemoteClient::connect`] applies: http or https, a host, no userinfo,
    /// path or query. Safe to display. The loopback-only plaintext and TLS
    /// requirements are still checked when connecting.
    ///
    /// # Errors
    /// `InvalidInput` for an endpoint `connect` would reject by syntax.
    pub fn checked_endpoint(&self) -> Result<String, ClientError> {
        let (uri, https) = parse_endpoint(&self.endpoint)?;
        let host = uri
            .host()
            .ok_or(ClientError::Remote(RemoteError::InvalidInput))?;
        let host = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host.to_owned()
        };
        let port = uri.port_u16().unwrap_or(if https { 443 } else { 80 });
        Ok(format!(
            "{}://{host}:{port}",
            if https { "https" } else { "http" }
        ))
    }
    /// Bounded defaults; plaintext is permitted only for literal loopback IPs.
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            token: None,
            ca_certificate: None,
            tls_domain: None,
            timeout: Duration::from_secs(5),
            message_bytes: MAX_CHUNK_BYTES + 1024,
        }
    }
}
// Syntax shared by connect and checked_endpoint: an absolute http(s) URI with
// a host and optional port, no userinfo, and no path beyond "/" or query.
// Returns the URI and whether it is https.
fn parse_endpoint(endpoint: &str) -> Result<(Uri, bool), ClientError> {
    let invalid = || ClientError::Remote(RemoteError::InvalidInput);
    if endpoint.len() > 2048 {
        return Err(invalid());
    }
    let uri: Uri = endpoint.parse().map_err(|_| invalid())?;
    let https = match uri.scheme_str() {
        Some("http") => false,
        Some("https") => true,
        _ => return Err(invalid()),
    };
    let (Some(host), Some(authority)) = (uri.host(), uri.authority()) else {
        return Err(invalid());
    };
    // An out-of-range port parses as no port; check what follows the host.
    let port = authority.as_str().strip_prefix(host).ok_or_else(invalid)?;
    let port_ok = port.is_empty()
        || port.strip_prefix(':').is_some_and(|digits| {
            !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && digits.parse::<u16>().is_ok()
        });
    if !port_ok
        || authority.as_str().contains('@')
        || uri
            .path_and_query()
            .is_some_and(|p| !matches!(p.as_str(), "" | "/"))
    {
        return Err(invalid());
    }
    Ok((uri, https))
}
struct ConnectionState {
    closed: AtomicBool,
    read: Mutex<Option<Waker>>,
    write: Mutex<Option<Waker>>,
}
impl ConnectionState {
    fn new() -> Self {
        Self {
            closed: AtomicBool::new(false),
            read: Mutex::new(None),
            write: Mutex::new(None),
        }
    }
    fn close(&self) {
        self.closed.store(true, Ordering::Release);
        for slot in [&self.read, &self.write] {
            let wake = slot.lock().ok().and_then(|mut w| w.take());
            if let Some(w) = wake {
                w.wake();
            }
        }
    }
    fn register(&self, cx: &Context<'_>, writing: bool) -> io::Result<()> {
        let slot = if writing { &self.write } else { &self.read };
        *slot
            .lock()
            .map_err(|_| io::Error::other("connection state unavailable"))? =
            Some(cx.waker().clone());
        if self.closed.load(Ordering::Acquire) {
            Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "connection closed",
            ))
        } else {
            Ok(())
        }
    }
}
/// Reads the connection does in one go before the subscriber gets a turn.
///
/// The HTTP/2 connection reads until the socket is empty and only then sends.
/// With a server that keeps sending, that was up to Tokio's 128 reads, about
/// 500 KiB, during which the subscriber took no record and no ACK left; a
/// receive window of 128 records of 4 KiB filled up meanwhile and the server
/// reported a Gap. With 4 KiB records, 4 reads lost fewer than 8 or 16, and 2
/// no fewer than 4 for twice the task switches.
const READ_BURST: usize = 4;
struct ConnectionIo {
    stream: TcpStream,
    state: Arc<ConnectionState>,
    /// Reads since the socket was last found empty or the last yield.
    burst: usize,
}
impl ConnectionIo {
    fn new(stream: TcpStream, state: Arc<ConnectionState>) -> Self {
        Self {
            stream,
            state,
            burst: 0,
        }
    }
}
impl Drop for ConnectionIo {
    fn drop(&mut self) {
        self.state.close();
    }
}
impl AsyncRead for ConnectionIo {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Err(e) = self.state.register(cx, false) {
            return Poll::Ready(Err(e));
        }
        if self.burst >= READ_BURST {
            self.burst = 0;
            // `yield_now` wakes this task after the ready ones have run. Waking
            // it directly would queue it at once, and a current-thread runtime
            // runs the future given to `block_on`, often the subscriber, only
            // when its queue is empty (or every 61 tasks).
            let _ = std::pin::pin!(tokio::task::yield_now()).poll(cx);
            return Poll::Pending;
        }
        let before = buf.filled().len();
        let result = Pin::new(&mut self.stream).poll_read(cx, buf);
        self.burst = if result.is_ready() { self.burst + 1 } else { 0 };
        if matches!(&result, Poll::Ready(Err(_)))
            || (matches!(&result, Poll::Ready(Ok(()))) && buf.filled().len() == before)
        {
            self.state.close();
        }
        result
    }
}
impl AsyncWrite for ConnectionIo {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if let Err(e) = self.state.register(cx, true) {
            return Poll::Ready(Err(e));
        }
        let result = Pin::new(&mut self.stream).poll_write(cx, buf);
        if matches!(&result, Poll::Ready(Err(_))) {
            self.state.close();
        }
        result
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if let Err(e) = self.state.register(cx, true) {
            return Poll::Ready(Err(e));
        }
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
fn rpc_error(status: tonic::Status) -> ClientError {
    let reason = status
        .metadata()
        .get(dot_logger::adapters::remote::REASON_KEY)
        .and_then(|v| v.to_str().ok());
    ClientError::Remote(match (status.code(), reason) {
        (tonic::Code::Unavailable, Some("busy")) => RemoteError::Busy,
        (tonic::Code::FailedPrecondition, Some("restart_required")) => RemoteError::RestartRequired,
        (code, _) => code_error(code),
    })
}
fn code_error(code: tonic::Code) -> RemoteError {
    match code {
        tonic::Code::InvalidArgument => RemoteError::InvalidInput,
        tonic::Code::PermissionDenied | tonic::Code::Unauthenticated => {
            RemoteError::PermissionDenied
        }
        tonic::Code::ResourceExhausted => RemoteError::Limit,
        tonic::Code::OutOfRange => RemoteError::Limit,
        tonic::Code::DataLoss => RemoteError::Corrupt,
        tonic::Code::FailedPrecondition => RemoteError::Version,
        tonic::Code::DeadlineExceeded => RemoteError::TimedOut,
        tonic::Code::NotFound => RemoteError::Gone,
        tonic::Code::Unimplemented => RemoteError::Unsupported,
        tonic::Code::Aborted => RemoteError::Conflict,
        _ => RemoteError::Transport,
    }
}
fn auth<T>(body: T, token: &Option<MetadataValue<Ascii>>, timeout: Duration) -> tonic::Request<T> {
    let mut request = tonic::Request::new(body);
    if let Some(token) = token {
        request
            .metadata_mut()
            .insert("authorization", token.clone());
    }
    request.set_timeout(timeout);
    request
}
fn cap(grpc: Grpc<Channel>, max: usize) -> Grpc<Channel> {
    grpc.max_decoding_message_size(max)
        .max_encoding_message_size(max)
}
async fn unary(
    grpc: &mut Grpc<Channel>,
    token: &Option<MetadataValue<Ascii>>,
    timeout: Duration,
    path: &'static str,
    body: wire::Request,
) -> Result<wire::Reply, ClientError> {
    grpc.ready()
        .await
        .map_err(|_| ClientError::Remote(RemoteError::Transport))?;
    let reply: tonic::Response<wire::Reply> = grpc
        .unary(
            auth(body, token, timeout),
            PathAndQuery::from_static(path),
            tonic::codec::ProstCodec::default(),
        )
        .await
        .map_err(rpc_error)?;
    Ok(reply.into_inner())
}
/// Native client over one actual TCP/TLS connection. No automatic reconnect or
/// retry is permitted: create a fresh client after failure. The caller owns Tokio.
pub struct RemoteClient {
    grpc: Grpc<Channel>,
    token: Option<MetadataValue<Ascii>>,
    state: Arc<ConnectionState>,
    timeout: Duration,
    max: usize,
    markers: EpochMarkers,
}
impl Drop for RemoteClient {
    fn drop(&mut self) {
        self.state.close();
    }
}
impl RemoteClient {
    /// Validate security/limits and connect explicitly. Diagnostic errors never
    /// echo endpoint text, credentials, TLS bytes or arbitrary server messages.
    pub async fn connect(config: RemoteConfig, cancel: &Cancellation) -> Result<Self, ClientError> {
        if cancel.is_cancelled() {
            return Err(ClientError::Cancelled);
        }
        let invalid = || ClientError::Remote(RemoteError::InvalidInput);
        if config.endpoint.len() > 2048
            || config.timeout.is_zero()
            || config.timeout > Duration::from_secs(3600)
            || !(2048..=16 * 1024 * 1024).contains(&config.message_bytes)
        {
            return Err(invalid());
        }
        let (uri, https) = parse_endpoint(&config.endpoint)?;
        let host = uri
            .host()
            .ok_or_else(invalid)?
            .trim_matches(['[', ']'])
            .to_owned();
        let scheme = if https { "https" } else { "http" };
        let loopback = host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        if !loopback && (scheme == "http" || config.token.is_none()) {
            return Err(ClientError::Remote(RemoteError::PermissionDenied));
        }
        let token = match config.token {
            None => None,
            Some(t) => {
                if !(16..=256).contains(&t.len()) || !t.bytes().all(|b| b.is_ascii_graphic()) {
                    return Err(invalid());
                }
                let mut value: MetadataValue<Ascii> =
                    format!("Bearer {t}").parse().map_err(|_| invalid())?;
                value.set_sensitive(true);
                Some(value)
            }
        };
        let port = uri.port_u16().unwrap_or(if https { 443 } else { 80 });
        let mut endpoint = Endpoint::from(uri)
            .connect_timeout(config.timeout)
            .buffer_size(1)
            .http2_adaptive_window(false);
        if https {
            let ca = config.ca_certificate.ok_or_else(invalid)?;
            if ca.is_empty() || ca.len() > 65536 {
                return Err(invalid());
            }
            let mut tls = ClientTlsConfig::new().ca_certificate(Certificate::from_pem(ca));
            if let Some(domain) = config.tls_domain {
                if domain.is_empty() || domain.len() > 253 {
                    return Err(invalid());
                }
                tls = tls.domain_name(domain);
            }
            endpoint = endpoint.tls_config(tls).map_err(|_| invalid())?;
        } else if config.ca_certificate.is_some() || config.tls_domain.is_some() {
            return Err(invalid());
        }
        let state = Arc::new(ConnectionState::new());
        let state_io = state.clone();
        let channel = cancel
            .guard(config.timeout, async move {
                let stream = TcpStream::connect((host.as_str(), port))
                    .await
                    .map_err(|_| ClientError::Remote(RemoteError::Transport))?;
                stream
                    .set_nodelay(true)
                    .map_err(|_| ClientError::Remote(RemoteError::Transport))?;
                let io = Arc::new(Mutex::new(Some(ConnectionIo::new(stream, state_io))));
                let connector = tower::service_fn(move |_uri: Uri| {
                    let next = io.lock().ok().and_then(|mut io| io.take());
                    async move {
                        next.map(hyper_util::rt::TokioIo::new).ok_or_else(|| {
                            io::Error::new(
                                io::ErrorKind::ConnectionAborted,
                                "explicit reconnect required",
                            )
                        })
                    }
                });
                endpoint
                    .connect_with_connector(connector)
                    .await
                    .map_err(|_| ClientError::Remote(RemoteError::Transport))
            })
            .await?;
        Ok(Self {
            grpc: cap(Grpc::new(channel), config.message_bytes),
            token,
            state,
            timeout: config.timeout,
            max: config.message_bytes,
            markers: EpochMarkers::Off,
        })
    }
    /// Choose whether later [`Self::subscribe`] calls ask for epoch markers,
    /// heartbeats and the End event. Subscriptions already open keep theirs.
    pub fn epoch_markers(&mut self, mode: EpochMarkers) -> &mut Self {
        self.markers = mode;
        self
    }
    /// Close the actual connection, including subscription IO; pending remote work
    /// may remain host-owned. No reconnect is started.
    pub fn disconnect(&mut self) {
        self.state.close();
    }
    /// Execute one bounded native host request. Timeouts/cancellation end this wait,
    /// not actual host IO; mutating command completion may therefore be unknown.
    pub async fn request(
        &mut self,
        request: ManagementRequest,
        cancel: &Cancellation,
    ) -> Result<ManagementReply, ClientError> {
        if self.state.closed.load(Ordering::Acquire) {
            return Err(ClientError::Disconnected);
        }
        let (method, path) = codec::method(&request);
        let boundary = if let ManagementRequest::GetCompletion { boundary, .. } = &request {
            Some(*boundary)
        } else {
            None
        };
        let replay = if let ManagementRequest::Replay {
            action, generation, ..
        } = &request
        {
            Some((*action, *generation))
        } else {
            None
        };
        let blob_limit = if let ManagementRequest::ReadBlob { length, .. } = &request {
            Some(*length)
        } else {
            None
        };
        let request = codec::request(request, self.max).map_err(ClientError::Remote)?;
        let reply = cancel
            .guard(
                self.timeout,
                unary(&mut self.grpc, &self.token, self.timeout, path, request),
            )
            .await?;
        let reply =
            codec::reply(reply, method, self.max, blob_limit).map_err(ClientError::Remote)?;
        if let (Some(boundary), ManagementReply::Completion(status)) = (boundary, &reply) {
            if status.outcome == dot_logger::completion::QueryOutcome::Complete
                && !status.confirmed.contains(boundary)
            {
                return Err(ClientError::Remote(RemoteError::Corrupt));
            }
        }
        if let (Some((action, requested)), ManagementReply::Replay { generation, .. }) =
            (replay, &reply)
        {
            if requested > 0 {
                let expected = if action == ReplayAction::Seek {
                    requested
                        .checked_add(1)
                        .ok_or(ClientError::Remote(RemoteError::Limit))?
                } else {
                    requested
                };
                if *generation != expected {
                    return Err(ClientError::Remote(RemoteError::Corrupt));
                }
            }
        }
        Ok(reply)
    }
    /// Open a bounded subscription on this exact TCP connection. Originals are
    /// controlled by the explicit native filter; no receiver ACK is sent here.
    pub async fn subscribe(
        &mut self,
        budget: &QueryBudget,
        filter: SubscriptionFilter,
        limits: ReceiverConfig,
        cancel: &Cancellation,
    ) -> Result<RemoteSubscription, ClientError> {
        if self.state.closed.load(Ordering::Acquire) {
            return Err(ClientError::Disconnected);
        }
        let records =
            u32::try_from(limits.records).map_err(|_| ClientError::Remote(RemoteError::Limit))?;
        let bytes = limits
            .records
            .checked_mul(limits.record_bytes)
            .ok_or(ClientError::Remote(RemoteError::Limit))?;
        let age_ms = u64::try_from(limits.ttl.as_millis())
            .map_err(|_| ClientError::Remote(RemoteError::Limit))?;
        if records == 0 || records > 1024 || age_ms == 0 {
            return Err(ClientError::Remote(RemoteError::InvalidInput));
        }
        let mut receiver = ClientReceiver::new();
        let id = receiver.begin_connection(budget, limits)?;
        let request = wire::SubscribeRequest {
            major: PROTOCOL_MAJOR,
            channel: filter.channel,
            minimum_level: filter.minimum_level as u32,
            originals: filter.originals,
            disconnect: filter.overflow == OverflowPolicy::Disconnect,
            records,
            bytes: bytes as u64,
            age_ms,
            epoch_markers: match self.markers {
                EpochMarkers::Off => wire::MARKERS_OFF,
                EpochMarkers::Preferred => wire::MARKERS_PREFERRED,
                EpochMarkers::Required => wire::MARKERS_REQUIRED,
            },
        };
        let mut stream = cancel
            .guard(self.timeout, async {
                self.grpc
                    .ready()
                    .await
                    .map_err(|_| ClientError::Remote(RemoteError::Transport))?;
                let stream: tonic::Response<tonic::Streaming<wire::Frame>> = self
                    .grpc
                    .server_streaming(
                        auth(request, &self.token, self.timeout),
                        PathAndQuery::from_static("/dot_logger.remote.v1.Logger/Subscribe"),
                        tonic::codec::ProstCodec::default(),
                    )
                    .await
                    .map_err(rpc_error)?;
                Ok(stream.into_inner())
            })
            .await?;
        let first = cancel
            .guard(self.timeout, async {
                stream
                    .message()
                    .await
                    .map_err(rpc_error)?
                    .ok_or(ClientError::Disconnected)
            })
            .await?;
        codec::version(first.major).map_err(ClientError::Remote)?;
        if first.kind != wire::KIND_HANDSHAKE || first.subscription == 0 {
            return Err(ClientError::Remote(RemoteError::Corrupt));
        }
        let markers = granted_markers(self.markers, first.epoch_markers)?;
        Ok(RemoteSubscription {
            stream: Some(Frames::Grpc(stream)),
            grpc: self.grpc.clone(),
            token: self.token.clone(),
            state: self.state.clone(),
            timeout: self.timeout,
            receiver,
            id,
            subscription: first.subscription,
            acks: Vec::new(),
            oldest: None,
            in_flight: std::collections::VecDeque::new(),
            batch: ACK_BATCH.min(limits.records),
            markers,
            phase: Phase::Open,
            handed: 0,
            confirmed: Arc::new(AtomicU64::new(0)),
            #[cfg(test)]
            ack_script: None,
            #[cfg(feature = "profiling")]
            prof: ack_profile::Stamps::default(),
        })
    }
}
// The handshake's answer against the requested mode. An old server never
// sends the flag, so Required learns it has no markers (MS-013 §5.6 wire).
fn granted_markers(mode: EpochMarkers, granted: bool) -> Result<bool, ClientError> {
    match (mode, granted) {
        (EpochMarkers::Off, true) => Err(ClientError::Remote(RemoteError::Corrupt)),
        (EpochMarkers::Required, false) => Err(ClientError::Remote(RemoteError::Unsupported)),
        (_, granted) => Ok(granted),
    }
}
// Marker frame fields → event. The boundary is 12 B per producer: LE u32 id
// (0, 1, … in order), then LE u64 lower bound.
fn epoch_event(frame: wire::Frame) -> Result<RemoteEvent, RemoteError> {
    let marker = frame.marker.ok_or(RemoteError::Corrupt)?;
    if marker.boundary.len() % 12 != 0 {
        return Err(RemoteError::Corrupt);
    }
    let mut boundary = Vec::with_capacity(marker.boundary.len() / 12);
    for (index, entry) in marker.boundary.chunks_exact(12).enumerate() {
        let (id, seq) = entry.split_at(4);
        let id = u32::from_le_bytes(id.try_into().map_err(|_| RemoteError::Corrupt)?);
        if usize::try_from(id).ok() != Some(index) {
            return Err(RemoteError::Corrupt);
        }
        boundary.push(u64::from_le_bytes(
            seq.try_into().map_err(|_| RemoteError::Corrupt)?,
        ));
    }
    Ok(RemoteEvent::Epoch {
        epoch: marker.epoch,
        enabled: marker.enabled,
        at_ns: marker.at_ns,
        boundary,
    })
}
fn end_reason(code: u32) -> Result<EndReason, RemoteError> {
    Ok(match code {
        wire::END_SHUTDOWN => EndReason::Shutdown,
        wire::END_MARKER_OVERFLOW => EndReason::MarkerOverflow,
        wire::END_LIMIT => EndReason::Limit,
        wire::END_LEASE => EndReason::Lease,
        _ => return Err(RemoteError::Corrupt),
    })
}
// Frame source: the gRPC stream, or in unit tests a scripted channel so the
// order of frames and ACK replies is fixed (MS-013 §5.6 wire tests). The
// scripted variant exists only in test builds, so its size gap is moot.
#[cfg_attr(test, allow(clippy::large_enum_variant))]
enum Frames {
    Grpc(tonic::Streaming<wire::Frame>),
    #[cfg(test)]
    Script(tokio::sync::mpsc::UnboundedReceiver<Result<wire::Frame, tonic::Status>>),
}
impl Frames {
    // Cancel-safe: tonic keeps decoder state in the stream; mpsc recv is too.
    async fn message(&mut self) -> Result<Option<wire::Frame>, tonic::Status> {
        match self {
            Self::Grpc(stream) => stream.message().await,
            #[cfg(test)]
            Self::Script(frames) => frames.recv().await.transpose(),
        }
    }
}
// Subscription state (MS-013 §5.6 「구독 상태와 공개 메서드」). Only marker
// subscriptions reach AckGone and Ended; others go Open → Failed as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Open,
    // An ACK RPC failed with Gone. No further ACK is sent; `next` reads on
    // until End, EOF or this absolute deadline (first Gone + timeout, fixed).
    AckGone { deadline: tokio::time::Instant },
    // End was read: the confirmed count frozen then and the rest unknown.
    Ended { acknowledged: u64, ack_unknown: u64 },
    // Sticky AcknowledgementUnknown: some handed-off record's ACK failed or
    // was never sent, and the stream is closed.
    Failed,
}
/// Whether a subscription asks the server for epoch markers, idle heartbeats
/// and the End event (set with [`RemoteClient::epoch_markers`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum EpochMarkers {
    /// No markers; the stream behaves as before 0.2 (default).
    #[default]
    Off,
    /// Markers when the server offers them; otherwise a plain subscription.
    /// [`RemoteSubscription::has_epoch_markers`] tells which one was granted.
    Preferred,
    /// Markers or no subscription: a server without them fails `subscribe`
    /// with `RemoteError::Unsupported`.
    Required,
}
/// Why the server ended a marker subscription ([`RemoteEvent::End`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EndReason {
    /// The logger shut down or closed its network output; queued copies were
    /// drained and acknowledgements accepted until the drain finished.
    Shutdown,
    /// The output was switched again before this subscription received the
    /// previous marker.
    MarkerOverflow,
    /// The `Disconnect` overflow policy's window was exceeded.
    Limit,
    /// A queued or sent copy outlived the subscription's age lease.
    Lease,
}
/// One bounded native subscription event; transport/wire types remain private.
// Keep the bounded record owner inline rather than allocate a box per handoff.
#[allow(clippy::large_enum_variant)]
#[non_exhaustive]
pub enum RemoteEvent {
    /// Verified complete record, without an acknowledgement until consumer handoff.
    Record(PendingRecord),
    /// Inclusive missing transfer positions due to the bounded overflow policy.
    Gap {
        /// First discarded position.
        first: u64,
        /// Last discarded position.
        last: u64,
    },
    /// The network output's transmission state at this point of the stream
    /// (marker subscriptions only). The first event after subscribing is the
    /// state that applies to the records that follow; later ones mark a switch
    /// between the records before and after it.
    #[non_exhaustive]
    Epoch {
        /// Switch epoch: 0 for the initial state, then one more per change.
        epoch: u64,
        /// Whether records after this marker are copied to the network.
        enabled: bool,
        /// Logger monotonic time of the switch, in nanoseconds.
        at_ns: u64,
        /// Per producer (index = producer id): a lower bound of the first
        /// `accepted_seq` the switch applied to.
        boundary: Vec<u64>,
    },
    /// The server ended this marker subscription; the next `next` returns
    /// `Ok(None)`. `server_cut` and `server_unacked` are the server's counts
    /// right after it ended the subscription: copies it never sent, and copies
    /// it sent without an applied acknowledgement. `ack_unknown` is this
    /// client's view when it read End: records handed off whose
    /// acknowledgement was not confirmed (queued, awaiting a reply, or failed).
    /// The two views may differ, e.g. when the server applied an
    /// acknowledgement whose reply never arrived. After End,
    /// `acknowledged() + ack_unknown` equals the records handed off.
    #[non_exhaustive]
    End {
        /// Why the server ended the subscription.
        reason: EndReason,
        /// Copies the server never sent.
        server_cut: u64,
        /// Copies sent whose acknowledgement the server did not apply.
        server_unacked: u64,
        /// Handed-off records without a confirmed acknowledgement.
        ack_unknown: u64,
    },
}
// ADR-015 ACK pipeline: at most this many queued ACKs per RPC, the longest a
// queued ACK waits while `next` blocks, and the concurrent ACK RPCs.
const ACK_BATCH: usize = 64;
const ACK_DELAY: Duration = Duration::from_millis(5);
const ACK_IN_FLIGHT: usize = 4;
type AckRpc = tokio::task::JoinHandle<Result<(), ClientError>>;

/// Per-stage times of the ACK cycle (feature `profiling`): an ACK RPC's
/// stamps are kept by its task id from send until it is reaped.
#[cfg(feature = "profiling")]
mod ack_profile {
    use dot_logger::profiling::{Section, now_ns, record};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    /// Stamps the subscription itself keeps (0 = none).
    #[derive(Default)]
    pub(super) struct Stamps {
        /// The last record's frame was received.
        pub(super) frame_ns: u64,
        /// The oldest ACK still queued was queued.
        pub(super) queued_ns: u64,
    }

    struct Sent {
        queued_ns: u64,
        sent_ns: u64,
        done_ns: Arc<AtomicU64>,
    }

    static SENT: Mutex<Option<HashMap<tokio::task::Id, Sent>>> = Mutex::new(None);

    /// An ACK RPC left: counts its queue wait and returns the cell its task
    /// sets when it finishes.
    pub(super) fn sent(
        id: tokio::task::Id,
        queued_ns: u64,
        sent_ns: u64,
        done_ns: &Arc<AtomicU64>,
    ) {
        record(Section::ClientAckQueue, sent_ns.saturating_sub(queued_ns));
        let mut map = SENT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get_or_insert_with(HashMap::new).insert(
            id,
            Sent {
                queued_ns,
                sent_ns,
                done_ns: done_ns.clone(),
            },
        );
    }

    /// The client took the RPC's result: counts the RPC, its reap lag and the
    /// whole cycle.
    pub(super) fn reaped(id: tokio::task::Id) {
        let now = now_ns();
        let entry = SENT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
            .and_then(|map| map.remove(&id));
        let Some(sent) = entry else { return };
        let done = sent.done_ns.load(Ordering::Acquire);
        // A task not finished yet (awaited right now) is done at this moment.
        let done = if done == 0 { now } else { done };
        record(Section::ClientAckRpc, done.saturating_sub(sent.sent_ns));
        record(Section::ClientAckReapLag, now.saturating_sub(done));
        record(Section::ClientAckCycle, now.saturating_sub(sent.queued_ns));
    }

    /// Whether stamps of `id` are still kept.
    #[cfg(test)]
    pub(super) fn tracked(id: tokio::task::Id) -> bool {
        SENT.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|map| map.contains_key(&id))
    }

    /// The RPC was aborted: forget its stamps.
    pub(super) fn forget(id: tokio::task::Id) {
        if let Some(map) = SENT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            map.remove(&id);
        }
    }

    #[cfg(test)]
    mod tests {
        #![allow(clippy::unwrap_used)]
        use super::*;
        use dot_logger::profiling::timing;

        /// Sections are process-wide and other tests add to them, so the
        /// checks are lower bounds on differences.
        #[test]
        fn a_reaped_rpc_splits_into_queue_rpc_lag_and_cycle() {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let id = runtime.block_on(async { tokio::spawn(async {}).id() });
            let sections = [
                Section::ClientAckQueue,
                Section::ClientAckRpc,
                Section::ClientAckReapLag,
                Section::ClientAckCycle,
            ];
            let before = sections.map(timing);
            let nap = || std::thread::sleep(std::time::Duration::from_millis(3));
            let queued = now_ns();
            nap();
            let done = Arc::new(AtomicU64::new(0));
            sent(id, queued, now_ns(), &done);
            nap();
            done.store(now_ns(), Ordering::Release);
            nap();
            reaped(id);
            let after = sections.map(timing);
            for ((section, b), a) in sections.iter().zip(before).zip(after) {
                assert!(a.count > b.count, "{section:?} counted");
                assert!(
                    a.total_ns >= b.total_ns + 3_000_000,
                    "{section:?} holds a nap"
                );
            }
            // The whole cycle holds the three naps; a second reap finds nothing.
            assert!(after[3].total_ns >= before[3].total_ns + 9_000_000);
            let counted = timing(Section::ClientAckCycle).count;
            reaped(id);
            assert!(timing(Section::ClientAckCycle).count - counted <= 1);
        }

        #[test]
        fn a_task_not_finished_at_reap_counts_as_done_now() {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let id = runtime.block_on(async { tokio::spawn(async {}).id() });
            let before = timing(Section::ClientAckReapLag);
            sent(id, now_ns(), now_ns(), &Arc::new(AtomicU64::new(0)));
            reaped(id);
            assert!(timing(Section::ClientAckReapLag).count > before.count);
        }
    }
}
type AckResult = Result<Result<(), ClientError>, tokio::task::JoinError>;
// Test-only ACK RPC stand-in: each RPC sends its record count and a reply slot.
#[cfg(test)]
type AckScript = tokio::sync::mpsc::UnboundedSender<(
    u64,
    tokio::sync::oneshot::Sender<Result<(), ClientError>>,
)>;
/// Stream/receiver/ACK owner bound to the originating actual connection.
/// Drop closes only this stream; dropping its parent client closes all connection IO.
///
/// On a marker subscription ([`Self::has_epoch_markers`]) the server ends the
/// stream with [`RemoteEvent::End`]. An ACK RPC refused because the server
/// already ended the subscription (`Gone`) then does not close the stream:
/// every method reports `AcknowledgementUnknown` for the records involved, no
/// further ACK is sent, and `next` keeps reading until End, EOF, or the
/// configured `timeout` after that first `Gone` (fixed, never extended), and
/// then fails. Read End with `next` before that deadline to see it. Any other
/// ACK failure, and any ACK failure on a plain subscription, closes the stream
/// with a sticky `AcknowledgementUnknown` as before.
pub struct RemoteSubscription {
    stream: Option<Frames>,
    grpc: Grpc<Channel>,
    token: Option<MetadataValue<Ascii>>,
    state: Arc<ConnectionState>,
    timeout: Duration,
    receiver: ClientReceiver,
    id: ConnectionId,
    subscription: u64,
    acks: Vec<wire::AckItem>,
    oldest: Option<tokio::time::Instant>,
    in_flight: std::collections::VecDeque<AckRpc>,
    batch: usize,
    // The server granted markers, heartbeats and End for this stream.
    markers: bool,
    phase: Phase,
    // Records the consumer accepted; each was queued for one ACK or counted
    // unknown.
    handed: u64,
    // Records in ACK RPCs the server confirmed, counted by each RPC task.
    confirmed: Arc<AtomicU64>,
    // Unit tests answer ACK RPCs themselves: each RPC sends its record count
    // and a reply slot, so the test fixes the reply's timing and outcome.
    #[cfg(test)]
    ack_script: Option<AckScript>,
    // Stamps of the ACK cycle measurement (feature `profiling`).
    #[cfg(feature = "profiling")]
    prof: ack_profile::Stamps,
}
impl Drop for RemoteSubscription {
    fn drop(&mut self) {
        self.close();
    }
}
impl RemoteSubscription {
    fn close(&mut self) {
        self.stream = None;
        // Unsent ACKs are never claimed; the server settles them as Unknown,
        // and every later flush reports AcknowledgementUnknown.
        if !self.acks.is_empty() {
            self.phase = Phase::Failed;
        }
        self.acks.clear();
        self.oldest = None;
        // Every close path (drop, plain end, failure) passes here; an RPC
        // not reaped by now never will be, so its stamps must not stay.
        #[cfg(feature = "profiling")]
        for rpc in &self.in_flight {
            ack_profile::forget(rpc.id());
        }
        let _ = self.receiver.end_connection(&self.id);
    }
    // Any failed ACK RPC makes its records' outcome unknown and ends the stream.
    fn unknown(&mut self) -> ClientError {
        self.phase = Phase::Failed;
        self.close();
        ClientError::AcknowledgementUnknown
    }
    // One ACK RPC's outcome. On a marker subscription a Gone refusal keeps the
    // stream so its End can still be read (AckGone); every other failure
    // closes it as before (MS-013 §5.6, RV-254·264).
    fn settle(&mut self, result: AckResult) -> Result<(), ClientError> {
        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(ClientError::Remote(RemoteError::Gone)))
                if self.markers && self.phase != Phase::Failed =>
            {
                self.ack_gone();
                Ok(())
            }
            _ => Err(self.unknown()),
        }
    }
    fn ack_gone(&mut self) {
        // The deadline is set once, at the first Gone (RV-267).
        if self.phase == Phase::Open {
            self.phase = Phase::AckGone {
                deadline: tokio::time::Instant::now() + self.timeout,
            };
        }
        // Queued ACKs are never sent now; their records stay unconfirmed.
        self.acks.clear();
        self.oldest = None;
    }
    fn gone_expired(&self) -> bool {
        matches!(self.phase, Phase::AckGone { deadline } if tokio::time::Instant::now() >= deadline)
    }
    // Whether handed-off ACKs are not yet settled (or one already failed).
    // These outrank a stream or connection error (REV-071 RV-177, RV-191).
    fn unsettled(&mut self) -> bool {
        let failed = self.reap().is_err();
        failed
            || matches!(self.phase, Phase::AckGone { .. })
            || !self.acks.is_empty()
            || !self.in_flight.is_empty()
    }
    // Check every finished ACK RPC without waiting, also behind one still
    // pending (REV-096 RV-384); the first failure is reported.
    fn reap(&mut self) -> Result<(), ClientError> {
        let mut index = 0;
        while index < self.in_flight.len() {
            if !self.in_flight[index].is_finished() {
                index += 1;
                continue;
            }
            let Some(mut rpc) = self.in_flight.remove(index) else {
                break;
            };
            #[cfg(feature = "profiling")]
            ack_profile::reaped(rpc.id());
            // A finished JoinHandle is ready; a no-op waker is never stored.
            let mut cx = Context::from_waker(Waker::noop());
            let Poll::Ready(result) = std::future::Future::poll(Pin::new(&mut rpc), &mut cx) else {
                return Err(self.unknown());
            };
            self.settle(result)?;
        }
        Ok(())
    }
    // Wait for the oldest ACK RPC. It stays queued until it finishes, so a
    // dropped wait (a local `next` timeout) keeps it and its outcome.
    async fn settle_one(&mut self) -> Result<(), ClientError> {
        let Some(rpc) = self.in_flight.front_mut() else {
            return Ok(());
        };
        #[cfg(feature = "profiling")]
        let id = rpc.id();
        let result = rpc.await;
        #[cfg(feature = "profiling")]
        ack_profile::reaped(id);
        self.in_flight.pop_front();
        self.settle(result)
    }
    // Send every queued ACK as one RPC, after making room in the bounded window.
    // Nothing is sent once the subscription left Open.
    async fn send_acks(&mut self) -> Result<(), ClientError> {
        self.reap()?;
        if self.acks.is_empty() || self.phase != Phase::Open {
            return Ok(());
        }
        while self.in_flight.len() >= ACK_IN_FLIGHT {
            self.settle_one().await?;
            if self.phase != Phase::Open {
                return Ok(());
            }
        }
        if self.state.closed.load(Ordering::Acquire) {
            return Err(self.unknown());
        }
        let records = self.acks.len() as u64;
        #[cfg(feature = "profiling")]
        {
            use dot_logger::profiling::{Counter, add};
            add(Counter::ClientAckRequests, 1);
            add(Counter::ClientAcks, records);
        }
        let confirmed = self.confirmed.clone();
        #[cfg(test)]
        if let Some(script) = self.ack_script.clone() {
            self.acks.clear();
            self.oldest = None;
            let (reply, replied) = tokio::sync::oneshot::channel();
            let _ = script.send((records, reply));
            self.in_flight.push_back(tokio::spawn(async move {
                let result = replied
                    .await
                    .unwrap_or(Err(ClientError::Remote(RemoteError::Transport)));
                if result.is_ok() {
                    confirmed.fetch_add(records, Ordering::Relaxed);
                }
                result
            }));
            return Ok(());
        }
        let request = codec::acks(self.subscription, std::mem::take(&mut self.acks));
        self.oldest = None;
        let mut grpc = self.grpc.clone();
        let request = auth(request, &self.token, self.timeout);
        let timeout = self.timeout;
        #[cfg(feature = "profiling")]
        let done_ns = Arc::new(AtomicU64::new(0));
        #[cfg(feature = "profiling")]
        let task_done = done_ns.clone();
        let task = async move {
            tokio::time::timeout(timeout, async move {
                grpc.ready()
                    .await
                    .map_err(|_| ClientError::Remote(RemoteError::Transport))?;
                let reply: tonic::Response<wire::Reply> = grpc
                    .unary(
                        request,
                        PathAndQuery::from_static("/dot_logger.remote.v1.Logger/Ack"),
                        tonic::codec::ProstCodec::default(),
                    )
                    .await
                    .map_err(rpc_error)?;
                let reply = reply.into_inner();
                codec::version(reply.major).map_err(ClientError::Remote)?;
                if reply.kind != 0 {
                    return Err(ClientError::Remote(RemoteError::Corrupt));
                }
                confirmed.fetch_add(records, Ordering::Relaxed);
                Ok(())
            })
            .await
            .map_err(|_| ClientError::Remote(RemoteError::TimedOut))?
        };
        #[cfg(feature = "profiling")]
        let task = async move {
            let result = task.await;
            task_done.store(dot_logger::profiling::now_ns(), Ordering::Release);
            result
        };
        // Stamped before the spawn: the task can finish on another worker
        // before this thread resumes, and its end must never precede it.
        #[cfg(feature = "profiling")]
        let sent_ns = dot_logger::profiling::now_ns();
        let rpc = tokio::spawn(task);
        #[cfg(feature = "profiling")]
        ack_profile::sent(rpc.id(), self.prof.queued_ns, sent_ns, &done_ns);
        self.in_flight.push_back(rpc);
        Ok(())
    }
    // End was read (RV-259): freeze the confirmed count and stop waiting for
    // ACK replies (a later reply changes nothing). The stream stays until the
    // next call reads the EOF that follows End (REV-096 RV-387).
    fn end(&mut self, frame: wire::Frame) -> Result<RemoteEvent, ClientError> {
        let end = frame.end.ok_or(ClientError::Remote(RemoteError::Corrupt))?;
        let reason = end_reason(end.reason).map_err(ClientError::Remote)?;
        let acknowledged = self.confirmed.load(Ordering::Relaxed);
        let ack_unknown = self.handed.saturating_sub(acknowledged);
        for rpc in self.in_flight.drain(..) {
            #[cfg(feature = "profiling")]
            ack_profile::forget(rpc.id());
            rpc.abort();
        }
        self.acks.clear();
        self.oldest = None;
        self.phase = Phase::Ended {
            acknowledged,
            ack_unknown,
        };
        let _ = self.receiver.end_connection(&self.id);
        Ok(RemoteEvent::End {
            reason,
            server_cut: end.cut,
            server_unacked: end.unacked,
            ack_unknown,
        })
    }
    // After End the server ends the stream cleanly: read that EOF and close
    // (MS-013 §5.6 「EOF까지 읽고 닫음」). An error status or a frame there is
    // reported once (see below), then `Ok(None)`; End's counts stay.
    async fn after_end(
        &mut self,
        cancel: &Cancellation,
    ) -> Result<Option<RemoteEvent>, ClientError> {
        let Some(stream) = self.stream.as_mut() else {
            return Ok(None);
        };
        if self.state.closed.load(Ordering::Acquire) {
            self.close();
            return Ok(None);
        }
        let read = cancel
            .guard(self.timeout, async { Ok(stream.message().await) })
            .await;
        match read {
            // A local wait: the EOF may still come; the stream stays.
            Err(ClientError::Remote(RemoteError::TimedOut)) => {
                Err(ClientError::Remote(RemoteError::TimedOut))
            }
            Ok(Ok(None)) => {
                self.close();
                Ok(None)
            }
            // An error status reads as it does before End (a reset is a
            // transport error); a frame after End breaks the protocol
            // (REV-096 follow-up, TASK-052 S5).
            Ok(Err(status)) => {
                self.close();
                Err(rpc_error(status))
            }
            Ok(Ok(Some(_))) => {
                self.close();
                Err(ClientError::Remote(RemoteError::Corrupt))
            }
            Err(error) => {
                self.close();
                Err(error)
            }
        }
    }
    /// Whether the server granted epoch markers, heartbeats and End for this
    /// subscription (see [`RemoteClient::epoch_markers`]).
    pub fn has_epoch_markers(&self) -> bool {
        self.markers
    }
    /// Send queued ACKs and wait for every ACK RPC of this subscription. Ok means
    /// the server confirmed every record handed off so far. A failure closes the
    /// stream with AcknowledgementUnknown; no ACK is retried. Once an
    /// ACK failed or a queued ACK was dropped by the stream closing, every
    /// later flush reports AcknowledgementUnknown too. On a marker subscription
    /// a `Gone` refusal reports AcknowledgementUnknown at once and leaves the
    /// stream open for End; after End, flush is Ok exactly when End's
    /// `ack_unknown` was 0.
    pub async fn flush(&mut self, cancel: &Cancellation) -> Result<(), ClientError> {
        match self.phase {
            Phase::Failed => return Err(self.unknown()),
            Phase::Ended { ack_unknown, .. } => {
                return if ack_unknown == 0 {
                    Ok(())
                } else {
                    Err(ClientError::AcknowledgementUnknown)
                };
            }
            Phase::AckGone { .. } => {
                if self.gone_expired() {
                    return Err(self.unknown());
                }
                // No new ACK and no wait; a non-Gone failure still fails.
                self.reap()?;
                return Err(ClientError::AcknowledgementUnknown);
            }
            Phase::Open => {}
        }
        let result = cancel
            .guard(self.timeout, async {
                self.send_acks().await?;
                while self.phase == Phase::Open && !self.in_flight.is_empty() {
                    self.settle_one().await?;
                }
                Ok(())
            })
            .await;
        if result.is_err() {
            return Err(self.unknown());
        }
        if self.phase != Phase::Open {
            return Err(ClientError::AcknowledgementUnknown);
        }
        Ok(())
    }
    /// Records handed off on this subscription whose ACK the server has
    /// confirmed so far, including RPCs no later call has collected yet. After
    /// a successful `flush` it equals every handoff; a record whose outcome is
    /// unknown is never counted. After End it is the value fixed when End was
    /// read; a later reply does not change it.
    pub fn acknowledged(&self) -> u64 {
        match self.phase {
            Phase::Ended { acknowledged, .. } => acknowledged,
            _ => self.confirmed.load(Ordering::Relaxed),
        }
    }
    /// Invalidate queued/ready fragments before accepting a newer replay generation.
    /// Host replay/stream generation must be advanced separately by its owner.
    pub fn discard_generations(&mut self, generation: u64) -> Result<(), ClientError> {
        self.receiver
            .discard_generations(&self.id, self.subscription, generation)
    }
    /// Await one complete record or explicit Gap. No ACK is sent by reading.
    /// A local wait timeout returns TimedOut without closing the stream. Retry on
    /// this same subscription explicitly; no reconnect is performed. Server errors
    /// (including its idle lease timeout) and cancellation close the stream.
    /// A marker subscription also yields [`RemoteEvent::Epoch`] and finally
    /// [`RemoteEvent::End`]; the next call reads the stream's end and returns
    /// `Ok(None)`. Once before that, an error status in the EOF's place
    /// reads as it would before End (a reset is `Remote(Transport)`) and a
    /// frame there is `Remote(Corrupt)`.
    /// A marker stream that ends without End fails with `Remote(Transport)`.
    pub async fn next(
        &mut self,
        cancel: &Cancellation,
    ) -> Result<Option<RemoteEvent>, ClientError> {
        // An earlier ACK failure stays reported, never as a clean end (RV-177).
        match self.phase {
            Phase::Failed => return Err(self.unknown()),
            Phase::Ended { .. } => return self.after_end(cancel).await,
            Phase::AckGone { .. } if self.gone_expired() => return Err(self.unknown()),
            _ => {}
        }
        if self.state.closed.load(Ordering::Acquire) {
            if self.unsettled() {
                return Err(self.unknown());
            }
            self.close();
            return Err(ClientError::Disconnected);
        }
        // The wait ends at the call's own deadline or, in AckGone, at the fixed
        // AckGone deadline when that comes first. When it ends, the AckGone
        // deadline — also one set by a Gone this call observed — that is not
        // after the call's deadline fails the subscription instead of a
        // retryable TimedOut (RV-269, REV-096 RV-386).
        let call_end = tokio::time::Instant::now() + self.timeout;
        let wait = match self.phase {
            Phase::AckGone { deadline } => deadline
                .min(call_end)
                .saturating_duration_since(tokio::time::Instant::now()),
            _ => self.timeout,
        };
        // Keep server errors inside Ok so they cannot be confused with the local
        // timer. Streaming::message's decoder state and our partial records are
        // owned by self, not by the dropped wait future (tonic 0.13.1).
        match cancel
            .guard(wait, async { Ok(self.next_inner().await) })
            .await
        {
            Ok(Ok(event)) => Ok(event),
            Err(ClientError::Remote(RemoteError::TimedOut)) if matches!(self.phase, Phase::AckGone { deadline } if deadline <= call_end) => {
                Err(self.unknown())
            }
            Err(ClientError::Remote(RemoteError::TimedOut)) => {
                Err(ClientError::Remote(RemoteError::TimedOut))
            }
            Ok(Err(error)) | Err(error) => {
                // Unsettled handoffs outrank the stream's own error: report
                // that their ACKs are unknown (REV-071 RV-177).
                if self.unsettled() {
                    return Err(self.unknown());
                }
                self.close();
                Err(error)
            }
        }
    }
    async fn next_inner(&mut self) -> Result<Option<RemoteEvent>, ClientError> {
        loop {
            // Finished ACK RPCs first: with an ACK result and End both ready,
            // the ACK result is observed first (MS-013 §5.6).
            self.reap()?;
            // Send queued ACKs once the pipeline is idle or the oldest is due, so
            // a stream that keeps delivering frames cannot starve them. With
            // the ACK window full, wait for the stream or the oldest RPC
            // instead of for room, so a ready End is still read (RV-385).
            let room = self.in_flight.len() < ACK_IN_FLIGHT;
            if room
                && (self.oldest.is_some_and(|t| t.elapsed() >= ACK_DELAY)
                    || (!self.acks.is_empty() && self.in_flight.is_empty()))
            {
                self.send_acks().await?;
            }
            let deadline = self.oldest.filter(|_| room).map(|t| t + ACK_DELAY);
            let Some(stream) = self.stream.as_mut() else {
                return Ok(None);
            };
            // Streaming::message keeps its decoder state in the stream, so the
            // ACK timer may drop the wait future (tonic 0.13.1). While an ACK
            // RPC is outstanding, wait for it too: its failure surfaces now, not
            // after the next frame or the local timeout (REV-071 RV-177), and
            // its success sends the queued ACKs now. With the server's window
            // full no frame comes until they are sent.
            let mut settled = None;
            #[cfg(feature = "profiling")]
            let front = self.in_flight.front().map(|rpc| rpc.id());
            let rpc = self.in_flight.front_mut();
            let rpc = async {
                match rpc {
                    Some(rpc) => rpc.await,
                    None => std::future::pending().await,
                }
            };
            let due = async {
                match deadline {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            let message = tokio::select! {
                biased;
                message = stream.message() => Some(message),
                result = rpc => {
                    settled = Some(result);
                    None
                }
                () = due => None,
            };
            if let Some(result) = settled {
                #[cfg(feature = "profiling")]
                if let Some(id) = front {
                    ack_profile::reaped(id);
                }
                self.in_flight.pop_front();
                self.settle(result)?;
                continue;
            }
            let Some(message) = message else {
                self.send_acks().await?;
                continue;
            };
            let Some(frame) = message.map_err(rpc_error)? else {
                // A marker stream ends with End then EOF; EOF without End means
                // the stream broke (MS-013 §5.6: no End, a transport error).
                // Unsettled handoffs still outrank it in `next`.
                if self.markers {
                    return Err(ClientError::Remote(RemoteError::Transport));
                }
                // The server ended the stream: settle what was handed off, so
                // an unconfirmed ACK is reported instead of a clean end. EOF
                // after a Gone refusal, with no End, fails (RV-264).
                self.send_acks().await?;
                while self.phase == Phase::Open && !self.in_flight.is_empty() {
                    self.settle_one().await?;
                }
                if self.phase != Phase::Open {
                    return Err(self.unknown());
                }
                self.close();
                return Ok(None);
            };
            // An ACK RPC that finished while the frame arrived is observed
            // before the frame, as at the top of the loop (REV-096 RV-384).
            self.reap()?;
            codec::version(frame.major).map_err(ClientError::Remote)?;
            if frame.subscription != self.subscription {
                return Err(ClientError::Remote(RemoteError::Corrupt));
            }
            match frame.kind {
                wire::KIND_CHUNK => {
                    #[cfg(feature = "profiling")]
                    let _frame = {
                        use dot_logger::profiling::{Counter, Section, add, span};
                        add(Counter::ClientFrames, 1);
                        span(Section::ClientFrame)
                    };
                    if let Some(record) = self.receiver.push(
                        &self.id,
                        codec::chunk(frame).map_err(ClientError::Remote)?,
                        Instant::now(),
                    )? {
                        #[cfg(feature = "profiling")]
                        {
                            self.prof.frame_ns = dot_logger::profiling::now_ns();
                        }
                        return Ok(Some(RemoteEvent::Record(record)));
                    }
                }
                wire::KIND_GAP
                    if frame.gap_reason == 1
                        && frame.gap_first > 0
                        && frame.gap_last >= frame.gap_first =>
                {
                    return Ok(Some(RemoteEvent::Gap {
                        first: frame.gap_first,
                        last: frame.gap_last,
                    }));
                }
                wire::KIND_MARKER if self.markers => {
                    return Ok(Some(epoch_event(frame).map_err(ClientError::Remote)?));
                }
                // Heartbeats only keep the server's idle lease; nothing to report.
                wire::KIND_HEARTBEAT if self.markers => {}
                wire::KIND_END if self.markers => return self.end(frame).map(Some),
                _ => return Err(ClientError::Remote(RemoteError::Corrupt)),
            }
        }
    }
    /// Synchronously hand off data, then queue its ACK for the same
    /// non-reconnecting socket and return without waiting for the server.
    /// Consumer rejection produces no ACK. Cancellation after
    /// acceptance, or a failure of an earlier ACK RPC, reports
    /// AcknowledgementUnknown, never successful receiving-application completion.
    /// Use [`Self::flush`] to learn that the server confirmed the handoffs.
    /// On a marker subscription after a `Gone` refusal the consumer still gets
    /// the data, but no ACK is sent and the call reports AcknowledgementUnknown;
    /// after End the consumer is not called and the call reports Disconnected.
    pub async fn handoff(
        &mut self,
        record: PendingRecord,
        consumer: impl FnOnce(&CapturedRecord, &[u8]) -> bool,
        cancel: &Cancellation,
    ) -> Result<(), ClientError> {
        if cancel.is_cancelled() {
            return Err(ClientError::Cancelled);
        }
        match self.phase {
            Phase::Failed => return Err(self.unknown()),
            Phase::Ended { .. } => return Err(ClientError::Disconnected),
            Phase::AckGone { .. } if self.gone_expired() => return Err(self.unknown()),
            _ => {}
        }
        if self.stream.is_none() || self.state.closed.load(Ordering::Acquire) {
            if self.unsettled() {
                return Err(self.unknown());
            }
            return Err(ClientError::Disconnected);
        }
        #[cfg(feature = "profiling")]
        let handoff = dot_logger::profiling::span(dot_logger::profiling::Section::ClientHandoff);
        let mut called = false;
        let receipt: Acknowledgement = self
            .receiver
            .handoff(record, |record, bytes| {
                called = true;
                consumer(record, bytes)
            })
            .map_err(|_| {
                if called {
                    ClientError::ConsumerRejected
                } else {
                    ClientError::Remote(RemoteError::Gone)
                }
            })?;
        let ack = self.receiver.take_ack(&self.id, receipt)?;
        self.handed += 1;
        if self.phase != Phase::Open {
            // AckGone: delivered, but its ACK is never sent (RV-264).
            self.reap()?;
            return Err(ClientError::AcknowledgementUnknown);
        }
        if cancel.is_cancelled() || self.state.closed.load(Ordering::Acquire) {
            return Err(self.unknown());
        }
        self.acks.push(codec::ack_item(ack));
        #[cfg(feature = "profiling")]
        {
            use dot_logger::profiling::{Section, now_ns, record};
            let now = now_ns();
            if self.oldest.is_none() {
                self.prof.queued_ns = now;
            }
            if self.prof.frame_ns != 0 {
                record(
                    Section::ClientFrameToAck,
                    now.saturating_sub(self.prof.frame_ns),
                );
                self.prof.frame_ns = 0;
            }
        }
        self.oldest.get_or_insert_with(tokio::time::Instant::now);
        #[cfg(feature = "profiling")]
        drop(handoff);
        self.reap()?;
        // Send at once while no ACK RPC is outstanding; otherwise queue until a
        // full batch, the next idle moment, or the ACK delay in `next`.
        if self.phase == Phase::Open && (self.in_flight.is_empty() || self.acks.len() >= self.batch)
        {
            let sent = cancel.guard(self.timeout, self.send_acks()).await;
            if sent.is_err() {
                return Err(self.unknown());
            }
        }
        if self.phase != Phase::Open {
            // This call observed a Gone refusal; the stream stays open.
            return Err(ClientError::AcknowledgementUnknown);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "transport_marker_tests.rs"]
mod marker_tests;
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
    }
    // A subscription with no frame stream whose ACK RPCs are test tasks; the
    // lazy channel is never used because nothing is queued when it would send.
    fn detached() -> RemoteSubscription {
        RemoteSubscription {
            stream: None,
            grpc: Grpc::new(Endpoint::from_static("http://127.0.0.1:9").connect_lazy()),
            token: None,
            state: Arc::new(ConnectionState::new()),
            timeout: Duration::from_millis(500),
            receiver: ClientReceiver::new(),
            id: ConnectionId::detached(),
            subscription: 1,
            acks: Vec::new(),
            oldest: None,
            in_flight: std::collections::VecDeque::new(),
            batch: ACK_BATCH,
            markers: false,
            phase: Phase::Open,
            handed: 0,
            confirmed: Arc::new(AtomicU64::new(0)),
            ack_script: None,
            #[cfg(feature = "profiling")]
            prof: ack_profile::Stamps::default(),
        }
    }
    fn finished(result: Result<(), ClientError>) -> AckRpc {
        tokio::spawn(async move { result })
    }
    async fn settled(sub: &RemoteSubscription) {
        while !sub.in_flight.iter().all(|rpc| rpc.is_finished()) {
            tokio::task::yield_now().await;
        }
    }
    // REV-071 RV-191: a closed connection with a handed-off ACK still queued
    // or still in flight reports it as unknown from next; only a connection
    // with nothing unsettled reports a plain disconnect. The ACK RPC's timing
    // is fixed here, which a loopback server cannot do.
    #[test]
    fn next_on_a_closed_connection_reports_unsettled_acks_as_unknown() {
        runtime().block_on(async {
            let cancel = Cancellation::new();
            let mut queued = detached();
            queued.acks.push(wire::AckItem::default());
            queued.oldest = Some(tokio::time::Instant::now());
            queued.state.close();
            assert_eq!(
                queued.next(&cancel).await.map(|_| ()),
                Err(ClientError::AcknowledgementUnknown)
            );
            let mut in_flight = detached();
            let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), ClientError>>();
            in_flight
                .in_flight
                .push_back(tokio::spawn(async move { rx.await.unwrap() }));
            in_flight.state.close();
            assert_eq!(
                in_flight.next(&cancel).await.map(|_| ()),
                Err(ClientError::AcknowledgementUnknown)
            );
            drop(tx);
            let mut confirmed = detached();
            confirmed.in_flight.push_back(finished(Ok(())));
            settled(&confirmed).await;
            confirmed.state.close();
            assert_eq!(
                confirmed.next(&cancel).await.map(|_| ()),
                Err(ClientError::Disconnected)
            );
        });
    }
    // The ACK stamps of an RPC still in flight are dropped when the stream
    // closes, whichever way it closes; the process-wide map must not grow.
    #[cfg(feature = "profiling")]
    #[test]
    fn closing_a_subscription_forgets_the_stamps_of_its_ack_rpcs() {
        runtime().block_on(async {
            let mut plain = detached();
            let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), ClientError>>();
            let rpc = tokio::spawn(async move { rx.await.unwrap_or(Ok(())) });
            let id = rpc.id();
            ack_profile::sent(
                id,
                dot_logger::profiling::now_ns(),
                dot_logger::profiling::now_ns(),
                &Arc::new(AtomicU64::new(0)),
            );
            plain.in_flight.push_back(rpc);
            assert!(ack_profile::tracked(id));
            plain.close();
            assert!(!ack_profile::tracked(id), "close forgets the stamps");
            drop(tx);

            // The error path closes through `unknown`, dropping the same way.
            let mut failed = detached();
            let rpc = tokio::spawn(std::future::pending::<Result<(), ClientError>>());
            let id = rpc.id();
            ack_profile::sent(id, 1, 2, &Arc::new(AtomicU64::new(0)));
            failed.in_flight.push_back(rpc);
            let _ = failed.unknown();
            assert!(!ack_profile::tracked(id), "unknown forgets the stamps");

            let mut dropped = detached();
            let rpc = tokio::spawn(std::future::pending::<Result<(), ClientError>>());
            let id = rpc.id();
            ack_profile::sent(id, 1, 2, &Arc::new(AtomicU64::new(0)));
            dropped.in_flight.push_back(rpc);
            drop(dropped);
            assert!(!ack_profile::tracked(id), "drop forgets the stamps");
        });
    }
    // A record ready for handoff on `sub`'s own receiver connection.
    fn pending(sub: &mut RemoteSubscription) -> PendingRecord {
        let config = ReceiverConfig {
            records: 2,
            record_bytes: 8,
            ttl: Duration::from_secs(10),
        };
        sub.id = sub
            .receiver
            .begin_connection(&QueryBudget::new(&super::marker_tests::plan()), config)
            .unwrap();
        let record = super::marker_tests::record(1, 1);
        let chunk = Chunk::single(1, 1, 1, record, &[9], false);
        sub.receiver
            .push(&sub.id, chunk, Instant::now())
            .unwrap()
            .unwrap()
    }
    // REV-073 RV-210: `handoff` on a closed connection reports handed-off ACKs
    // still queued or in flight as unknown, never hands the new record to the
    // consumer and confirms nothing; with nothing unsettled it is a plain
    // disconnect. The ACK RPC timing is fixed here; in the loopback test the
    // ACK may settle first and only the disconnect branch runs.
    #[test]
    fn handoff_on_a_closed_connection_reports_unsettled_acks_as_unknown() {
        runtime().block_on(async {
            let cancel = Cancellation::new();
            let mut called = false;

            let mut queued = detached();
            let record = pending(&mut queued);
            queued.acks.push(wire::AckItem::default());
            queued.oldest = Some(tokio::time::Instant::now());
            queued.state.close();
            let result = queued
                .handoff(record, |_, _| std::mem::replace(&mut called, true), &cancel)
                .await;
            assert_eq!(result, Err(ClientError::AcknowledgementUnknown));
            assert_eq!(queued.acknowledged(), 0);
            assert_eq!(
                queued.flush(&cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );

            let mut in_flight = detached();
            let record = pending(&mut in_flight);
            let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), ClientError>>();
            in_flight
                .in_flight
                .push_back(tokio::spawn(async move { rx.await.unwrap() }));
            in_flight.state.close();
            let result = in_flight
                .handoff(record, |_, _| std::mem::replace(&mut called, true), &cancel)
                .await;
            assert_eq!(result, Err(ClientError::AcknowledgementUnknown));
            assert_eq!(in_flight.acknowledged(), 0);
            drop(tx);

            let mut confirmed = detached();
            let record = pending(&mut confirmed);
            confirmed.in_flight.push_back(finished(Ok(())));
            settled(&confirmed).await;
            confirmed.state.close();
            let result = confirmed
                .handoff(record, |_, _| std::mem::replace(&mut called, true), &cancel)
                .await;
            assert_eq!(result, Err(ClientError::Disconnected));
            assert!(!called, "a closed connection must not hand records over");
        });
    }
    // RV-163: the frame stream ended (EOF or a stream error) while a handed-off
    // record's ACK was still queued; flush must not claim it was confirmed.
    #[test]
    fn closing_with_a_queued_ack_keeps_flush_unknown() {
        runtime().block_on(async {
            let cancel = Cancellation::new();
            let mut sub = detached();
            sub.acks.push(wire::AckItem::default());
            sub.oldest = Some(tokio::time::Instant::now());
            sub.close();
            assert_eq!(
                sub.flush(&cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );
        });
    }
    // RV-163: once an ACK RPC failed, later RPCs that succeed cannot turn a
    // repeated flush into a success.
    #[test]
    fn an_earlier_ack_failure_stays_unknown_for_every_later_flush() {
        runtime().block_on(async {
            let cancel = Cancellation::new();
            let mut sub = detached();
            sub.in_flight
                .push_back(finished(Err(ClientError::Remote(RemoteError::Gone))));
            sub.in_flight.push_back(finished(Ok(())));
            settled(&sub).await;
            for _ in 0..2 {
                assert_eq!(
                    sub.flush(&cancel).await,
                    Err(ClientError::AcknowledgementUnknown)
                );
            }
        });
    }
    // RV-163: `next` may drop its wait while the oldest ACK RPC is being
    // settled (local timeout); that RPC and its failure must not be lost.
    #[test]
    fn a_dropped_settle_wait_keeps_the_ack_rpc_and_its_failure() {
        runtime().block_on(async {
            let cancel = Cancellation::new();
            let mut sub = detached();
            let (tx, rx) = tokio::sync::oneshot::channel();
            sub.in_flight
                .push_back(tokio::spawn(async move { rx.await.unwrap() }));
            assert!(
                tokio::time::timeout(Duration::from_millis(20), sub.settle_one())
                    .await
                    .is_err()
            );
            tx.send(Err(ClientError::Remote(RemoteError::TimedOut)))
                .unwrap();
            assert_eq!(
                sub.flush(&cancel).await,
                Err(ClientError::AcknowledgementUnknown)
            );
        });
    }
    // A socket that always has more to read lets the caller run every few
    // reads. The caller is the future given to `block_on` on a default
    // current-thread runtime, which runs it only once no task is ready: a
    // connection that woke itself directly would still keep it waiting.
    #[test]
    fn a_socket_with_a_backlog_lets_the_blocked_on_caller_run() {
        use std::{cell::Cell, future::poll_fn};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        const BYTES: usize = 10 * READ_BURST;
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let stream = TcpStream::connect(listener.local_addr().unwrap())
                    .await
                    .unwrap();
                let (mut server, _) = listener.accept().await.unwrap();
                server.write_all(&[7; BYTES]).await.unwrap();
                loop {
                    let arrived = stream.peek(&mut [0; BYTES]).await.unwrap();
                    assert!(arrived > 0, "the server closed the connection");
                    if arrived == BYTES {
                        break;
                    }
                    tokio::task::yield_now().await;
                }
                let mut io = ConnectionIo::new(stream, Arc::new(ConnectionState::new()));
                let read = Arc::new(AtomicU64::new(0));
                let count = read.clone();
                let connection = tokio::spawn(async move {
                    for _ in 0..BYTES {
                        assert_eq!(io.read_u8().await.unwrap(), 7);
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                });
                let seen = Cell::new(0);
                let most = Cell::new(0);
                poll_fn(|cx| {
                    let now = read.load(Ordering::Relaxed);
                    most.set(most.get().max(now - seen.replace(now)));
                    if now == BYTES as u64 || connection.is_finished() {
                        return Poll::Ready(());
                    }
                    cx.waker().wake_by_ref();
                    Poll::Pending
                })
                .await;
                connection.await.unwrap();
                assert!(
                    most.get() <= READ_BURST as u64,
                    "{} reads between two turns of the caller",
                    most.get()
                );
            });
    }
    // RV-166 (REV-070): the endpoint a viewer may display is the validated
    // scheme, host and port only; userinfo, path, query and other schemes fail.
    #[test]
    fn checked_endpoint_keeps_only_a_validated_authority() {
        for (endpoint, shown) in [
            ("http://127.0.0.1:9", "http://127.0.0.1:9"),
            ("http://127.0.0.1:9/", "http://127.0.0.1:9"),
            ("http://localhost", "http://localhost:80"),
            ("https://robot.example", "https://robot.example:443"),
            ("https://[::1]:8443", "https://[::1]:8443"),
        ] {
            assert_eq!(
                RemoteConfig::new(endpoint).checked_endpoint().as_deref(),
                Ok(shown),
                "{endpoint}"
            );
        }
        for endpoint in [
            "http://user:secret@127.0.0.1:9",
            "http://127.0.0.1:9/?token=secret",
            "http://127.0.0.1:9/Logger/Subscribe",
            "ftp://127.0.0.1:9",
            "127.0.0.1:9",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:",
            "",
        ] {
            assert_eq!(
                RemoteConfig::new(endpoint).checked_endpoint(),
                Err(ClientError::Remote(RemoteError::InvalidInput)),
                "{endpoint}"
            );
        }
    }
}
