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
#[cfg(test)]
use std::sync::Condvar;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::sync::warm_mutex;

/// Wait for a `Committed` command to become `Applied` beyond the deadline.
pub(crate) const GRACE: Duration = Duration::from_millis(100);
/// Recheck period of a waiting caller (the only way it learns a result).
const RECHECK: Duration = Duration::from_millis(1);
/// Queued commands.
const QUEUE: usize = 4;
/// Unterminated commands: the queue and the one being processed.
const UNTERMINATED: usize = QUEUE + 1;
/// Settled commands kept for `switch_status`.
const HISTORY: usize = 8;

/// Opaque number of one switch command, unique within a logger, from 1.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CommandId(u64);

/// What a switch command did (API §25.4). Only values the host owns. The
/// per-producer boundary goes into the caller's buffer, not here, so that
/// returning a receipt allocates nothing (REV-092 RV-349).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    /// once; if it ends first, the command becomes `Applied` when the epoch
    /// was already published, otherwise `HostFailed`.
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
    /// The boundary buffer is neither empty nor [`OutputState::producers`]
    /// long. Checked first: no command was made, nothing was written.
    BoundaryLength {
        /// The length the buffer must have.
        producers: usize,
    },
}
impl fmt::Display for SwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "output switch failed: {self:?}")
    }
}
impl std::error::Error for SwitchError {}

/// Current result of a command returned as `Committed` or `HostFailed`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    /// Producers of the logger: the length of the boundary buffer
    /// [`Logger::set_output_enabled`](super::Logger::set_output_enabled) and
    /// [`Logger::switch_status`](super::Logger::switch_status) fill.
    pub producers: usize,
    /// Calls of `set_output_enabled` that returned after their deadline plus
    /// 100 ms (REV-092 RV-350·352). The clock is read inside the call as the
    /// last step before it returns, so this counts every delay inside the
    /// call — a late wake-up from a sleep, preemption, a caller holding the
    /// queue lock — but not the way back into your code after that read. A
    /// `Committed` return comes after the call saw its grace end, so it is
    /// normally counted, by however late that check ran.
    pub late_returns: u64,
    /// The largest such overrun past the deadline plus 100 ms, measured the
    /// same way.
    pub max_late: Duration,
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

/// One command's state. The `CELLS` cells are built at start and reused:
/// a submit takes a cell no one else holds, so neither a submit nor the
/// host allocates (REV-092 RV-336·340). Every field is atomic, so reading
/// a receipt takes no lock either.
struct Cell {
    id: AtomicU64,
    enabled: AtomicBool,
    /// Deadline, nanoseconds after `Switch::base`.
    deadline_ns: AtomicU64,
    state: AtomicU64,
    // Receipt: written by the host before the outcome CAS (Release), read
    // only after `Applied` was observed (Acquire). A host that loses the
    // CAS leaves it unread (RV-344): a cell that is not `Applied` never
    // exposes it.
    receipt_epoch: AtomicU64,
    receipt_changed: AtomicBool,
    receipt_at_ns: AtomicU64,
    boundary: Box<[AtomicU64]>,
}
impl Cell {
    fn new(producers: usize) -> Self {
        Self {
            id: AtomicU64::new(0),
            enabled: AtomicBool::new(false),
            deadline_ns: AtomicU64::new(0),
            state: AtomicU64::new(word(CANCELLED, 0)),
            receipt_epoch: AtomicU64::new(0),
            receipt_changed: AtomicBool::new(false),
            receipt_at_ns: AtomicU64::new(0),
            boundary: (0..producers).map(|_| AtomicU64::new(0)).collect(),
        }
    }
    fn id(&self) -> u64 {
        self.id.load(Ordering::Acquire)
    }
    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }
    fn cas(&self, from: u64, to: u64) -> bool {
        self.state
            .compare_exchange(from, to, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    fn load(&self) -> u64 {
        self.state.load(Ordering::Acquire)
    }
    /// Read only after `Applied` was observed. Copies the boundary into
    /// `out` (empty: not wanted; otherwise one entry per producer, checked
    /// by the caller) — no allocation (RV-349).
    fn receipt(&self, out: &mut [u64]) -> SwitchReceipt {
        for (o, b) in out.iter_mut().zip(self.boundary.iter()) {
            *o = b.load(Ordering::Relaxed);
        }
        SwitchReceipt {
            epoch: self.receipt_epoch.load(Ordering::Relaxed),
            changed: self.receipt_changed.load(Ordering::Relaxed),
            at_ns: self.receipt_at_ns.load(Ordering::Relaxed),
        }
    }
    /// Host only, before the outcome CAS that publishes it.
    fn write_receipt(
        &self,
        epoch: u64,
        changed: bool,
        at_ns: u64,
        target: &dyn Target,
        scratch: &mut [u64],
    ) {
        self.receipt_epoch.store(epoch, Ordering::Relaxed);
        self.receipt_changed.store(changed, Ordering::Relaxed);
        self.receipt_at_ns.store(at_ns, Ordering::Relaxed);
        target.cursors(scratch);
        for (slot, v) in self.boundary.iter().zip(scratch.iter()) {
            slot.store(*v, Ordering::Relaxed);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The lock if it is free now.
fn try_lock<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match m.try_lock() {
        Ok(guard) => Some(guard),
        Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// A caller-side lock that gives up at `deadline`: another thread holding
/// the lock never extends a caller's bound (RV-336). A lock got only after
/// the deadline is let go at once (RV-359): nothing may be admitted late.
fn lock_until<'m, T>(
    m: &'m Mutex<T>,
    deadline: Instant,
    pause: &dyn Fn(),
    late: &dyn Fn(),
) -> Option<MutexGuard<'m, T>> {
    loop {
        if let Some(guard) = try_lock(m) {
            if Instant::now() < deadline {
                return Some(guard);
            }
            late();
            return None;
        }
        if Instant::now() >= deadline {
            return None;
        }
        pause();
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
    /// Put the change's marker in the ring after the records copied so far
    /// (⑥, MS-013 §5.6 「링 안 순서」). Called after `set_enabled` with the
    /// boundary `cursors` wrote, room checked at ③.
    fn mark(&mut self, epoch: u64, enabled: bool, at_ns: u64, boundary: &[u64]);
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
    /// The processing slot was free; the host is about to take a command.
    BeforeTake,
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
pub(crate) struct Hooks {
    armed: Mutex<Option<(At, Act)>>,
    gate: (Mutex<Gate>, Condvar),
    /// ③ reports no room while set (S2 fills the real control area).
    pub(crate) no_marker_room: AtomicBool,
    /// Nanoseconds the caller's clock jumps on each recheck once it saw the
    /// command committed: a late wake-up of a known size, without sleeping
    /// it (RV-360·364).
    pub(crate) skew: AtomicU64,
    /// How far the caller's clock is ahead of the real one, in ns.
    pub(crate) ahead: AtomicU64,
    /// Rechecks waiting callers made.
    pub(crate) rechecks: AtomicU64,
    /// Longest real sleep of one recheck, in ns (RV-357).
    pub(crate) longest_recheck: AtomicU64,
    /// While set, a waiting caller that saw its command committed does not
    /// look at its cell again after a recheck's sleep: a wake-up the test
    /// decides when to end (TASK-056 S2, in place of a sleep that must
    /// outlast the host's work; committed only — REV-100 RV-404).
    pub(crate) hold_wake: AtomicBool,
    /// Rechecks that began the `hold_wake` wait (the caller read its cell
    /// before it, so a test can tell the caller is past that read).
    pub(crate) held_wakes: AtomicU64,
    /// While set, a caller's queue-lock retry waits (RV-365).
    pub(crate) hold_retry: AtomicBool,
    /// Clock jumps actually applied (RV-364).
    pub(crate) jumps: AtomicU64,
    /// Queue-lock retries callers started, and locks they got only after
    /// their deadline (RV-362).
    pub(crate) lock_retries: AtomicU64,
    pub(crate) late_locks: AtomicU64,
}
/// The host passes `hook` inside the allocation tests' measured region, so
/// its locks are warmed like the switch's own: on Apple targets a first
/// lock allocates (`crate::sync`).
#[cfg(test)]
impl Default for Hooks {
    fn default() -> Self {
        Self {
            armed: warm_mutex(None),
            gate: (warm_mutex(Gate::default()), Condvar::new()),
            no_marker_room: AtomicBool::new(false),
            skew: AtomicU64::new(0),
            ahead: AtomicU64::new(0),
            rechecks: AtomicU64::new(0),
            longest_recheck: AtomicU64::new(0),
            hold_wake: AtomicBool::new(false),
            held_wakes: AtomicU64::new(0),
            hold_retry: AtomicBool::new(false),
            jumps: AtomicU64::new(0),
            lock_retries: AtomicU64::new(0),
            late_locks: AtomicU64::new(0),
        }
    }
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
    /// Every cell there is, built at start. A cell held by nothing else
    /// (`Arc::strong_count == 1`) is free (RV-340).
    pool: Box<[Arc<Cell>]>,
    /// Host-only scratch for the receipt boundary.
    scratch: Mutex<Box<[u64]>>,
    /// Boundary entries per receipt.
    producers: usize,
    /// Host only: the settled command in the processing slot is already in
    /// the history; freeing the slot is what is left (RV-353).
    relocated: AtomicBool,
    /// `set` calls that returned after the deadline plus `GRACE`, and the
    /// largest overrun in ns (RV-350).
    late_returns: AtomicU64,
    max_late_ns: AtomicU64,
    /// Origin of the cells' deadlines.
    base: Instant,
    #[cfg(test)]
    pub(crate) hooks: Hooks,
}

/// Cells there are: the unterminated slots and the history. A caller still
/// holding a cell the history evicted keeps it, so a new request is `Busy`
/// until it lets go.
const CELLS: usize = UNTERMINATED + HISTORY;

/// Bytes the switch keeps in the control partition (API §25.4): the cells
/// built at start (each behind an `Arc`, with its boundary), the pool, the
/// queue and history buffers, the host's boundary scratch and the switch's
/// four locks. Nothing is allocated after start; waiting uses no condvar.
pub(crate) fn control_bytes(producers: usize) -> Option<usize> {
    let boundary = producers.checked_mul(size_of::<u64>())?;
    let arc = 2 * size_of::<usize>(); // strong and weak counts
    let cell = size_of::<Cell>().checked_add(arc)?.checked_add(boundary)?;
    CELLS
        .checked_mul(cell)?
        .checked_add(size_of::<Switch>())?
        .checked_add((CELLS + QUEUE + HISTORY) * size_of::<Arc<Cell>>())?
        .checked_add(boundary)?
        .checked_add(4 * crate::sync::MUTEX_BYTES)
}

impl Switch {
    pub(crate) fn new(producers: usize, enabled: bool) -> Self {
        Self {
            queue: warm_mutex(VecDeque::with_capacity(QUEUE)),
            processing: warm_mutex(None),
            history: warm_mutex(VecDeque::with_capacity(HISTORY)),
            next_id: AtomicU64::new(1),
            published: AtomicU64::new(pack(0, enabled)),
            host_exited: AtomicBool::new(false),
            pool: (0..CELLS).map(|_| Arc::new(Cell::new(producers))).collect(),
            scratch: warm_mutex(vec![0; producers].into_boxed_slice()),
            producers,
            relocated: AtomicBool::new(false),
            late_returns: AtomicU64::new(0),
            max_late_ns: AtomicU64::new(0),
            base: Instant::now(),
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

    /// Producers: the boundary buffer's length.
    pub(crate) fn producers(&self) -> usize {
        self.producers
    }

    /// `set` calls that returned after the deadline plus `GRACE`, and the
    /// largest overrun.
    pub(crate) fn lateness(&self) -> (u64, Duration) {
        (
            self.late_returns.load(Ordering::Relaxed),
            Duration::from_nanos(self.max_late_ns.load(Ordering::Relaxed)),
        )
    }

    /// The waiting caller's clock: the real one, which tests can move ahead
    /// (RV-360).
    fn caller_now(&self) -> Instant {
        #[cfg(test)]
        {
            Instant::now() + Duration::from_nanos(self.hooks.ahead.load(Ordering::Relaxed))
        }
        #[cfg(not(test))]
        {
            Instant::now()
        }
    }

    /// A boundary buffer is empty (not wanted) or one entry per producer.
    fn check_out(&self, out: &[u64]) -> Result<(), SwitchError> {
        if out.is_empty() || out.len() == self.producers {
            Ok(())
        } else {
            Err(SwitchError::BoundaryLength {
                producers: self.producers,
            })
        }
    }

    /// The host thread ended: no host code touches cells, the observe
    /// state or the epoch any more. Waiting callers see it at their next
    /// recheck (at most `RECHECK`).
    pub(crate) fn host_exited(&self) {
        self.host_exited.store(true, Ordering::Release);
    }

    /// Cells held by a queue, slot, history or caller (test view).
    #[cfg(test)]
    pub(crate) fn in_use(&self) -> usize {
        self.pool
            .iter()
            .filter(|c| Arc::strong_count(c) > 1)
            .count()
    }

    fn deadline(&self, cell: &Cell) -> Instant {
        self.base
            .checked_add(Duration::from_nanos(
                cell.deadline_ns.load(Ordering::Acquire),
            ))
            .unwrap_or(self.base)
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

    /// Take at most as many commands as were queued when the call began,
    /// one at a time (host thread only), so a steady stream of requests
    /// cannot hold up dispatch or shutdown (RV-337). The bound is a count:
    /// a settled cell skipped on the way does not use it, so a request that
    /// arrived meanwhile can be served in the same call — at most the
    /// starting length either way.
    ///
    /// The host never waits for a lock a caller holds (RV-353): a caller
    /// stopped inside its submit or a status query, holding the queue,
    /// processing or history lock, makes the host leave the switch for this
    /// turn and come back on the next one; dispatch goes on.
    pub(crate) fn serve(&self, target: &mut dyn Target, now: &Now<'_>) {
        // A move a busy lock left over finishes on every turn, queued
        // commands or not (RV-355): a settled cell left in the slot would
        // keep its share and the history's oldest cell.
        if !self.relocate() {
            return;
        }
        let Some(queue) = try_lock(&self.queue) else {
            return;
        };
        let queued = queue.len();
        drop(queue);
        for _ in 0..queued {
            if !self.step(target, now) {
                break;
            }
        }
    }

    fn step(&self, target: &mut dyn Target, now: &Now<'_>) -> bool {
        // A move a busy lock left over finishes first.
        if !self.relocate() {
            return false;
        }
        #[cfg(test)]
        self.hook(At::BeforeTake);
        let cell = {
            let Some(mut queue) = try_lock(&self.queue) else {
                return false;
            };
            // Cells their callers already settled are dropped here.
            let cell = loop {
                let Some(cell) = queue.pop_front() else {
                    return false;
                };
                if tag(cell.load()) == PENDING {
                    break cell;
                }
            };
            let Some(mut slot) = try_lock(&self.processing) else {
                // Back where it was: the queue keeps it findable.
                queue.push_front(cell);
                return false;
            };
            *slot = Some(Arc::clone(&cell));
            cell
        };
        let pending = word(PENDING, 0);
        // The caller can still cancel up to the host's own CAS.
        if cell.load() == pending {
            #[cfg(test)]
            self.hook(At::BeforeDecision);
            // Read for this command, not for the whole turn (RV-339).
            let closing = (now.closing)();
            let (_, at_ns) = (now.clock)();
            if closing {
                // ①
                cell.cas(pending, word(CLOSING, 0));
            } else if cell.enabled() == target.enabled() {
                // ② Same state: a no-effect answer, still one CAS. The
                // receipt is prepared first; if the caller's cancel wins,
                // nothing reads it (RV-344).
                let epoch = self.epoch();
                cell.write_receipt(epoch, false, at_ns, target, &mut lock(&self.scratch));
                cell.cas(pending, word(APPLIED, epoch));
            } else if !self.marker_room(target) {
                // ③
                cell.cas(pending, word(BUSY, 0));
            } else if (now.clock)().0 >= self.deadline(&cell) {
                // ④ Checked last, with a time read for it, so only the CAS
                // below follows the check (RV-356). A host stopped between
                // the two can still commit after the deadline, unless the
                // caller cancelled first: the CAS decides either way.
                cell.cas(pending, word(CANCELLED, 0));
            } else {
                // ⑤ The host is the only writer of the published word.
                let e = self.epoch() + 1;
                #[cfg(test)]
                self.hook(At::BeforeCommitCas);
                if cell.cas(pending, word(COMMITTED, e)) {
                    #[cfg(test)]
                    self.hook(At::AfterCommit);
                    // ⑥ observe state, receipt, marker, then the
                    // epoch and state together as the last step. The receipt
                    // time is when the change takes effect, read here, not
                    // the decision time above (RV-339).
                    let (_, applied_ns) = (now.clock)();
                    let enabled = cell.enabled();
                    target.set_enabled(enabled);
                    let mut scratch = lock(&self.scratch);
                    cell.write_receipt(e, true, applied_ns, target, &mut scratch);
                    // The marker carries the receipt's boundary (S2).
                    target.mark(e, enabled, applied_ns, &scratch);
                    drop(scratch);
                    #[cfg(test)]
                    self.hook(At::BeforeEpoch);
                    self.published.store(pack(e, enabled), Ordering::Release);
                    #[cfg(test)]
                    self.hook(At::AfterEpoch);
                    // ⑦ Only the living host leaves Committed this way.
                    cell.cas(word(COMMITTED, e), word(APPLIED, e));
                }
            }
        }
        drop(cell);
        // A busy lock leaves the move to the next turn.
        let _ = self.relocate();
        true
    }

    /// Move the command in the processing slot to the history, then free
    /// the slot (RV-272: history first, so a lookup never misses it; only
    /// IDs handed out are kept). Without waiting for a lock (RV-353): a
    /// busy one leaves the rest for the next call, and the command stays
    /// findable in the slot meanwhile. Returns whether the slot is free.
    fn relocate(&self) -> bool {
        let cell = {
            let Some(slot) = try_lock(&self.processing) else {
                return false;
            };
            match slot.as_ref() {
                None => return true,
                Some(cell) => Arc::clone(cell),
            }
        };
        if !self.relocated.load(Ordering::Relaxed)
            && matches!(tag(cell.load()), APPLIED | HOST_FAILED | COMMITTED)
        {
            let Some(mut history) = try_lock(&self.history) else {
                return false;
            };
            if history.len() == HISTORY {
                history.pop_front();
            }
            history.push_back(cell);
        }
        self.relocated.store(true, Ordering::Relaxed);
        #[cfg(test)]
        self.hook(At::Relocating);
        let Some(mut slot) = try_lock(&self.processing) else {
            return false;
        };
        *slot = None;
        self.relocated.store(false, Ordering::Relaxed);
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

    /// Submit and wait (management threads only), the boundary into `out`.
    /// Returns by the deadline plus `GRACE`, whoever holds the switch's
    /// locks (RV-336), allocating nothing (RV-349). A return later than that
    /// — the operating system waking the caller late — is counted
    /// (`lateness`, RV-350).
    pub(crate) fn set_into(
        &self,
        enabled: bool,
        timeout: Duration,
        out: &mut [u64],
    ) -> Result<SwitchReceipt, SwitchError> {
        self.check_out(out)?;
        let deadline = super::budget::later(self.caller_now(), timeout);
        let result = self
            .submit(enabled, deadline)
            .and_then(|cell| self.wait_into(&cell, out));
        let grace_end = deadline.checked_add(GRACE).unwrap_or(deadline);
        self.note_return(grace_end, self.caller_now());
        result
    }

    /// Count a return at `now` if it is after `grace_end`.
    fn note_return(&self, grace_end: Instant, now: Instant) {
        let late = now.saturating_duration_since(grace_end);
        if !late.is_zero() {
            self.late_returns.fetch_add(1, Ordering::Relaxed);
            let ns = u64::try_from(late.as_nanos()).unwrap_or(u64::MAX);
            self.max_late_ns.fetch_max(ns, Ordering::Relaxed);
        }
    }

    /// `set_into` without the boundary (tests).
    #[cfg(test)]
    pub(crate) fn set(
        &self,
        enabled: bool,
        timeout: Duration,
    ) -> Result<SwitchReceipt, SwitchError> {
        self.set_into(enabled, timeout, &mut [])
    }

    /// Admission and the cell are decided under the queue lock, which the
    /// caller takes only until its deadline (RV-336) and holds for a scan of
    /// the 13 cells — nothing is allocated, so neither the caller nor the
    /// host can wait on an allocator here (RV-336·340). A full queue or no
    /// free cell is `Busy`. The queue holds at most four, so with the one
    /// being processed at most five are unsettled; the processing slot is
    /// not read here.
    fn submit(&self, enabled: bool, deadline: Instant) -> Result<Arc<Cell>, SwitchError> {
        let late = || {
            #[cfg(test)]
            self.hooks.late_locks.fetch_add(1, Ordering::Relaxed);
        };
        let pause = || {
            #[cfg(test)]
            self.hooks.lock_retries.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(LOCK_RETRY);
            // A test can hold the retry until it let the lock go (RV-365).
            #[cfg(test)]
            {
                let begun = Instant::now();
                while self.hooks.hold_retry.load(Ordering::Acquire) && begun.elapsed() < HOOK_WAIT {
                    std::thread::sleep(Duration::from_micros(100));
                }
            }
        };
        let mut queue =
            lock_until(&self.queue, deadline, &pause, &late).ok_or(SwitchError::Timeout)?;
        // Settled cells still queued hold slots and cells: drop them.
        queue.retain(|c| tag(c.load()) == PENDING);
        if queue.len() >= QUEUE {
            return Err(SwitchError::Busy);
        }
        // Only the pool holds a free cell; new references to a cell are made
        // here (under this lock) or from the queue, processing slot and
        // history, which do not hold it. So no one can take it meanwhile.
        let cell = self
            .pool
            .iter()
            .find(|c| Arc::strong_count(c) == 1)
            .ok_or(SwitchError::Busy)?;
        // Pairs with the Release decrement of the thread that let it go last,
        // so its writes to the cell happen before ours.
        std::sync::atomic::fence(Ordering::Acquire);
        let ns = deadline.saturating_duration_since(self.base).as_nanos();
        cell.id.store(
            self.next_id.fetch_add(1, Ordering::AcqRel),
            Ordering::Relaxed,
        );
        cell.enabled.store(enabled, Ordering::Relaxed);
        cell.deadline_ns
            .store(u64::try_from(ns).unwrap_or(u64::MAX), Ordering::Relaxed);
        cell.state.store(word(PENDING, 0), Ordering::Release);
        let cell = Arc::clone(cell);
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

    /// `wait_into` without the boundary (tests).
    #[cfg(test)]
    fn wait(&self, cell: &Cell) -> Result<SwitchReceipt, SwitchError> {
        self.wait_into(cell, &mut [])
    }

    fn wait_into(&self, cell: &Cell, out: &mut [u64]) -> Result<SwitchReceipt, SwitchError> {
        let deadline = self.deadline(cell);
        let grace_end = deadline.checked_add(GRACE).unwrap_or(deadline);
        let id = CommandId(cell.id());
        loop {
            let w = cell.load();
            let now = self.caller_now();
            let until = match tag(w) {
                APPLIED => return Ok(cell.receipt(out)),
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
                    if now >= deadline {
                        self.cancel(cell, CANCELLED);
                        continue;
                    }
                    deadline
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
            // Recheck the cell every `RECHECK`: no lock another thread can
            // hold (RV-336) and no thread wake token the application may be
            // using (RV-348). The cost is one recheck plus however late the
            // OS wakes the thread; the deadline is absolute, so that delay
            // does not add up over rechecks (RV-350).
            #[cfg(test)]
            let recheck = Instant::now();
            std::thread::sleep(RECHECK.min(until.saturating_duration_since(now)));
            #[cfg(test)]
            {
                let took = u64::try_from(recheck.elapsed().as_nanos()).unwrap_or(u64::MAX);
                self.hooks
                    .longest_recheck
                    .fetch_max(took, Ordering::Relaxed);
                // Like the clock jump below, only once the caller saw the
                // command committed (REV-100 RV-404).
                if self.hooks.hold_wake.load(Ordering::Acquire) && tag(w) == COMMITTED {
                    self.hooks.held_wakes.fetch_add(1, Ordering::AcqRel);
                    let held = Instant::now();
                    while self.hooks.hold_wake.load(Ordering::Acquire) && held.elapsed() < HOOK_WAIT
                    {
                        std::thread::sleep(Duration::from_micros(100));
                    }
                }
                // The clock jumps only once the caller saw the command
                // committed, so the host commits first (RV-361·364).
                let skew = self.hooks.skew.load(Ordering::Relaxed);
                if skew > 0 && tag(w) == COMMITTED {
                    self.hooks.ahead.fetch_add(skew, Ordering::Relaxed);
                    self.hooks.jumps.fetch_add(1, Ordering::Relaxed);
                }
                self.hooks.rechecks.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn find(&self, id: u64) -> Option<Arc<Cell>> {
        let pick = |c: &Arc<Cell>| (c.id() == id).then(|| Arc::clone(c));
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

    /// `status_into` without the boundary (tests).
    #[cfg(test)]
    pub(crate) fn status(&self, id: CommandId) -> SwitchStatus {
        self.status_into(id, &mut [])
            .unwrap_or(SwitchStatus::Unknown)
    }

    /// Current result of a command, the boundary of an `Applied` one into
    /// `out`; allocates nothing.
    pub(crate) fn status_into(
        &self,
        id: CommandId,
        out: &mut [u64],
    ) -> Result<SwitchStatus, SwitchError> {
        self.check_out(out)?;
        let Some(cell) = self.find(id.0) else {
            return Ok(SwitchStatus::Unknown);
        };
        let w = cell.load();
        if tag(w) == COMMITTED && self.host_exited.load(Ordering::Acquire) {
            self.settle_exited(&cell, epoch_of(w));
        }
        Ok(match tag(cell.load()) {
            COMMITTED => SwitchStatus::Committed,
            APPLIED => SwitchStatus::Applied(cell.receipt(out)),
            HOST_FAILED => SwitchStatus::HostFailed,
            _ => SwitchStatus::Unknown,
        })
    }
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
