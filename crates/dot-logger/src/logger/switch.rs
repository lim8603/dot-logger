//! Transmit switch of the network output (MS-013 §5.6, API §25.4, ADR-019,
//! TASK-052 S1).
//!
//! One state cell per command. Every outcome is decided by exactly one CAS
//! out of `Pending` (or `Committed`); the side that loses a CAS has no
//! effect, so a command never has two results. The host commits, changes
//! the observe state, writes the receipt and publishes the logger epoch as
//! its last step, then moves `Committed → Applied`. Outside the host a cell
//! is settled only on the host-only exit mark `host_exited`, never on
//! `worker_failed` (RV-261). Commands wait in five slots (queue 4 +
//! processing 1); settled ones go to an eight-entry history first and only
//! then leave their slot (RV-272).
//!
//! The host side allocates nothing: the queue and history keep their
//! capacity, and each cell's receipt buffer is sized by the caller.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::sync::warm_mutex;

/// Wait for a `Committed` command to become `Applied` beyond the deadline.
pub(crate) const GRACE: Duration = Duration::from_millis(100);
/// Backup recheck period of a waiting caller.
const RECHECK: Duration = Duration::from_millis(10);
/// Queued commands.
const QUEUE: usize = 4;
/// Unterminated commands: the queue and the one being processed.
const UNTERMINATED: usize = QUEUE + 1;
/// Settled commands kept for `switch_status`.
const HISTORY: usize = 8;

/// Opaque number of one switch command, unique within a logger, from 1.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CommandId(u64);

/// What a switch command did (API §25.4). Only values the host owns.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct SwitchReceipt {
    /// The switch epoch after this command (the current one if it changed
    /// nothing).
    pub epoch: u64,
    /// The command changed the switch.
    pub changed: bool,
    /// When it took effect: monotonic nanoseconds since the logger started,
    /// the base [`Writer::try_log`](super::Writer::try_log) stamps records
    /// with.
    pub at_ns: u64,
    /// Per producer (index = `producer_id`): the lowest `accepted_seq` this
    /// decision applies to — the next sequence the dispatcher takes from that
    /// producer when it took effect. A lower bound: the first record actually
    /// copied after switching on can be later.
    pub boundary: Vec<u64>,
}

/// Why [`Logger::set_output_enabled`](super::Logger::set_output_enabled)
/// returned without a confirmed receipt (API §25.4).
///
/// `Closing`, `Busy`, `Timeout` and `WorkerFailed` guarantee the command
/// had no effect. `Committed` and `HostFailed` carry the command's ID and
/// the epoch it publishes; [`Logger::switch_status`](super::Logger::switch_status)
/// and [`Logger::output_state`](super::Logger::output_state) resolve them
/// later: an `epoch` from `output_state(name)` at least the command's
/// epoch means it was published.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SwitchError {
    /// No network output has this name (file outputs and the `remote()` tap
    /// have no switch).
    NotFound,
    /// Shutdown started, admission closed, or a worker failed. Not applied.
    Closing,
    /// Five commands are still unsettled, or the ring has no room for the
    /// switch marker. Not applied.
    Busy,
    /// The deadline passed before the command was committed. Not applied.
    Timeout,
    /// The default worker ended before committing the command. Not applied.
    WorkerFailed,
    /// Committed, but its publication was not confirmed within the deadline
    /// plus 100 ms. If the worker resumes, the change takes effect exactly
    /// once; if it ends first, the command becomes `HostFailed`.
    Committed {
        /// The command.
        id: CommandId,
        /// Epoch the command publishes.
        epoch: u64,
    },
    /// Committed, then the worker ended before publishing the epoch. Part of
    /// the change (the observe state, a marker) may have happened; no later
    /// record is affected, because the logger distributes nothing more.
    HostFailed {
        /// The command.
        id: CommandId,
        /// Epoch the command would have published.
        epoch: u64,
    },
}
impl fmt::Display for SwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "output switch failed: {self:?}")
    }
}
impl std::error::Error for SwitchError {}

/// Current result of a command returned as `Committed` or `HostFailed`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SwitchStatus {
    /// Committed; publication not confirmed yet.
    Committed,
    /// Published.
    Applied(SwitchReceipt),
    /// The worker ended after committing and before publishing.
    HostFailed,
    /// No longer kept (eight later commands settled). Compare the command's
    /// epoch with [`OutputState::epoch`]: at least that epoch means it was
    /// published.
    Unknown,
}

/// Published switch state of one network output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct OutputState {
    /// Starts at 0; each change advances it by one as its last step.
    pub epoch: u64,
    /// Whether records are copied to the network output.
    pub enabled: bool,
    /// Active subscriptions of the output.
    pub subscribers: usize,
}

// Cell word: tag in the top byte, the committed epoch below.
const PENDING: u64 = 0;
const CANCELLED: u64 = 1;
const CLOSING: u64 = 2;
const BUSY: u64 = 3;
/// `host_exited` seen before the commit: the caller's `WorkerFailed`.
const EXITED: u64 = 4;
const COMMITTED: u64 = 5;
const APPLIED: u64 = 6;
const HOST_FAILED: u64 = 7;
const EPOCH_MASK: u64 = (1 << 56) - 1;
fn word(tag: u64, epoch: u64) -> u64 {
    (tag << 56) | (epoch & EPOCH_MASK)
}
fn tag(w: u64) -> u64 {
    w >> 56
}
fn epoch_of(w: u64) -> u64 {
    w & EPOCH_MASK
}

/// Receipt storage; its `boundary` keeps the capacity the caller gave it.
struct Stored {
    epoch: u64,
    changed: bool,
    at_ns: u64,
    boundary: Vec<u64>,
}

/// One live cell's share of the reservation; returned when the cell is
/// freed, whichever thread drops it last (RV-340).
struct Live(Arc<AtomicUsize>);
impl Drop for Live {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Cell {
    id: u64,
    enabled: bool,
    deadline: Instant,
    state: AtomicU64,
    /// Written by the host before the outcome CAS; read only after
    /// `Applied` was observed. A host that loses the CAS leaves it unread
    /// (RV-344): a cell that is not `Applied` never exposes it.
    receipt: Mutex<Stored>,
    _live: Live,
}
impl Cell {
    fn cas(&self, from: u64, to: u64) -> bool {
        self.state
            .compare_exchange(from, to, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    fn load(&self) -> u64 {
        self.state.load(Ordering::Acquire)
    }
    /// Read only after `Applied` was observed.
    fn receipt(&self) -> SwitchReceipt {
        let r = lock(&self.receipt);
        SwitchReceipt {
            epoch: r.epoch,
            changed: r.changed,
            at_ns: r.at_ns,
            boundary: r.boundary.clone(),
        }
    }
    fn write_receipt(&self, epoch: u64, changed: bool, at_ns: u64, target: &dyn Target) {
        let mut r = lock(&self.receipt);
        r.epoch = epoch;
        r.changed = changed;
        r.at_ns = at_ns;
        // Within the capacity the caller reserved: no allocation here.
        let len = r.boundary.capacity();
        r.boundary.clear();
        r.boundary.resize(len, 0);
        target.cursors(&mut r.boundary);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A caller-side lock that gives up at `deadline`: another thread holding
/// the lock never extends a caller's bound (RV-336).
fn lock_until<T>(m: &Mutex<T>, deadline: Instant) -> Option<MutexGuard<'_, T>> {
    loop {
        match m.try_lock() {
            Ok(guard) => return Some(guard),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(LOCK_RETRY);
    }
}

/// Pause between caller lock attempts.
const LOCK_RETRY: Duration = Duration::from_micros(50);

/// Published `(epoch, enabled)` as one word, so a reader never pairs an
/// old epoch with a new state (RV-338).
fn pack(epoch: u64, enabled: bool) -> u64 {
    (epoch << 1) | u64::from(enabled)
}
fn unpack(w: u64) -> (u64, bool) {
    (w >> 1, w & 1 == 1)
}

/// What the host gives a command: the dispatcher's copy observer.
pub(crate) trait Target {
    /// The observer currently copies.
    fn enabled(&self) -> bool;
    /// Change the observer's switch (⑥).
    fn set_enabled(&mut self, enabled: bool);
    /// Next `accepted_seq` per producer the dispatcher takes; `out` has one
    /// entry per producer.
    fn cursors(&self, out: &mut [u64]);
    /// The ring's control area has room for one switch marker (③).
    fn marker_room(&self) -> bool;
}

/// What the host reads anew for each command (RV-339).
pub(crate) struct Now<'a> {
    /// Shutdown started, admission closed or a worker failed.
    pub(crate) closing: &'a dyn Fn() -> bool,
    /// The monotonic time and its nanoseconds since the logger started.
    pub(crate) clock: &'a dyn Fn() -> (Instant, u64),
}

/// Test-only host hook points (EV-140: random races alone missed a CAS).
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum At {
    /// The host saw the cell `Pending` and has not decided yet; every
    /// outcome CAS (①–⑤) follows.
    BeforeDecision,
    /// The host decided ⑤ and is about to CAS `Pending → Committed`.
    BeforeCommitCas,
    AfterCommit,
    BeforeEpoch,
    AfterEpoch,
    /// The settled command is in the history; its slot is not freed yet.
    Relocating,
}
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Act {
    Pause,
    Panic,
}
#[cfg(test)]
#[derive(Default)]
struct Gate {
    paused: bool,
    released: bool,
    die: bool,
}
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Hooks {
    armed: Mutex<Option<(At, Act)>>,
    gate: (Mutex<Gate>, Condvar),
    /// ③ reports no room while set (S2 fills the real control area).
    pub(crate) no_marker_room: AtomicBool,
}
/// Bound of every test-hook wait, so a failing test ends instead of hanging.
#[cfg(test)]
const HOOK_WAIT: Duration = Duration::from_secs(10);

/// Switch state of the logger's network output, shared by the host and the
/// `Logger` handle.
pub(crate) struct Switch {
    queue: Mutex<VecDeque<Arc<Cell>>>,
    processing: Mutex<Option<Arc<Cell>>>,
    history: Mutex<VecDeque<Arc<Cell>>>,
    next_id: AtomicU64,
    /// Published `pack(epoch, enabled)`. The epoch advances only as the last
    /// step of a change (⑥), so `epoch >= e` means published.
    published: AtomicU64,
    /// Set by the host thread once `run` returned or unwound.
    host_exited: AtomicBool,
    wake: (Mutex<u64>, Condvar),
    /// Live cells: admitted before a cell is allocated (RV-340).
    live: Arc<AtomicUsize>,
    producers: usize,
    #[cfg(test)]
    pub(crate) hooks: Hooks,
}

/// Cells that can be alive at once: the unterminated slots and the history.
/// A caller still holding a cell evicted from the history keeps its share,
/// so a new request is `Busy` until it lets go.
const CELLS: usize = UNTERMINATED + HISTORY;

/// Bytes the switch keeps in the control partition (API §25.4): every live
/// cell with its receipt buffer and lock, the queue and history buffers,
/// the switch's locks and condvar, and the live counter.
pub(crate) fn control_bytes(producers: usize) -> Option<usize> {
    let receipt = producers.checked_mul(size_of::<u64>())?;
    let arc = 2 * size_of::<usize>(); // strong and weak counts
    let cell = size_of::<Cell>()
        .checked_add(arc)?
        .checked_add(receipt)?
        .checked_add(crate::sync::MUTEX_BYTES)?;
    CELLS
        .checked_mul(cell)?
        .checked_add(size_of::<Switch>())?
        .checked_add((QUEUE + HISTORY) * size_of::<Arc<Cell>>())?
        .checked_add(4 * crate::sync::MUTEX_BYTES)?
        .checked_add(crate::sync::CONDVAR_BYTES)?
        .checked_add(arc + size_of::<AtomicUsize>())
}

impl Switch {
    pub(crate) fn new(producers: usize, enabled: bool) -> Self {
        let wake = (warm_mutex(0), Condvar::new());
        // Apple condvars allocate on first use: do it here, not in the host.
        wake.1.notify_all();
        Self {
            queue: warm_mutex(VecDeque::with_capacity(QUEUE)),
            processing: warm_mutex(None),
            history: warm_mutex(VecDeque::with_capacity(HISTORY)),
            next_id: AtomicU64::new(1),
            published: AtomicU64::new(pack(0, enabled)),
            host_exited: AtomicBool::new(false),
            wake,
            live: Arc::new(AtomicUsize::new(0)),
            producers,
            #[cfg(test)]
            hooks: Hooks::default(),
        }
    }

    /// Published `(epoch, enabled)`, as one value.
    pub(crate) fn state(&self) -> (u64, bool) {
        unpack(self.published.load(Ordering::Acquire))
    }

    fn epoch(&self) -> u64 {
        self.state().0
    }

    fn notify(&self) {
        *lock(&self.wake.0) += 1;
        self.wake.1.notify_all();
    }

    /// The host thread ended: no host code touches cells, the observe
    /// state or the epoch any more.
    pub(crate) fn host_exited(&self) {
        self.host_exited.store(true, Ordering::Release);
        self.notify();
    }

    #[cfg(test)]
    pub(crate) fn arm(&self, at: At, act: Act) {
        *lock(&self.hooks.armed) = Some((at, act));
        let mut g = lock(&self.hooks.gate.0);
        *g = Gate::default();
    }
    /// Wait until the host paused at the armed hook (bounded).
    #[cfg(test)]
    pub(crate) fn wait_paused(&self) {
        let (m, cv) = &self.hooks.gate;
        let mut g = lock(m);
        let begun = Instant::now();
        while !g.paused {
            assert!(
                begun.elapsed() < HOOK_WAIT,
                "the host never reached the hook"
            );
            g = cv
                .wait_timeout(g, Duration::from_millis(10))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
    #[cfg(test)]
    pub(crate) fn release(&self, die: bool) {
        let (m, cv) = &self.hooks.gate;
        let mut g = lock(m);
        g.released = true;
        g.die = die;
        cv.notify_all();
    }
    #[cfg(test)]
    fn hook(&self, at: At) {
        let armed = {
            let mut armed = lock(&self.hooks.armed);
            match *armed {
                Some((h, act)) if h == at => {
                    *armed = None;
                    Some(act)
                }
                _ => None,
            }
        };
        match armed {
            Some(Act::Panic) => panic!("injected switch host panic at {at:?}"),
            Some(Act::Pause) => {
                let (m, cv) = &self.hooks.gate;
                let mut g = lock(m);
                g.paused = true;
                cv.notify_all();
                let begun = Instant::now();
                // A test that never releases still ends: the host resumes.
                while !g.released && begun.elapsed() < HOOK_WAIT {
                    g = cv
                        .wait_timeout(g, Duration::from_millis(10))
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .0;
                }
                if g.die {
                    drop(g);
                    panic!("injected switch host panic after pause at {at:?}");
                }
            }
            None => {}
        }
    }

    // ------------------------------------------------------------- host side

    /// Settle the commands queued when the call began, one at a time (host
    /// thread only). Commands arriving meanwhile wait for the next turn, so
    /// a steady stream of requests cannot hold up dispatch or shutdown
    /// (RV-337).
    pub(crate) fn serve(&self, target: &mut dyn Target, now: &Now<'_>) {
        let queued = lock(&self.queue).len();
        for _ in 0..queued {
            if !self.step(target, now) {
                break;
            }
        }
    }

    fn step(&self, target: &mut dyn Target, now: &Now<'_>) -> bool {
        let cell = {
            let mut queue = lock(&self.queue);
            // Cells their callers already settled are dropped here.
            let cell = loop {
                let Some(cell) = queue.pop_front() else {
                    return false;
                };
                if tag(cell.load()) == PENDING {
                    break cell;
                }
            };
            *lock(&self.processing) = Some(Arc::clone(&cell));
            cell
        };
        let pending = word(PENDING, 0);
        // The caller can still cancel up to the host's own CAS.
        if cell.load() == pending {
            #[cfg(test)]
            self.hook(At::BeforeDecision);
            // Read for this command, not for the whole turn (RV-339).
            let closing = (now.closing)();
            let (at, at_ns) = (now.clock)();
            if closing {
                // ①
                cell.cas(pending, word(CLOSING, 0));
            } else if cell.enabled == target.enabled() {
                // ② Same state: a no-effect answer, still one CAS. The
                // receipt is prepared first; if the caller's cancel wins,
                // nothing reads it (RV-344).
                let epoch = self.epoch();
                cell.write_receipt(epoch, false, at_ns, target);
                cell.cas(pending, word(APPLIED, epoch));
            } else if !self.marker_room(target) {
                // ③
                cell.cas(pending, word(BUSY, 0));
            } else if at >= cell.deadline {
                // ④
                cell.cas(pending, word(CANCELLED, 0));
            } else {
                // ⑤ The host is the only writer of the published word.
                let e = self.epoch() + 1;
                #[cfg(test)]
                self.hook(At::BeforeCommitCas);
                if cell.cas(pending, word(COMMITTED, e)) {
                    #[cfg(test)]
                    self.hook(At::AfterCommit);
                    // ⑥ observe state, (S2: marker), receipt, then the
                    // epoch and state together as the last step.
                    target.set_enabled(cell.enabled);
                    cell.write_receipt(e, true, at_ns, target);
                    #[cfg(test)]
                    self.hook(At::BeforeEpoch);
                    self.published
                        .store(pack(e, cell.enabled), Ordering::Release);
                    #[cfg(test)]
                    self.hook(At::AfterEpoch);
                    // ⑦ Only the living host leaves Committed this way.
                    cell.cas(word(COMMITTED, e), word(APPLIED, e));
                }
            }
        }
        // RV-272: into the history first, then free the slot, so a lookup
        // never misses the command. Only IDs handed out are kept.
        if matches!(tag(cell.load()), APPLIED | HOST_FAILED | COMMITTED) {
            let mut history = lock(&self.history);
            if history.len() == HISTORY {
                history.pop_front();
            }
            history.push_back(Arc::clone(&cell));
        }
        #[cfg(test)]
        self.hook(At::Relocating);
        *lock(&self.processing) = None;
        self.notify();
        true
    }

    fn marker_room(&self, target: &dyn Target) -> bool {
        #[cfg(test)]
        if self.hooks.no_marker_room.load(Ordering::Acquire) {
            return false;
        }
        target.marker_room()
    }

    // ----------------------------------------------------------- caller side

    /// Submit and wait (management threads only). Returns by the deadline
    /// plus `GRACE`, whoever holds the switch's locks (RV-336).
    pub(crate) fn set(
        &self,
        enabled: bool,
        timeout: Duration,
    ) -> Result<SwitchReceipt, SwitchError> {
        let deadline = super::budget::later(Instant::now(), timeout);
        let cell = self.submit(enabled, deadline)?;
        self.wait(&cell)
    }

    /// Take one live-cell share, or `None` when every share is in use.
    fn admit(&self) -> Option<Live> {
        self.live
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < CELLS).then_some(n + 1)
            })
            .ok()
            .map(|_| Live(Arc::clone(&self.live)))
    }

    fn submit(&self, enabled: bool, deadline: Instant) -> Result<Arc<Cell>, SwitchError> {
        let mut live = self.admit();
        if live.is_none() {
            // Settled cells still queued hold shares: drop them and retry.
            let mut queue = lock_until(&self.queue, deadline).ok_or(SwitchError::Timeout)?;
            queue.retain(|c| tag(c.load()) == PENDING);
            drop(queue);
            live = self.admit();
        }
        let live = live.ok_or(SwitchError::Busy)?;
        // Allocated after admission and outside the locks the host takes.
        let mut cell = Arc::new(Cell {
            id: 0,
            enabled,
            deadline,
            state: AtomicU64::new(word(PENDING, 0)),
            receipt: warm_mutex(Stored {
                epoch: 0,
                changed: false,
                at_ns: 0,
                boundary: Vec::with_capacity(self.producers),
            }),
            _live: live,
        });
        let mut queue = lock_until(&self.queue, deadline).ok_or(SwitchError::Timeout)?;
        queue.retain(|c| tag(c.load()) == PENDING);
        let processing = lock_until(&self.processing, deadline).ok_or(SwitchError::Timeout)?;
        let unterminated = |c: &Arc<Cell>| matches!(tag(c.load()), PENDING | COMMITTED);
        let busy = queue.len() + usize::from(processing.as_ref().is_some_and(unterminated));
        drop(processing);
        if queue.len() >= QUEUE || busy >= UNTERMINATED {
            return Err(SwitchError::Busy);
        }
        // Not shared yet: set the ID in place.
        if let Some(c) = Arc::get_mut(&mut cell) {
            c.id = self.next_id.fetch_add(1, Ordering::AcqRel);
        }
        queue.push_back(Arc::clone(&cell));
        Ok(cell)
    }

    /// `host_exited` settlement of a Committed cell (⑦ on the host's behalf).
    fn settle_exited(&self, cell: &Cell, e: u64) {
        if self.epoch() >= e {
            cell.cas(word(COMMITTED, e), word(APPLIED, e));
        } else {
            cell.cas(word(COMMITTED, e), word(HOST_FAILED, e));
        }
    }

    /// The caller's cancel CAS out of `Pending` (deadline or `host_exited`).
    /// The queue slot is reclaimed by the host or the next submit, never
    /// here: a settled caller returns at once (RV-336).
    fn cancel(&self, cell: &Cell, to: u64) -> bool {
        cell.cas(word(PENDING, 0), word(to, 0))
    }

    fn wait(&self, cell: &Cell) -> Result<SwitchReceipt, SwitchError> {
        let grace_end = cell.deadline.checked_add(GRACE).unwrap_or(cell.deadline);
        let id = CommandId(cell.id);
        loop {
            let w = cell.load();
            let now = Instant::now();
            let until = match tag(w) {
                APPLIED => return Ok(cell.receipt()),
                CLOSING => return Err(SwitchError::Closing),
                BUSY => return Err(SwitchError::Busy),
                CANCELLED => return Err(SwitchError::Timeout),
                EXITED => return Err(SwitchError::WorkerFailed),
                HOST_FAILED => {
                    return Err(SwitchError::HostFailed {
                        id,
                        epoch: epoch_of(w),
                    });
                }
                PENDING => {
                    if self.host_exited.load(Ordering::Acquire) {
                        // A dead host commits nothing: not applied.
                        self.cancel(cell, EXITED);
                        continue;
                    }
                    if now >= cell.deadline {
                        self.cancel(cell, CANCELLED);
                        continue;
                    }
                    cell.deadline
                }
                COMMITTED => {
                    if self.host_exited.load(Ordering::Acquire) {
                        self.settle_exited(cell, epoch_of(w));
                        continue;
                    }
                    if now >= grace_end {
                        return Err(SwitchError::Committed {
                            id,
                            epoch: epoch_of(w),
                        });
                    }
                    grace_end
                }
                _ => return Err(SwitchError::WorkerFailed),
            };
            let wait = RECHECK.min(until.saturating_duration_since(now));
            match self.wake.0.try_lock() {
                Ok(g) => {
                    // Recheck under the lock: a notify between the load and
                    // here would otherwise wait for the recheck period.
                    if cell.load() != w || self.host_exited.load(Ordering::Acquire) {
                        continue;
                    }
                    let _ = self.wake.1.wait_timeout(g, wait);
                }
                // The host is notifying (or the lock is poisoned): look again
                // shortly instead of waiting for the lock.
                Err(_) => std::thread::sleep(wait.min(Duration::from_millis(1))),
            }
        }
    }

    fn find(&self, id: u64) -> Option<Arc<Cell>> {
        let pick = |c: &Arc<Cell>| (c.id == id).then(|| Arc::clone(c));
        // Processing before history: a command moves history-first, so one
        // of the two always holds it (RV-272).
        if let Some(c) = lock(&self.processing).as_ref().and_then(pick) {
            return Some(c);
        }
        if let Some(c) = lock(&self.history).iter().find_map(pick) {
            return Some(c);
        }
        lock(&self.queue).iter().find_map(pick)
    }

    pub(crate) fn status(&self, id: CommandId) -> SwitchStatus {
        let Some(cell) = self.find(id.0) else {
            return SwitchStatus::Unknown;
        };
        let w = cell.load();
        if tag(w) == COMMITTED && self.host_exited.load(Ordering::Acquire) {
            self.settle_exited(&cell, epoch_of(w));
        }
        match tag(cell.load()) {
            COMMITTED => SwitchStatus::Committed,
            APPLIED => SwitchStatus::Applied(cell.receipt()),
            HOST_FAILED => SwitchStatus::HostFailed,
            _ => SwitchStatus::Unknown,
        }
    }
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
