use super::ledger::{self, Ledger, Published, Snapshot, Step, TapTally};
use super::types::*;
use crate::profiling::{self, Counter, Section};
use crate::{
    completion::{Boundary, CompletionError, Update},
    query::{QueryBudget, Reservation},
    routing::{Delivery, DropReason},
};
use std::{
    collections::VecDeque,
    net::SocketAddr,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    task::Waker,
    time::Instant,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};

#[cfg(test)]
thread_local! {
    /// Test-only: runs once on this thread between two ledger sections of an
    /// item, with no lock held.
    pub(crate) static BETWEEN_SECTIONS: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Cloneable general-path admission authority. Dropping the last hub does not
/// reclaim reservations still owned by streams, pending commands or ACK handles.
#[derive(Clone)]
pub struct RemoteHub {
    pub(crate) shared: Arc<Shared>,
}
pub(crate) struct Shared {
    pub limits: RemoteLimits,
    pub closed: AtomicBool,
    subs: Mutex<Registry>,
    pub commands: mpsc::Sender<Command>,
    pub command_permits: Arc<Semaphore>,
    /// The hub has a transmit switch: it can give streams markers.
    switch: bool,
    /// L2/L3 accounting; taken before the registry and any subscription
    /// state (lock order ledger → registry → state).
    ledger: Mutex<Ledger>,
    /// The legacy tap's copy totals, readable without the ledger lock.
    tally: Arc<TapTally>,
    published: Published,
    _reservation: Reservation,
}
/// Live stream handles by ID. A lookup never upgrades a handle it does not
/// return, so no `Subscription` destructor (which takes the ledger) runs
/// while the registry is held, except in `end_all`, which already holds
/// the ledger and ends each stream first (RV-304).
struct Registry {
    next: u64,
    slots: Vec<(u64, Weak<Subscription>)>,
    /// The transmit switch state at the ring position the network thread
    /// reached: the last marker it took, or the start state (MS-013 §5.6
    /// 「구독 가입 fence」). `None`: the hub has no switch (no markers).
    marker: Option<MarkerValues>,
}
/// One switch marker's values (MS-013 §5.6).
#[derive(Clone)]
pub(crate) struct MarkerValues {
    pub epoch: u64,
    pub enabled: bool,
    pub at_ns: u64,
    /// Per producer, the lowest `accepted_seq` the change applies to.
    pub boundary: Box<[u64]>,
}
impl MarkerValues {
    fn start(producers: usize, enabled: bool) -> Self {
        Self {
            epoch: 0,
            enabled,
            at_ns: 0,
            boundary: vec![0; producers].into_boxed_slice(),
        }
    }
    fn copy_from(&mut self, other: &MarkerValues) {
        self.epoch = other.epoch;
        self.enabled = other.enabled;
        self.at_ns = other.at_ns;
        self.boundary.copy_from_slice(&other.boundary);
    }
    /// The boundary in its wire form (MS-013 §5.6 표시 표현): per producer
    /// `p`, little-endian `u32` `p` then little-endian `u64` boundary. This is
    /// the only copy a marker event holds (REV-093 follow-up ①).
    fn packed(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.boundary.len() * MARKER_ENTRY_BYTES);
        for (producer, next) in self.boundary.iter().enumerate() {
            out.extend_from_slice(&u32::try_from(producer).unwrap_or(u32::MAX).to_le_bytes());
            out.extend_from_slice(&next.to_le_bytes());
        }
        out
    }
}
/// Payload bytes one ledger section copies for several subscriptions; a
/// larger record is copied for one subscription a section.
pub(crate) const ITEM_SECTION: usize = 64 * 1024;
/// Subscriptions one ledger section copies for (their handles' places).
const ITEM_HANDLES: usize = 8;
/// Acknowledgements settled in one ledger section: the client sends up to
/// this many in one request, and a longer batch lets the network thread in.
pub(crate) const ACK_SECTION: usize = 64;
/// Wire bytes of one producer's boundary in a marker.
pub(crate) const MARKER_ENTRY_BYTES: usize = 12;
/// Test-only: a packed boundary back to one value per producer, checking
/// that the entries carry producer IDs 0, 1, … in order.
#[cfg(test)]
pub(crate) fn unpack_boundary(packed: &[u8]) -> Vec<u64> {
    assert_eq!(packed.len() % MARKER_ENTRY_BYTES, 0, "whole entries");
    packed
        .chunks_exact(MARKER_ENTRY_BYTES)
        .enumerate()
        .map(|(p, e)| {
            let id = u32::from_le_bytes(e[..4].try_into().unwrap_or_default());
            assert_eq!(id as usize, p, "producer IDs in order");
            u64::from_le_bytes(e[4..].try_into().unwrap_or_default())
        })
        .collect()
}
/// Why a stream ended (the End frame's reason, MS-013 §5.6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndCause {
    /// Logger shutdown, hub close or seal: the normal end.
    Shutdown,
    /// A second marker came before the first was sent (MS-013 §5.6).
    MarkerOverflow,
    /// The window overflowed under `OverflowPolicy::Disconnect`.
    Limit,
    /// A queued or sent copy's lease ran out.
    Lease,
}
/// A stream's end as the hub counted it, right after ending it (MS-013
/// §5.6 End 수치): copies never sent and copies sent but not acknowledged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EndValues {
    pub cause: EndCause,
    pub cut: u64,
    pub unacked: u64,
}
/// A subscription's one control place (MS-013 §5.6 「구독 큐 순서」),
/// built at subscribe: a marker waits here, outside the ACK window.
struct MarkerPlace {
    pending: bool,
    /// Sent after every transfer numbered below this one.
    after: u64,
    /// The open gap closed by this marker: sent right before it.
    gap: Option<(u64, u64)>,
    values: MarkerValues,
}
/// Host-driven bounded command inbox, independent of the application's runtime.
pub struct CommandInbox {
    receiver: mpsc::Receiver<Command>,
}
/// One host operation. Keep this owner through actual IO/reader cleanup, including
/// after client timeout. Unsupported operations must be explicitly rejected.
pub struct Command {
    request: ManagementRequest,
    reply: Option<oneshot::Sender<Result<ManagementReply, RemoteError>>>,
    _permit: OwnedSemaphorePermit,
    _shared: Arc<Shared>,
}
impl Command {
    /// Borrow the validated request.
    pub fn request(&self) -> &ManagementRequest {
        &self.request
    }
    /// Whether the remote waiter was cancelled or timed out. This does not
    /// certify that application IO ended or permit early reader close.
    pub fn cancelled(&self) -> bool {
        self.reply.as_ref().is_none_or(|tx| tx.is_closed())
    }
    /// Conservative host payload capacity with transport-envelope headroom.
    /// A backend may reject a command before IO when its bounded reply schema
    /// cannot fit. This does not reserve a separate response allocation.
    pub fn response_capacity(&self) -> usize {
        self._shared.limits.message_bytes.saturating_sub(1024)
    }
    /// Return a real result after actual work/cleanup; late replies are discarded.
    /// Excess reply allocation capacity is rejected before entering the reply queue.
    pub fn respond(mut self, result: Result<ManagementReply, RemoteError>) {
        let result = result.and_then(|reply| {
            reply.check_buffer_limit(self._shared.limits.message_bytes)?;
            if let (ManagementRequest::ReadBlob { length, .. }, ManagementReply::Blob(data)) =
                (&self.request, &reply)
            {
                if data.len() > *length as usize {
                    return Err(RemoteError::Limit);
                }
            }
            Ok(reply)
        });
        if let Some(tx) = self.reply.take() {
            let _ = tx.send(result);
        }
    }
}
impl CommandInbox {
    /// One nonwaiting host turn; returning None never implies completion.
    pub fn try_next(&mut self) -> Option<Command> {
        self.receiver.try_recv().ok()
    }
}
/// Observation handle for one transfer. Sending bytes alone leaves Pending.
pub struct PendingAck {
    state: Arc<AtomicU8>,
    expires: Instant,
    _shared: Arc<Shared>,
}
impl PendingAck {
    /// Observe expiration without inventing a receiving ACK.
    pub fn state(&self) -> AckState {
        if Instant::now() >= self.expires {
            let _ = self
                .state
                .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire);
        }
        match self.state.load(Ordering::Acquire) {
            1 => AckState::Acknowledged,
            2 => AckState::Unknown,
            3 => AckState::Dropped,
            _ => AckState::Pending,
        }
    }
}
/// Retains the actual routing delivery until its terminal observation can be
/// published. Dropping an unreported guard preserves the core's Unknown behavior.
pub struct RemoteDelivery<'owner> {
    delivery: Option<Delivery<'owner>>,
    ack: PendingAck,
}
impl RemoteDelivery<'_> {
    /// Publish ReceiverAcknowledged only after validated receiver ACK. Busy keeps
    /// the delivery for a later bounded host turn; no spin loop is performed.
    pub fn poll(&mut self) -> Result<AckState, CompletionError> {
        let state = self.ack.state();
        if let Some(delivery) = self.delivery.as_ref() {
            let update = match state {
                AckState::Pending => return Ok(state),
                AckState::Acknowledged => Update::Confirmed(Boundary::ReceiverAcknowledged),
                AckState::Unknown => Update::Unknown,
                AckState::Dropped => Update::Dropped(DropReason::Capacity),
            };
            delivery.report(update)?;
            self.delivery = None;
        }
        Ok(state)
    }
}
struct Transfer {
    chunk: Chunk,
    offset: usize,
    sent: bool,
    expires: Instant,
    status: Arc<AtomicU8>,
    /// `profiling::now_ns` when queued and when its last chunk was handed
    /// over (0 until then).
    #[cfg(feature = "profiling")]
    queued_ns: u64,
    #[cfg(feature = "profiling")]
    sent_ns: u64,
}
pub(crate) struct Subscription {
    pub id: u64,
    pub peer: SocketAddr,
    shared: Arc<Shared>,
    filter: SubscriptionFilter,
    records: usize,
    bytes: usize,
    age: std::time::Duration,
    /// The stream asked for switch markers and heartbeats (MS-013 §5.6).
    markers: bool,
    /// Ledger slot (accounting hubs).
    slot: usize,
    /// Set once, under the ledger lock, when the end was counted. A dropped
    /// handle whose end is already counted takes no lock.
    ended: AtomicBool,
    state: Mutex<SubState>,
}
struct SubState {
    next: u64,
    records: VecDeque<Transfer>,
    used: usize,
    gap: Option<(u64, u64)>,
    closed: bool,
    waker: Option<Waker>,
    last_mono: Option<u64>,
    /// Present when the stream asked for markers.
    marker: Option<MarkerPlace>,
    /// When the stream last got an event (heartbeat timing, H3).
    last_event: Instant,
    /// How the stream ended, counted once at its end.
    end: Option<EndValues>,
    /// A marker stream's End event was given out.
    end_sent: bool,
}
/// One copy to queue on a subscription.
struct Queued<'a> {
    record: crate::capture::CapturedRecord,
    payload: &'a [u8],
    original: bool,
    generation: u64,
}
/// Result of offering one ring item's copy to a subscription.
enum Offered {
    Queued(PendingAck),
    Overflow(PendingAck),
    TooLarge,
    Closed,
}
pub(crate) enum Event {
    Chunk(Chunk),
    Gap {
        subscription: u64,
        first: u64,
        last: u64,
    },
    /// A transmit switch marker (MS-013 §5.6). `boundary` is already in its
    /// wire form ([`MARKER_ENTRY_BYTES`] per producer).
    Marker {
        subscription: u64,
        epoch: u64,
        enabled: bool,
        at_ns: u64,
        boundary: Vec<u8>,
    },
    /// Nothing to send for half the stream's age (H3).
    Heartbeat {
        subscription: u64,
    },
    /// A marker stream's last event: after it the stream ends (EOF).
    End {
        subscription: u64,
        end: EndValues,
    },
}
impl Subscription {
    pub fn close(&self) {
        if self.ended.load(Ordering::Acquire) {
            return;
        }
        let Ok(mut ledger) = self.shared.ledger() else {
            return;
        };
        if let Ok(mut s) = self.state.lock() {
            self.end(&mut s, &mut ledger, EndCause::Shutdown);
        }
        ledger.publish(&self.shared.published);
    }
    /// End this stream: queued and partly sent copies are `cut`, sent ones
    /// awaiting ACK are `unacked`. Once only, under the ledger lock; the
    /// first end's cause and counts are kept for the End frame.
    fn end(&self, s: &mut SubState, ledger: &mut Ledger, cause: EndCause) {
        s.closed = true;
        for t in s.records.drain(..) {
            let _ = t
                .status
                .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire);
            if !self.ended.load(Ordering::Relaxed) {
                let step = if t.sent { Step::Unacked } else { Step::Cut };
                ledger.step(self.slot, step, t.chunk.data.len());
            }
        }
        s.used = 0;
        if !self.ended.swap(true, Ordering::AcqRel) {
            ledger.end(self.slot);
        }
        if s.end.is_none() {
            let (cut, unacked) = ledger.end_counts(self.slot);
            s.end = Some(EndValues {
                cause,
                cut,
                unacked,
            });
        }
        if let Some(w) = s.waker.take() {
            w.wake();
        }
    }
    fn expire(&self, s: &mut SubState, ledger: &mut Ledger, now: Instant) {
        // Copies are queued under the state lock with one age, so the front one
        // lapses first. This runs for every copy queued, sent and acknowledged:
        // it must not walk the window.
        if s.records.front().is_some_and(|t| now >= t.expires) {
            // A lapsed lease ends the stream now with Gone, as `close`
            // does, not at a later record's timer (REV-071 RV-178).
            self.end(s, ledger, EndCause::Lease);
        }
    }
    /// Take the copies marked by `discard_generations` out of the queue.
    fn purge(&self, s: &mut SubState, ledger: &mut Ledger) {
        let slot = self.slot;
        let counting = !self.ended.load(Ordering::Relaxed);
        s.records.retain(|t| {
            let keep = t.status.load(Ordering::Acquire) == 0;
            if !keep && counting {
                let step = if t.sent { Step::Unacked } else { Step::Cut };
                ledger.step(slot, step, t.chunk.data.len());
            }
            keep
        });
        s.used = s.records.iter().map(|t| t.chunk.data.len()).sum();
    }
    #[cfg(test)]
    pub fn next(&self, waker: &Waker) -> Result<Option<Event>, RemoteError> {
        self.next_with(waker, None, &mut None)
    }
    /// [`next`](Self::next) for the server's stream: with no event, `due`
    /// is when a marker stream's heartbeat is due (its timer), else `None`.
    /// One locked section, so the time matches the state just judged.
    pub(crate) fn next_due(
        &self,
        waker: &Waker,
        due: &mut Option<Instant>,
    ) -> Result<Option<Event>, RemoteError> {
        self.next_with(waker, None, due)
    }
    /// Whether this stream gets markers, heartbeats and the End event.
    pub(crate) fn markers(&self) -> bool {
        self.markers
    }
    /// [`next`](Self::next) judged at `now`: tests give the time, so a late
    /// scheduler cannot change a heartbeat's outcome (REV-093 RV-370).
    #[cfg(test)]
    pub(crate) fn next_at(
        &self,
        waker: &Waker,
        now: Instant,
    ) -> Result<Option<Event>, RemoteError> {
        self.next_with(waker, Some(now), &mut None)
    }
    /// `now: None` reads the clock only once both locks are held, so a
    /// lease that ran out while waiting for them is seen as lapsed: its copy
    /// is `cut`, never sent (REV-093 RV-372).
    ///
    /// A marker stream that ended gives one `End` event, then `Gone`
    /// (MS-013 §5.6 End·ACK·EOF 순서). Whatever the cause, the marker and
    /// gaps still waiting go first, in their order (REV-095 RV-380·382): an
    /// unsent initial marker stays the first event after the handshake, and
    /// every transfer number is a record, a gap or a count in the End. The
    /// copies were already cut or settled by the end, so no record follows.
    fn next_with(
        &self,
        waker: &Waker,
        now: Option<Instant>,
        due: &mut Option<Instant>,
    ) -> Result<Option<Event>, RemoteError> {
        *due = None;
        let span = profiling::span(Section::ServerChunk);
        let mut ledger = self.shared.ledger()?;
        let mut s = self.state.lock().map_err(|_| RemoteError::Transport)?;
        let now = now.unwrap_or_else(Instant::now);
        self.expire(&mut s, &mut ledger, now);
        let hub_closed = self.shared.closed.load(Ordering::Acquire);
        if self.markers && hub_closed && !s.closed {
            // The hub closed before its `try_close` reached this stream:
            // end it here, so the End carries counts taken at its end.
            self.end(&mut s, &mut ledger, EndCause::Shutdown);
        }
        if s.closed || hub_closed {
            let end = s.end.filter(|_| self.markers && !s.end_sent);
            let waiting = s.marker.as_ref().is_some_and(|m| m.pending) || s.gap.is_some();
            match end {
                Some(_) if waiting => {
                    // Below: the waiting marker (an unsent initial one stays
                    // the first event) and gaps; the End comes after them.
                    ledger.publish(&self.shared.published);
                }
                Some(end) => {
                    s.end_sent = true;
                    drop(s);
                    ledger.publish(&self.shared.published);
                    span.cancel();
                    return Ok(Some(Event::End {
                        subscription: self.id,
                        end,
                    }));
                }
                None => {
                    drop(s);
                    ledger.publish(&self.shared.published);
                    span.cancel();
                    return Err(RemoteError::Gone);
                }
            }
        }
        // Transfers queued after a waiting marker wait for it.
        let before = s.marker.as_ref().filter(|m| m.pending).map(|m| m.after);
        if let Some(i) = s
            .records
            .iter()
            .position(|t| !t.sent)
            .filter(|&i| before.is_none_or(|after| s.records[i].chunk.transfer < after))
        {
            s.last_event = now;
            let max = self.shared.limits.chunk_bytes();
            let mono = s.records[i].chunk.record.metadata.mono_ns;
            let late = s.last_mono.is_some_and(|last| mono < last);
            s.last_mono = Some(s.last_mono.map_or(mono, |old| old.max(mono)));
            let t = &mut s.records[i];
            let end = t.offset.saturating_add(max).min(t.chunk.data.len());
            let chunk = Chunk {
                subscription: t.chunk.subscription,
                transfer: t.chunk.transfer,
                generation: t.chunk.generation,
                record: t.chunk.record,
                total: t.chunk.total,
                offset: t.offset as u64,
                checksum: t.chunk.checksum,
                data: t.chunk.data[t.offset..end].to_vec(),
                original: t.chunk.original,
                late,
            };
            t.offset = end;
            t.sent = end == t.chunk.data.len();
            profiling::add(Counter::FramesSent, 1);
            if t.sent {
                profiling::add(Counter::RecordsSent, 1);
                #[cfg(feature = "profiling")]
                {
                    t.sent_ns = profiling::now_ns();
                    profiling::record(
                        Section::ServerSendWait,
                        t.sent_ns.saturating_sub(t.queued_ns),
                    );
                }
                // `queued`/`partial` → `sent`: the last chunk is handed over.
                ledger.step(self.slot, Step::Sent, t.chunk.data.len());
                ledger.publish(&self.shared.published);
            }
            drop(span);
            return Ok(Some(Event::Chunk(chunk)));
        }
        // Only a chunk counts as server send time.
        span.cancel();
        // A marker goes after every transfer before it — never between the
        // chunks of one record — and after the gap it closed (MS-013 §5.6).
        if s.marker.as_ref().is_some_and(|m| m.pending) {
            s.last_event = now;
        }
        if let Some(m) = s.marker.as_mut().filter(|m| m.pending) {
            if let Some((first, last)) = m.gap.take() {
                return Ok(Some(Event::Gap {
                    subscription: self.id,
                    first,
                    last,
                }));
            }
            m.pending = false;
            return Ok(Some(Event::Marker {
                subscription: self.id,
                epoch: m.values.epoch,
                enabled: m.values.enabled,
                at_ns: m.values.at_ns,
                boundary: m.values.packed(),
            }));
        }
        if let Some((first, last)) = s.gap.take() {
            s.last_event = now;
            return Ok(Some(Event::Gap {
                subscription: self.id,
                first,
                last,
            }));
        }
        // H3: a marker stream with nothing to send gets a heartbeat every
        // half age, keeping a healthy idle connection's lease.
        if s.marker.is_some() && now.saturating_duration_since(s.last_event) >= self.age / 2 {
            s.last_event = now;
            return Ok(Some(Event::Heartbeat {
                subscription: self.id,
            }));
        }
        s.waker = Some(waker.clone());
        if s.marker.is_some() {
            *due = s.last_event.checked_add(self.age / 2);
        }
        Ok(None)
    }
    /// When the next heartbeat is due for a marker stream; `None` for other
    /// streams. Like every state access it takes the ledger first: the
    /// host's seal holds the ledger and then locks each state, so no thread
    /// may hold a state without the ledger (REV-093 RV-369).
    #[cfg(test)]
    pub(crate) fn heartbeat_at(&self) -> Option<Instant> {
        let _ledger = self.shared.ledger().ok()?;
        let s = self.state.lock().ok()?;
        s.marker.as_ref()?;
        s.last_event.checked_add(self.age / 2)
    }
    /// Why this stream ended, if it did (the End frame's reason).
    /// Ledger first, as [`heartbeat_at`](Self::heartbeat_at).
    #[cfg(test)]
    pub(crate) fn ended_by(&self) -> Option<EndCause> {
        let _ledger = self.shared.ledger().ok()?;
        self.state.lock().ok()?.end.map(|e| e.cause)
    }
    /// Queue a marker in the stream's control place (MS-013 §5.6). The place
    /// is free once the previous marker was sent; a marker arriving before
    /// that ends the stream with `MarkerOverflow`. The caller holds the
    /// ledger (lock order ledger → state).
    fn place_marker(&self, s: &mut SubState, ledger: &mut Ledger, values: &MarkerValues) {
        if s.closed {
            return;
        }
        let Some(place) = s.marker.as_mut() else {
            return;
        };
        if place.pending {
            self.end(s, ledger, EndCause::MarkerOverflow);
            return;
        }
        place.pending = true;
        place.after = s.next;
        place.gap = s.gap.take();
        place.values.copy_from(values);
        if let Some(w) = s.waker.take() {
            w.wake();
        }
    }
    /// Settle acknowledgements in order in one ledger section, stopping at
    /// the first failure. The caller checked the peer.
    fn ack_all(&self, acks: &[Ack]) -> Result<(), RemoteError> {
        let mut ledger = self.shared.ledger()?;
        let mut s = self.state.lock().map_err(|_| RemoteError::Transport)?;
        self.expire(&mut s, &mut ledger, Instant::now());
        let result = acks
            .iter()
            .try_for_each(|&ack| match Self::settle_ack(&mut s, ack)? {
                (bytes, true) => {
                    ledger.step(self.slot, Step::Acked, bytes);
                    Ok(())
                }
                // Its observer already called it Unknown (lease) while we removed it.
                (bytes, false) => {
                    ledger.step(self.slot, Step::Unacked, bytes);
                    Err(RemoteError::Gone)
                }
            });
        drop(s);
        ledger.publish(&self.shared.published);
        result
    }
    /// Remove an acknowledged sent copy: its payload length and whether the
    /// ACK won against an expiry observed through its `PendingAck`.
    fn settle_ack(s: &mut SubState, ack: Ack) -> Result<(usize, bool), RemoteError> {
        if s.closed {
            return Err(RemoteError::Gone);
        }
        let i = s
            .records
            .iter()
            .position(|t| t.chunk.transfer == ack.transfer)
            .ok_or(RemoteError::Gone)?;
        let t = &s.records[i];
        if !t.sent || t.chunk.generation != ack.generation || t.chunk.record.receipt != ack.receipt
        {
            return Err(RemoteError::InvalidInput);
        }
        let t = s.records.remove(i).ok_or(RemoteError::Gone)?;
        #[cfg(feature = "profiling")]
        {
            let now = profiling::now_ns();
            profiling::record(Section::ServerAckWait, now.saturating_sub(t.sent_ns));
            profiling::record(Section::ServerWindowHold, now.saturating_sub(t.queued_ns));
        }
        s.used -= t.chunk.data.len();
        let won = t
            .status
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();
        Ok((t.chunk.data.len(), won))
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        // Test builds check RV-304: a lookup holding the registry never
        // drops a live stream's last handle (its `close` takes the ledger).
        #[cfg(test)]
        assert!(
            self.ended.load(Ordering::Acquire) || !lookup::active(),
            "a stream's destructor ran under a registry lookup (RV-304)"
        );
        self.close();
    }
}

impl RemoteHub {
    /// Pre-reserve all adapter-owned queue/buffer limits; never binds a listener.
    pub fn new(
        budget: &QueryBudget,
        limits: RemoteLimits,
    ) -> Result<(Self, CommandInbox), RemoteError> {
        Self::build(budget, limits, false, None)
    }
    /// A hub that counts every network output transition (MS-013 §5.4). It
    /// also reserves the ledger (`ledger_bytes`).
    pub(crate) fn accounting(
        budget: &QueryBudget,
        limits: RemoteLimits,
        markers: Option<(usize, bool)>,
    ) -> Result<(Self, CommandInbox), RemoteError> {
        Self::build(budget, limits, true, markers)
    }
    /// External bytes switch markers add for `producers` (MS-013 §5.10): the
    /// ring-position marker and one control place per subscription, each
    /// with one boundary per producer.
    pub(crate) fn marker_bytes(limits: &RemoteLimits, producers: usize) -> Option<usize> {
        let each = producers
            .checked_mul(size_of::<u64>())?
            .checked_add(size_of::<MarkerPlace>())?;
        limits.subscriptions.checked_add(1)?.checked_mul(each)
    }
    /// The hub has a transmit switch, so a stream can ask for markers.
    pub(crate) fn has_switch(&self) -> bool {
        self.shared.switch
    }
    /// External bytes `accounting` reserves beyond `limits.reservation()`.
    pub(crate) fn ledger_bytes(limits: &RemoteLimits) -> Result<usize, RemoteError> {
        ledger::ledger_bytes(limits.subscriptions).ok_or(RemoteError::Limit)
    }
    fn build(
        budget: &QueryBudget,
        limits: RemoteLimits,
        accounting: bool,
        markers: Option<(usize, bool)>,
    ) -> Result<(Self, CommandInbox), RemoteError> {
        let mut bytes = limits.reservation()?;
        if accounting {
            bytes = bytes
                .checked_add(Self::ledger_bytes(&limits)?)
                .ok_or(RemoteError::Limit)?;
        }
        if let Some((producers, _)) = markers {
            bytes = Self::marker_bytes(&limits, producers)
                .and_then(|m| bytes.checked_add(m))
                .ok_or(RemoteError::Limit)?;
        }
        let reservation = budget.reserve(bytes).map_err(|_| RemoteError::Limit)?;
        let (commands, receiver) = mpsc::channel(limits.commands);
        let permits = Arc::new(Semaphore::new(limits.commands));
        let slots = Vec::with_capacity(limits.subscriptions);
        let ledger = Ledger::new(limits.subscriptions, accounting);
        let shared = Arc::new(Shared {
            tally: ledger.tally.clone(),
            ledger: crate::sync::warm_mutex(ledger),
            published: Published::new(limits.subscriptions, accounting),
            limits,
            closed: AtomicBool::new(false),
            subs: crate::sync::warm_mutex(Registry {
                next: 1,
                slots,
                marker: markers.map(|(producers, enabled)| MarkerValues::start(producers, enabled)),
            }),
            commands,
            command_permits: permits,
            switch: markers.is_some(),
            _reservation: reservation,
        });
        if let Ok(mut ledger) = shared.ledger.lock() {
            ledger.publish(&shared.published);
        }
        Ok((Self { shared }, CommandInbox { receiver }))
    }
    /// Copy active subscription identities into bounded host storage.
    pub fn subscriptions(&self, out: &mut [u64]) -> usize {
        let Ok(reg) = self.shared.subs.lock() else {
            return 0;
        };
        #[cfg(test)]
        let _lookup = lookup::Mark::enter();
        let mut count = 0;
        for (id, _) in reg.slots.iter().filter(|(_, s)| s.strong_count() > 0) {
            if count == out.len() {
                break;
            }
            out[count] = *id;
            count += 1;
        }
        count
    }
    pub(crate) fn subscribe(
        &self,
        peer: SocketAddr,
        filter: SubscriptionFilter,
        records: usize,
        bytes: usize,
        age: std::time::Duration,
        markers: bool,
    ) -> Result<Arc<Subscription>, RemoteError> {
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(RemoteError::Gone);
        }
        let l = &self.shared.limits;
        if records == 0
            || records > l.subscription_records
            || bytes == 0
            || bytes > l.subscription_bytes
            || age.is_zero()
            || age > l.max_age
        {
            return Err(RemoteError::InvalidInput);
        }
        // The join fence: a ring item started after this point targets it.
        let mut ledger = self.shared.ledger()?;
        if ledger.sealed || self.shared.closed.load(Ordering::Acquire) {
            return Err(RemoteError::Gone);
        }
        let mut r = self
            .shared
            .subs
            .lock()
            .map_err(|_| RemoteError::Transport)?;
        r.slots.retain(|(_, s)| s.strong_count() > 0);
        // An accounting hub admits by its own active count, so a handle being
        // dropped still holds its slot until its end is counted.
        if r.slots.len() >= l.subscriptions || ledger.active() >= l.subscriptions {
            return Err(RemoteError::Limit);
        }
        let id = r.next;
        r.next = r.next.checked_add(1).ok_or(RemoteError::Limit)?;
        // The first marker is the switch state at the ring position reached
        // (MS-013 §5.6 「구독 가입 fence」), sent first after the handshake.
        let marker = if markers {
            let values = r.marker.as_ref().ok_or(RemoteError::Unsupported)?;
            Some(MarkerPlace {
                pending: true,
                after: 1,
                gap: None,
                values: values.clone(),
            })
        } else {
            None
        };
        let slot = ledger.join(id, filter).ok_or(RemoteError::Limit)?;
        let sub = Arc::new(Subscription {
            id,
            peer,
            shared: self.shared.clone(),
            filter,
            records,
            bytes,
            age,
            markers,
            slot,
            ended: AtomicBool::new(false),
            state: crate::sync::warm_mutex(SubState {
                next: 1,
                records: VecDeque::with_capacity(records),
                used: 0,
                gap: None,
                closed: false,
                waker: None,
                last_mono: None,
                marker,
                last_event: Instant::now(),
                end: None,
                end_sent: false,
            }),
        });
        r.slots.push((id, Arc::downgrade(&sub)));
        drop(r);
        ledger.publish(&self.shared.published);
        Ok(sub)
    }
    /// Registry lookup only. The handle must drop after the ledger guard:
    /// call it before taking the ledger, or declare the handle's place before.
    /// Only the matching handle is upgraded, and it is returned: no destructor
    /// runs under the registry.
    fn find(&self, id: u64) -> Result<Arc<Subscription>, RemoteError> {
        let registry = self
            .shared
            .subs
            .lock()
            .map_err(|_| RemoteError::Transport)?;
        #[cfg(test)]
        let _lookup = lookup::Mark::enter();
        let weak = registry
            .slots
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, s)| s.clone())
            .ok_or(RemoteError::Gone)?;
        drop(registry);
        weak.upgrade().ok_or(RemoteError::Gone)
    }
    /// Queue one copy, or apply the overflow policy. The caller holds the
    /// ledger and has checked filters and the record limit.
    fn enqueue(
        &self,
        sub: &Subscription,
        s: &mut SubState,
        ledger: &mut Ledger,
        copy: Queued<'_>,
    ) -> Result<Offered, RemoteError> {
        let Queued {
            record,
            payload,
            original,
            generation,
        } = copy;
        let now = Instant::now();
        let expires = now.checked_add(sub.age).ok_or(RemoteError::Limit)?;
        sub.expire(s, ledger, now);
        if s.closed || self.shared.closed.load(Ordering::Acquire) {
            return Ok(Offered::Closed);
        }
        if ledger.accounting() && payload.len() > sub.bytes {
            // Can never fit this stream: not a window overflow.
            return Ok(Offered::TooLarge);
        }
        let status = Arc::new(AtomicU8::new(0));
        let pending = PendingAck {
            state: status.clone(),
            expires,
            _shared: self.shared.clone(),
        };
        let transfer = s.next;
        s.next = s.next.checked_add(1).ok_or(RemoteError::Limit)?;
        let overflow = s.gap.is_some()
            || s.records.len() >= sub.records
            || payload.len() > sub.bytes.saturating_sub(s.used);
        if overflow {
            match sub.filter.overflow {
                OverflowPolicy::Gap => {
                    status.store(3, Ordering::Release);
                    s.gap = Some(
                        s.gap
                            .map_or((transfer, transfer), |(first, _)| (first, transfer)),
                    );
                }
                OverflowPolicy::Disconnect => {
                    status.store(2, Ordering::Release);
                    // The copy that overflowed is the stream's last gap, sent
                    // before a marker stream's End (RV-380).
                    s.gap = Some(
                        s.gap
                            .map_or((transfer, transfer), |(first, _)| (first, transfer)),
                    );
                    sub.end(s, ledger, EndCause::Limit);
                }
            }
        } else {
            let chunk = Chunk::single(sub.id, transfer, generation, record, payload, original);
            s.records.push_back(Transfer {
                chunk,
                offset: 0,
                sent: false,
                expires,
                status,
                #[cfg(feature = "profiling")]
                queued_ns: profiling::now_ns(),
                #[cfg(feature = "profiling")]
                sent_ns: 0,
            });
            s.used += payload.len();
        }
        if let Some(w) = s.waker.take() {
            w.wake();
        }
        Ok(if overflow {
            Offered::Overflow(pending)
        } else {
            Offered::Queued(pending)
        })
    }
    /// Offer one copy on the general path. Raw opt-out/filter mismatch returns
    /// Unsupported without consuming capacity. Overflow affects this stream only.
    pub fn offer(
        &self,
        subscription: u64,
        record: crate::capture::CapturedRecord,
        payload: &[u8],
        original: bool,
        generation: u64,
    ) -> Result<PendingAck, RemoteError> {
        if !valid_record(record)
            || record.payload_len != payload.len()
            || payload.len() > self.shared.limits.record_bytes
        {
            return Err(RemoteError::InvalidInput);
        }
        let sub = self.find(subscription)?;
        if !ledger::passes(&sub.filter, &record, original) {
            return Err(RemoteError::Unsupported);
        }
        let mut ledger = self.shared.ledger()?;
        let mut s = sub.state.lock().map_err(|_| RemoteError::Transport)?;
        let copy = Queued {
            record,
            payload,
            original,
            generation,
        };
        let result = self.enqueue(&sub, &mut s, &mut ledger, copy);
        // Refused for the hub's close, not because this stream had already
        // ended on its own (lease, its own limit): its subscriber was told or
        // is gone, and the copy is no loss of the tap's.
        let hub_refused = s
            .end
            .is_none_or(|end| matches!(end.cause, EndCause::Shutdown));
        drop(s);
        if !ledger.accounting() {
            // A legacy (tap) hub has no item protocol: this is where a copy
            // is counted.
            match &result {
                Ok(Offered::Queued(_)) => ledger.step(usize::MAX, Step::Enqueued, payload.len()),
                Ok(Offered::Overflow(_)) => ledger.step(usize::MAX, Step::Gap, payload.len()),
                Ok(Offered::Closed)
                    if hub_refused && self.shared.closed.load(Ordering::Acquire) =>
                {
                    ledger.refused(payload.len());
                }
                _ => {}
            }
        }
        ledger.publish(&self.shared.published);
        drop(ledger);
        match result? {
            Offered::Queued(p) | Offered::Overflow(p) => Ok(p),
            Offered::TooLarge | Offered::Closed => Err(RemoteError::Gone),
        }
    }
    /// Carry one ring item to its subscriptions (MS-013 §5.4 ①~③): every
    /// active one is targeted and filtered ones settle, each owed one gets
    /// its copy, and copies still owed at the end become `not_offered`.
    /// `Err(Gone)` once sealed. `owed` is scratch for the owed ids.
    ///
    /// A ledger section makes copies of up to `ITEM_SECTION` bytes together,
    /// or one larger copy, so the remote thread never waits for more. The
    /// start shares the first section and the end the last: a small record
    /// takes one section for all its subscriptions.
    pub(crate) fn record_item(
        &self,
        record: crate::capture::CapturedRecord,
        payload: &[u8],
        original: bool,
        owed: &mut [u64],
    ) -> Result<(), RemoteError> {
        debug_assert_eq!(record.payload_len, payload.len());
        debug_assert!(owed.len() >= self.shared.limits.subscriptions);
        let (mut next, mut count) = (0, 0);
        loop {
            #[cfg(test)]
            if next > 0 {
                if let Some(between) = BETWEEN_SECTIONS.with(|h| h.borrow_mut().take()) {
                    between();
                }
            }
            // Declared before the ledger, so the handles drop after its guard:
            // a stream's last handle takes the ledger in its destructor (RV-304).
            let mut held = [const { None }; ITEM_HANDLES];
            let mut ledger = self.shared.ledger()?;
            if ledger.sealed {
                return Err(RemoteError::Gone);
            }
            if next == 0 {
                count = ledger.begin(&record, original, record.payload_len, owed);
            }
            let copies = (ITEM_SECTION / payload.len().max(1)).clamp(1, ITEM_HANDLES);
            for (place, &id) in held.iter_mut().zip(&owed[next..count]).take(copies) {
                // A missing handle is an ended stream: it stays owed.
                if let Ok(sub) = self.find(id) {
                    self.offer_owed(place.insert(sub), &mut ledger, record, payload, original);
                }
                next += 1;
            }
            let last = next == count;
            if last {
                ledger.finish();
            }
            ledger.publish(&self.shared.published);
            if last {
                return Ok(());
            }
        }
    }
    /// Offer the current item to one owed subscription (§5.4 ②) under the
    /// held ledger. Whatever the outcome, it is counted and the entry
    /// settles; a stream that already ended stays owed until the item ends.
    fn offer_owed(
        &self,
        sub: &Subscription,
        ledger: &mut Ledger,
        record: crate::capture::CapturedRecord,
        payload: &[u8],
        original: bool,
    ) {
        let Some((slot, bytes)) = ledger.owed(sub.id) else {
            return;
        };
        let step = if payload.len() > self.shared.limits.record_bytes {
            Step::TooLarge
        } else if let Ok(mut s) = sub.state.lock() {
            let copy = Queued {
                record,
                payload,
                original,
                generation: 1,
            };
            match self.enqueue(sub, &mut s, ledger, copy) {
                Ok(Offered::Queued(_)) => Step::Enqueued,
                Ok(Offered::Overflow(_)) => Step::Gap,
                Ok(Offered::TooLarge) => Step::TooLarge,
                Ok(Offered::Closed) => return,
                Err(_) => Step::AdapterFailed,
            }
        } else {
            Step::AdapterFailed
        };
        ledger.step(slot, step, bytes);
        ledger.settle(sub.id);
    }
    /// [`record_item`](Self::record_item) in three steps, for tests of what
    /// can happen between its sections: the start, returning the owed count.
    #[cfg(test)]
    pub(crate) fn begin_item(
        &self,
        record: &crate::capture::CapturedRecord,
        original: bool,
        owed: &mut [u64],
    ) -> Result<usize, RemoteError> {
        let mut ledger = self.shared.ledger()?;
        if ledger.sealed {
            return Err(RemoteError::Gone);
        }
        let count = ledger.begin(record, original, record.payload_len, owed);
        ledger.publish(&self.shared.published);
        Ok(count)
    }
    /// The copy for one owed subscription.
    #[cfg(test)]
    pub(crate) fn offer_item(
        &self,
        subscription: u64,
        record: crate::capture::CapturedRecord,
        payload: &[u8],
        original: bool,
    ) -> Result<(), RemoteError> {
        let Ok(sub) = self.find(subscription) else {
            return Ok(());
        };
        let mut ledger = self.shared.ledger()?;
        if ledger.sealed {
            return Err(RemoteError::Gone);
        }
        self.offer_owed(&sub, &mut ledger, record, payload, original);
        ledger.publish(&self.shared.published);
        Ok(())
    }
    /// The item's end.
    #[cfg(test)]
    pub(crate) fn end_item(&self) -> Result<(), RemoteError> {
        let mut ledger = self.shared.ledger()?;
        if ledger.sealed {
            return Err(RemoteError::Gone);
        }
        ledger.finish();
        ledger.publish(&self.shared.published);
        Ok(())
    }
    /// The network thread took a switch marker (MS-013 §5.6): it becomes the
    /// ring-position state a later subscription starts from, and goes to
    /// every active marker stream. `boundary` is one little-endian `u64` per
    /// producer; `ids` is scratch for the active stream IDs. A stream that
    /// joins after the update starts from this marker, so none gets it twice
    /// or misses it. `Err(Gone)` once sealed.
    pub(crate) fn take_marker(
        &self,
        epoch: u64,
        enabled: bool,
        at_ns: u64,
        boundary: &[u8],
        ids: &mut [u64],
    ) -> Result<(), RemoteError> {
        let count = {
            let ledger = self.shared.ledger()?;
            if ledger.sealed {
                return Err(RemoteError::Gone);
            }
            let mut r = self
                .shared
                .subs
                .lock()
                .map_err(|_| RemoteError::Transport)?;
            let Some(m) = r.marker.as_mut() else {
                return Err(RemoteError::Unsupported);
            };
            m.epoch = epoch;
            m.enabled = enabled;
            m.at_ns = at_ns;
            for (v, b) in m
                .boundary
                .iter_mut()
                .zip(boundary.chunks_exact(size_of::<u64>()))
            {
                let mut le = [0u8; 8];
                le.copy_from_slice(b);
                *v = u64::from_le_bytes(le);
            }
            let mut count = 0;
            for (id, _) in r.slots.iter().filter(|(_, s)| s.strong_count() > 0) {
                if count == ids.len() {
                    break;
                }
                ids[count] = *id;
                count += 1;
            }
            drop(ledger);
            count
        };
        for &id in &ids[..count] {
            // Found before the ledger, dropped after it (as `record_item`).
            let Ok(sub) = self.find(id) else {
                continue;
            };
            if !sub.markers {
                continue;
            }
            // Lock order ledger → registry → state; the values are copied
            // into the stream's place, nothing is allocated (RV-300).
            let mut ledger = self.shared.ledger()?;
            let r = self
                .shared
                .subs
                .lock()
                .map_err(|_| RemoteError::Transport)?;
            if let (Some(values), Ok(mut s)) = (r.marker.as_ref(), sub.state.lock()) {
                sub.place_marker(&mut s, &mut ledger, values);
            }
            drop(r);
            ledger.publish(&self.shared.published);
        }
        Ok(())
    }
    /// Supervisor's seal (§5.4 감독 정산 ②~④), one ledger section taken with
    /// `try_lock`: end every stream, settle the open item's owed copies as
    /// `not_offered`, count originals no item start took as `abandoned` up to
    /// the fixed L1 `copied`, and publish. Later network or remote thread
    /// transitions change nothing. `false` when the ledger was busy (retry
    /// next turn); repeating it changes nothing.
    pub(crate) fn try_seal(&self, copied: crate::routing::Volume) -> bool {
        let guard = match self.shared.ledger.try_lock() {
            Ok(ledger) => ledger,
            Err(std::sync::TryLockError::WouldBlock) => return false,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
        };
        let mut ledger = Held {
            guard,
            _hold: profiling::span(Section::HubLockHold),
        };
        // The host must not wait for the registry either (RV-294).
        let Some(registry) = self.try_registry() else {
            return false;
        };
        self.seal_with(&registry, &mut ledger, copied);
        true
    }

    /// The registry without waiting; `None` while another thread holds it.
    /// A poisoned registry is used as is: ending streams only reads it.
    fn try_registry(&self) -> Option<std::sync::MutexGuard<'_, Registry>> {
        match self.shared.subs.try_lock() {
            Ok(r) => Some(r),
            Err(std::sync::TryLockError::WouldBlock) => None,
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
        }
    }

    /// The seal under a ledger the caller holds (a test standing in for a
    /// busy lock elsewhere).
    #[cfg(test)]
    pub(crate) fn seal_held(&self, ledger: &mut Ledger, copied: crate::routing::Volume) {
        #[allow(clippy::unwrap_used)]
        let registry = self.shared.subs.lock().unwrap();
        self.seal_with(&registry, ledger, copied);
    }
    /// The seal under the held ledger and registry. Reachable streams end
    /// through their handles; the ledger then settles every slot still
    /// active from its own counts (a handle being dropped or poisoned,
    /// RV-293) and refuses later transitions. Streams end and no new one
    /// joins; management requests on the same listener keep working while
    /// the logger runs.
    fn seal_with(&self, registry: &Registry, ledger: &mut Ledger, copied: crate::routing::Volume) {
        if !ledger.sealed {
            self.end_all(registry, ledger);
            ledger.seal();
        }
        ledger.abandon(copied);
        ledger.publish(&self.shared.published);
    }
    /// End every registered stream under the held ledger. Each handle's end
    /// is counted before the temporary handle drops, so its `Drop` takes no lock.
    fn end_all(&self, registry: &Registry, ledger: &mut Ledger) {
        for sub in registry.slots.iter().filter_map(|(_, s)| s.upgrade()) {
            if let Ok(mut s) = sub.state.lock() {
                sub.end(&mut s, ledger, EndCause::Shutdown);
            } else {
                sub.ended.store(true, Ordering::Release);
            }
        }
        ledger.mark_ended();
    }
    /// The copy totals of a legacy (`remote()` tap) hub, shared so a reader
    /// outlives the hub and never takes the ledger lock. All zero on an
    /// accounting hub, whose counts are [`counts`](Self::counts).
    pub(crate) fn tap_tally(&self) -> Arc<TapTally> {
        self.shared.tally.clone()
    }
    /// The published L2/L3 counters, without the ledger lock (§5.4 Health).
    pub(crate) fn counts(&self) -> Snapshot {
        self.shared.published.snapshot()
    }
    /// Every counter group as of one publication, into `out` without
    /// allocating; `false` when a writer kept overlapping (RV-296).
    pub(crate) fn counts_into(&self, out: &mut Snapshot) -> bool {
        self.shared.published.consistent_into(out)
    }
    /// Sealed, queued copies and copies awaiting ACK (records), without
    /// allocating; `None` when the writer kept overlapping.
    pub(crate) fn pending(&self) -> Option<(bool, u64, u64)> {
        self.shared.published.pending()
    }
    /// Active subscriptions, published with the ledger's other counts.
    pub(crate) fn active_subscriptions(&self) -> u64 {
        self.shared.published.active()
    }
    /// Keep a real routing guard until receiver ACK/Unknown can be published.
    /// Failure returns the unchanged delivery for explicit host handling.
    pub fn offer_delivery<'owner>(
        &self,
        subscription: u64,
        delivery: Delivery<'owner>,
        original: bool,
        generation: u64,
    ) -> Result<RemoteDelivery<'owner>, (RemoteError, Delivery<'owner>)> {
        match self.offer(
            subscription,
            delivery.record(),
            delivery.payload(),
            original,
            generation,
        ) {
            Ok(ack) => Ok(RemoteDelivery {
                delivery: Some(delivery),
                ack,
            }),
            Err(error) => Err((error, delivery)),
        }
    }
    /// Discard queued/unacknowledged old generations; already copied/in-flight
    /// network bytes cannot be recalled. Receiver must also filter generations.
    pub fn discard_generations(
        &self,
        subscription: u64,
        generation: u64,
    ) -> Result<(), RemoteError> {
        let sub = self.find(subscription)?;
        let mut ledger = self.shared.ledger()?;
        let mut s = sub.state.lock().map_err(|_| RemoteError::Transport)?;
        for t in &s.records {
            if t.chunk.generation != generation {
                let _ = t
                    .status
                    .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire);
            }
        }
        sub.expire(&mut s, &mut ledger, Instant::now());
        sub.purge(&mut s, &mut ledger);
        drop(s);
        ledger.publish(&self.shared.published);
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn ack(&self, ack: Ack, peer: SocketAddr) -> Result<(), RemoteError> {
        self.ack_batch(vec![ack], peer)
    }
    /// Settle one Ack RPC's items of a single subscription in order, stopping
    /// at the first failure. A batch longer than that subscription's window is
    /// rejected before any item is applied (ADR-015).
    pub(crate) fn ack_batch(&self, acks: Vec<Ack>, peer: SocketAddr) -> Result<(), RemoteError> {
        let Some(first) = acks.first() else {
            return Err(RemoteError::InvalidInput);
        };
        let sub = self.find(first.subscription)?;
        if peer != sub.peer {
            return Err(RemoteError::PermissionDenied);
        }
        if acks.len() > sub.records || acks.iter().any(|a| a.subscription != sub.id) {
            return Err(RemoteError::InvalidInput);
        }
        acks.chunks(ACK_SECTION)
            .try_for_each(|part| sub.ack_all(part))
    }
    pub(crate) async fn request(
        &self,
        request: ManagementRequest,
    ) -> Result<ManagementReply, RemoteError> {
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(RemoteError::Gone);
        }
        let permit = self
            .shared
            .command_permits
            .clone()
            .try_acquire_owned()
            .map_err(|_| RemoteError::Limit)?;
        let (tx, rx) = oneshot::channel();
        self.shared
            .commands
            .try_send(Command {
                request,
                reply: Some(tx),
                _permit: permit,
                _shared: self.shared.clone(),
            })
            .map_err(|_| RemoteError::Limit)?;
        tokio::time::timeout(self.shared.limits.request_timeout, rx)
            .await
            .map_err(|_| RemoteError::TimedOut)?
            .map_err(|_| RemoteError::Gone)?
    }
    /// Stop stream admission and mark all pending transfers Unknown. Host-owned
    /// commands/actual IO still retain their permits until the host drops them.
    pub fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
        if let Ok(mut ledger) = self.shared.ledger() {
            if let Ok(registry) = self.shared.subs.lock() {
                self.end_all(&registry, &mut ledger);
            }
            ledger.publish(&self.shared.published);
        }
    }
    /// `close` for the logger's host, which must not wait (MS-013 §5.9):
    /// admission stops at once; `false` when the ledger was busy and the
    /// streams were not ended yet (call again next turn).
    pub(crate) fn try_close(&self) -> bool {
        self.shared.closed.store(true, Ordering::Release);
        let guard = match self.shared.ledger.try_lock() {
            Ok(ledger) => ledger,
            Err(std::sync::TryLockError::WouldBlock) => return false,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
        };
        let mut ledger = Held {
            guard,
            _hold: profiling::span(Section::HubLockHold),
        };
        let Some(registry) = self.try_registry() else {
            return false;
        };
        self.end_all(&registry, &mut ledger);
        drop(registry);
        ledger.publish(&self.shared.published);
        true
    }
}
/// The held ledger. With `profiling` it times the wait and the hold and
/// counts contended acquisitions (MS-013 K14).
pub(crate) struct Held<'a> {
    guard: std::sync::MutexGuard<'a, Ledger>,
    _hold: profiling::Span,
}
impl std::ops::Deref for Held<'_> {
    type Target = Ledger;
    fn deref(&self) -> &Ledger {
        &self.guard
    }
}
impl std::ops::DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Ledger {
        &mut self.guard
    }
}
impl Shared {
    fn ledger(&self) -> Result<Held<'_>, RemoteError> {
        let wait = profiling::span(Section::HubLockWait);
        let guard = match self.ledger.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => {
                profiling::add(Counter::HubLockContended, 1);
                self.ledger.lock().map_err(|_| RemoteError::Transport)?
            }
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(RemoteError::Transport),
        };
        drop(wait);
        Ok(Held {
            guard,
            _hold: profiling::span(Section::HubLockHold),
        })
    }
}
#[cfg(test)]
impl Subscription {
    pub(crate) fn slot_for_test(&self) -> usize {
        self.slot
    }
    /// Whether this stream's state lock is free right now (RV-369).
    pub(crate) fn state_free_for_test(&self) -> bool {
        self.state.try_lock().is_ok()
    }
    /// Poison this stream's state lock (a panic while it was held).
    pub(crate) fn poison_for_test(&self) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = self.state.lock();
            panic!("poison the subscription state for a test");
        }));
    }
}
#[cfg(test)]
impl Shared {
    #[allow(clippy::unwrap_used)]
    pub(crate) fn ledger_for_test(&self) -> std::sync::MutexGuard<'_, Ledger> {
        self.ledger.lock().unwrap()
    }
    /// Hold the stream registry (as a lookup on another thread would).
    #[allow(clippy::unwrap_used)]
    pub(crate) fn registry_for_test(&self) -> impl Drop + '_ {
        self.subs.lock().unwrap()
    }
    pub(crate) fn published_for_test(&self) -> &Published {
        &self.published
    }
}
/// Test builds: whether this thread is inside a registry lookup.
#[cfg(test)]
mod lookup {
    use std::cell::Cell;
    thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
    }
    pub(super) fn active() -> bool {
        ACTIVE.with(Cell::get)
    }
    pub(super) struct Mark;
    impl Mark {
        pub(super) fn enter() -> Self {
            ACTIVE.with(|a| a.set(true));
            Self
        }
    }
    impl Drop for Mark {
        fn drop(&mut self) {
            ACTIVE.with(|a| a.set(false));
        }
    }
}
