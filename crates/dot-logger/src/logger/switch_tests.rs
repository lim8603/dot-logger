//! Command table of the transmit switch (MS-013 §5.6, API §25.4) against a
//! model host thread. Ported from the stage 0 spike (EV-140) onto the real
//! `Switch`; the facade end-to-end cases live in `logger/tests.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::AtomicUsize;
use std::thread::{self, JoinHandle};

const LONG: Duration = Duration::from_secs(5);
/// A deadline no test waits out. A test that needs the deadline to pass
/// makes it pass itself (`expire_callers`, `lapse`), after the host is known
/// to be at the point the test wants, instead of racing a short real one.
const FAR: Duration = Duration::from_secs(30);
/// Slack on top of `deadline + GRACE` before a call counts as hung. It is
/// generous on purpose: a return after `deadline + GRACE` is the switch's own
/// count (`lateness`), which a test reads where lateness is the subject; a
/// wall-time bound of tens of milliseconds here only measured the runner.
const SLACK: Duration = Duration::from_secs(5);
/// Control area slots of the model ring (S2 makes them real).
const K: usize = 4;
const PRODUCERS: usize = 3;

/// What the model host's target shares with the test.
struct World {
    switch: Switch,
    observe: AtomicBool,
    effects: AtomicU64,
    room: AtomicUsize,
    closing: AtomicBool,
    stop: AtomicBool,
    /// Next sequence per producer the model dispatcher takes.
    taken: AtomicU64,
    /// Markers the host put in the model ring, and the last one's epoch,
    /// state and boundary (fixed storage: the host allocates nothing).
    marked: Mutex<(u64, u64, bool, [u64; PRODUCERS])>,
}

struct Model<'w>(&'w World);
impl Target for Model<'_> {
    fn enabled(&self) -> bool {
        self.0.observe.load(Ordering::Acquire)
    }
    fn set_enabled(&mut self, enabled: bool) {
        self.0.observe.store(enabled, Ordering::Release);
        self.0.effects.fetch_add(1, Ordering::AcqRel);
    }
    fn mark(&mut self, epoch: u64, enabled: bool, _at_ns: u64, boundary: &[u64]) {
        // The marker takes one control slot; the model keeps the last one.
        self.0.room.fetch_sub(1, Ordering::AcqRel);
        let mut marked = lock(&self.0.marked);
        marked.0 += 1;
        marked.1 = epoch;
        marked.2 = enabled;
        marked.3.copy_from_slice(boundary);
    }
    fn cursors(&self, out: &mut [u64]) {
        let next = self.0.taken.load(Ordering::Acquire);
        for (p, slot) in out.iter_mut().enumerate() {
            *slot = next + p as u64;
        }
    }
    fn marker_room(&self) -> bool {
        self.0.room.load(Ordering::Acquire) > 0
    }
}

fn world(observe: bool) -> Arc<World> {
    Arc::new(World {
        switch: Switch::new(PRODUCERS, observe),
        observe: AtomicBool::new(observe),
        effects: AtomicU64::new(0),
        room: AtomicUsize::new(K),
        closing: AtomicBool::new(false),
        stop: AtomicBool::new(false),
        taken: AtomicU64::new(1),
        marked: crate::sync::warm_mutex((0, 0, false, [0; PRODUCERS])),
    })
}

impl World {
    fn net_consume(&self) {
        let _ = self
            .room
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < K).then_some(n + 1)
            });
    }
    /// `set` with the return bound checked: the call did not hang.
    fn set(&self, enabled: bool, timeout: Duration) -> Result<SwitchReceipt, SwitchError> {
        let start = Instant::now();
        let result = self.switch.set(enabled, timeout);
        let bound = timeout + GRACE + SLACK;
        assert!(
            start.elapsed() <= bound,
            "returned after {:?}, bound {bound:?} ({result:?})",
            start.elapsed()
        );
        result
    }
    /// Let the deadlines of the callers waiting with `FAR` pass now: their
    /// clock moves `FAR` ahead (`caller_now`), so the deadline is reached at
    /// once and only the grace is waited in real time.
    fn expire_callers(&self) {
        self.switch
            .hooks
            .ahead
            .store(u64::try_from(FAR.as_nanos()).unwrap(), Ordering::Relaxed);
    }
    /// Make `cell`'s deadline already past, as the host (which reads it only
    /// at its deadline check) and a caller that starts waiting after this see it.
    fn lapse(&self, cell: &Cell) {
        cell.deadline_ns.store(0, Ordering::Relaxed);
    }
    fn submit(&self, enabled: bool, timeout: Duration) -> Arc<Cell> {
        self.switch
            .submit(enabled, Instant::now() + timeout)
            .unwrap()
    }
    fn step(&self) -> bool {
        let closing = || self.closing.load(Ordering::Acquire);
        let clock = || (Instant::now(), 42);
        self.switch.step(
            &mut Model(self),
            &Now {
                closing: &closing,
                clock: &clock,
            },
        )
    }
    fn serve(&self) {
        let closing = || self.closing.load(Ordering::Acquire);
        let clock = || (Instant::now(), 42);
        self.switch.serve(
            &mut Model(self),
            &Now {
                closing: &closing,
                clock: &clock,
            },
        );
    }
    fn queued(&self) -> Vec<u64> {
        lock(&self.switch.queue)
            .iter()
            .map(|c| tag(c.load()))
            .collect()
    }
}

/// Model host: `host_exited` after `run` returns or unwinds, outside
/// `catch_unwind`, as in `host_main`.
fn spawn_host(w: &Arc<World>) -> JoinHandle<()> {
    let w = Arc::clone(w);
    thread::spawn(move || {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            while !w.stop.load(Ordering::Acquire) {
                if !w.step() {
                    thread::sleep(Duration::from_micros(200));
                }
            }
        }));
        w.switch.host_exited();
    })
}

/// `set` with a `FAR` deadline on its own thread, with the time it took.
fn call_far(
    w: &Arc<World>,
    enabled: bool,
) -> JoinHandle<(Result<SwitchReceipt, SwitchError>, Duration)> {
    let w = Arc::clone(w);
    thread::spawn(move || {
        let begun = Instant::now();
        let r = w.switch.set(enabled, FAR);
        (r, begun.elapsed())
    })
}

fn stop(w: &Arc<World>, host: JoinHandle<()>) {
    w.stop.store(true, Ordering::Release);
    let _ = host.join();
}

fn quiet_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !info.to_string().contains("injected switch host panic") {
                previous(info);
            }
        }));
    });
}

fn changed(epoch: u64) -> impl Fn(&Result<SwitchReceipt, SwitchError>) -> bool {
    move |r| matches!(r, Ok(SwitchReceipt { epoch: e, changed: true, .. }) if *e == epoch)
}

fn state(cell: &Cell) -> u64 {
    tag(cell.load())
}

// ------------------------------------------------------------------- paths

#[test]
fn every_path_of_the_command_table_yields_one_result() {
    let w = world(false);
    let host = spawn_host(&w);
    // ⑤ change: epoch 1, the receipt carries the host's values.
    let mut boundary = [0; PRODUCERS];
    let r = w.switch.set_into(true, LONG, &mut boundary).unwrap();
    assert_eq!((r.epoch, r.changed, r.at_ns), (1, true, 42));
    assert_eq!(boundary, [1, 2, 3], "one lower bound per producer");
    assert_eq!(w.switch.state(), (1, true));
    // ② already in that state: a CAS, no effect, current epoch.
    let r = w.set(true, LONG).unwrap();
    assert_eq!((r.epoch, r.changed), (1, false));
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
    // ③ no control slot after K markers the network thread did not take.
    for (i, on) in [false, true, false].into_iter().enumerate() {
        assert!(changed(i as u64 + 2)(&w.set(on, LONG)));
    }
    assert_eq!(w.room.load(Ordering::Acquire), 0);
    assert_eq!(w.set(true, LONG), Err(SwitchError::Busy));
    assert!(!w.observe.load(Ordering::Acquire), "Busy is not applied");
    w.net_consume();
    assert!(changed(5)(&w.set(true, LONG)));
    // ① closing (shutdown, closed admission or worker_failed — the host
    // folds them into one flag).
    w.closing.store(true, Ordering::Release);
    assert_eq!(w.set(false, LONG), Err(SwitchError::Closing));
    w.closing.store(false, Ordering::Release);
    assert_eq!(w.effects.load(Ordering::Acquire), 5);
    assert_eq!(w.switch.state(), (5, true));
    stop(&w, host);
}

#[test]
fn deadline_paths_on_the_host_side_and_the_caller_side_are_not_applied() {
    let w = world(false);
    // ④ the host sees the expired deadline first (caller not waiting yet).
    let cell = w.submit(true, Duration::from_millis(5));
    thread::sleep(Duration::from_millis(15));
    assert!(w.step());
    assert_eq!(state(&cell), CANCELLED, "host ④ decided it");
    assert_eq!(w.switch.wait(&cell), Err(SwitchError::Timeout));
    // The caller's deadline with no host progress.
    assert_eq!(
        w.set(true, Duration::from_millis(30)),
        Err(SwitchError::Timeout)
    );
    // The caller returned without touching the queue (RV-336); the host
    // drops the settled cell when it reaches it.
    assert_eq!(w.queued(), vec![CANCELLED]);
    assert!(!w.step(), "nothing pending");
    assert!(w.queued().is_empty());
    let host = spawn_host(&w);
    thread::sleep(Duration::from_millis(20));
    stop(&w, host);
    assert_eq!(w.effects.load(Ordering::Acquire), 0);
    assert!(!w.observe.load(Ordering::Acquire));
    assert_eq!(w.switch.state(), (0, false));
}

#[test]
fn host_stalls_right_after_the_commit_cas_caller_returns_committed_then_one_effect() {
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    // The deadline passes when the test says, with the host known to be
    // stalled after its commit; the grace is then waited in real time (a
    // lower bound: the call began at least `GRACE` before it returned).
    let call = call_far(&w, true);
    w.switch.wait_paused();
    w.expire_callers();
    let (r, elapsed) = call.join().unwrap();
    let Err(SwitchError::Committed { id, epoch: 1 }) = r else {
        panic!("{r:?}")
    };
    assert!(elapsed >= GRACE, "waited the grace: {elapsed:?}");
    w.switch.hooks.ahead.store(0, Ordering::Relaxed);
    assert_eq!(w.effects.load(Ordering::Acquire), 0);
    assert_eq!(w.switch.status(id), SwitchStatus::Committed);
    w.switch.release(false);
    let begun = Instant::now();
    while w.switch.status(id) == SwitchStatus::Committed {
        assert!(begun.elapsed() < LONG, "never applied");
        thread::sleep(Duration::from_millis(1));
    }
    let SwitchStatus::Applied(receipt) = w.switch.status(id) else {
        panic!()
    };
    assert_eq!((receipt.epoch, receipt.changed), (1, true));
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
    stop(&w, host);
    assert_eq!(
        w.effects.load(Ordering::Acquire),
        1,
        "exactly once after resume"
    );
    assert_eq!(w.switch.state(), (1, true));
}

// --------------------------------------------- races: one result per command

#[test]
fn same_state_answer_and_caller_cancel_race_has_one_result() {
    let (mut ok, mut timeout) = (0, 0);
    for i in 0..3000u64 {
        let w = world(true);
        let host = spawn_host(&w);
        let deadline = Instant::now() + Duration::from_micros(i % 3000);
        let cell = match w.switch.submit(true, deadline) {
            Ok(cell) => cell,
            // RV-359: the deadline passed before admission — `Timeout`, no
            // command made. Any other refusal is a failure (RV-362).
            Err(SwitchError::Timeout) => {
                stop(&w, host);
                assert_eq!(w.switch.in_use(), 0);
                assert_eq!(w.effects.load(Ordering::Acquire), 0);
                timeout += 1;
                continue;
            }
            Err(other) => panic!("submit refused: {other:?}"),
        };
        let r = w.switch.wait(&cell);
        stop(&w, host);
        match r {
            Ok(SwitchReceipt { changed: false, .. }) => {
                ok += 1;
                assert_eq!(state(&cell), APPLIED);
            }
            Err(SwitchError::Timeout) => {
                timeout += 1;
                assert_eq!(state(&cell), CANCELLED);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(w.effects.load(Ordering::Acquire), 0);
    }
    // Which side wins depends on scheduling; the deterministic tests fix
    // each winner (RV-343).
    assert_eq!(ok + timeout, 3000);
}

#[test]
fn change_and_caller_cancel_race_has_an_effect_iff_applied() {
    let (mut ok, mut timeout) = (0, 0);
    for i in 0..3000u64 {
        let w = world(false);
        let host = spawn_host(&w);
        let deadline = Instant::now() + Duration::from_micros(i % 3000);
        let cell = match w.switch.submit(true, deadline) {
            Ok(cell) => cell,
            // RV-359: the deadline passed before admission — `Timeout`, no
            // command made. Any other refusal is a failure (RV-362).
            Err(SwitchError::Timeout) => {
                stop(&w, host);
                assert_eq!(w.switch.in_use(), 0);
                assert_eq!(w.effects.load(Ordering::Acquire), 0);
                timeout += 1;
                continue;
            }
            Err(other) => panic!("submit refused: {other:?}"),
        };
        let r = w.switch.wait(&cell);
        stop(&w, host);
        let effects = w.effects.load(Ordering::Acquire);
        match r {
            Ok(SwitchReceipt {
                changed: true,
                epoch: 1,
                ..
            }) => {
                ok += 1;
                assert_eq!(effects, 1);
            }
            Err(SwitchError::Timeout) => {
                timeout += 1;
                assert_eq!(effects, 0);
                assert!(!w.observe.load(Ordering::Acquire));
                assert_eq!(w.switch.state(), (0, false));
            }
            other => panic!("{other:?}"),
        }
    }
    // Which side wins depends on scheduling; the deterministic tests fix
    // each winner (RV-343).
    assert_eq!(ok + timeout, 3000);
}

/// The caller's cancel CAS lands after the host decided and before its own
/// CAS: the host is held at the hook first, so the order is fixed (RV-343).
/// The loser has no effect: a host that stores instead of CAS fails here
/// (EV-140 mutations ①②). For the same-state answer the host prepared the
/// receipt, which nothing exposes (RV-344).
#[test]
fn caller_cancel_inside_the_host_decision_window_wins_cleanly() {
    for (observe, at) in [(false, At::BeforeCommitCas), (true, At::BeforeDecision)] {
        let w = world(observe);
        w.switch.arm(at, Act::Pause);
        let host = spawn_host(&w);
        let cell = w.submit(true, LONG);
        w.switch.wait_paused();
        assert!(
            w.switch.cancel(&cell, CANCELLED),
            "the caller wins ({at:?})"
        );
        w.switch.release(false);
        assert_eq!(w.switch.wait(&cell), Err(SwitchError::Timeout));
        let begun = Instant::now();
        while lock(&w.switch.processing).is_some() {
            assert!(begun.elapsed() < LONG);
            thread::sleep(Duration::from_millis(1));
        }
        stop(&w, host);
        assert_eq!(state(&cell), CANCELLED, "one result ({at:?})");
        assert_eq!(w.effects.load(Ordering::Acquire), 0, "{at:?}");
        assert_eq!(w.observe.load(Ordering::Acquire), observe, "{at:?}");
        assert_eq!(w.switch.state(), (0, observe));
        assert!(lock(&w.switch.history).is_empty(), "Cancelled is not kept");
        assert_eq!(w.switch.status(CommandId(cell.id())), SwitchStatus::Unknown);
    }
}

/// The host wins the same window: the caller's later cancel CAS fails and
/// the caller gets the host's result.
#[test]
fn the_host_wins_when_it_commits_before_the_caller_cancels() {
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, LONG);
    w.switch.wait_paused();
    assert!(!w.switch.cancel(&cell, CANCELLED));
    w.switch.release(false);
    assert!(changed(1)(&w.switch.wait(&cell)));
    stop(&w, host);
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
}

// ---------------------------------------------------------- host termination

#[test]
fn host_exit_before_the_commit_returns_worker_failed_early_without_effect() {
    quiet_panics();
    let w = world(false);
    w.switch.arm(At::BeforeDecision, Act::Panic);
    let host = spawn_host(&w);
    // A 30 s deadline; "no wait for it" is returning inside ten seconds.
    let start = Instant::now();
    assert_eq!(w.set(true, FAR), Err(SwitchError::WorkerFailed));
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
    let _ = host.join();
    // A command queued after the host is gone fails at once too.
    let start = Instant::now();
    assert_eq!(w.set(true, FAR), Err(SwitchError::WorkerFailed));
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(w.effects.load(Ordering::Acquire), 0);
    assert_eq!(w.switch.state(), (0, false));
    assert!(w.queued().iter().all(|t| *t == EXITED), "{:?}", w.queued());
}

#[test]
fn host_exit_before_the_epoch_is_host_failed_and_after_it_applied() {
    quiet_panics();
    let w = world(false);
    w.switch.arm(At::BeforeEpoch, Act::Panic);
    let host = spawn_host(&w);
    let r = w.set(true, LONG);
    let Err(SwitchError::HostFailed { id, epoch: 1 }) = r else {
        panic!("{r:?}")
    };
    let _ = host.join();
    assert_eq!(w.switch.status(id), SwitchStatus::HostFailed);
    assert_eq!(w.switch.state().0, 0, "epoch < e ⇒ HostFailed");
    assert!(
        w.observe.load(Ordering::Acquire),
        "partial ⑥ effect is documented"
    );

    let w = world(false);
    w.switch.arm(At::AfterEpoch, Act::Panic);
    let host = spawn_host(&w);
    assert!(changed(1)(&w.set(true, LONG)));
    let _ = host.join();
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
}

#[test]
fn committed_returned_then_the_host_dies_status_follows_the_epoch_rule() {
    quiet_panics();
    for (at, applied) in [(At::AfterCommit, false), (At::AfterEpoch, true)] {
        let w = world(false);
        w.switch.arm(at, Act::Pause);
        let host = spawn_host(&w);
        let call = call_far(&w, true);
        w.switch.wait_paused();
        w.expire_callers();
        let (r, _) = call.join().unwrap();
        let Err(SwitchError::Committed { id, epoch: 1 }) = r else {
            panic!("{r:?}")
        };
        w.switch.release(true);
        let _ = host.join();
        for _ in 0..2 {
            match w.switch.status(id) {
                SwitchStatus::Applied(r) => assert!(applied && r.epoch == 1, "{at:?}"),
                SwitchStatus::HostFailed => assert!(!applied, "{at:?}"),
                other => panic!("{at:?}: {other:?}"),
            }
        }
    }
}

/// `worker_failed` alone (an IO thread panic) is not exit evidence: the
/// caller leaves `Committed` alone and the host finishes ⑦ (RV-261).
#[test]
fn io_panic_sets_only_worker_failed_so_the_host_applies_the_committed_command() {
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    // A deadline far away: the caller is still waiting when the test lets the
    // host go, however long the runner takes in between.
    let caller = call_far(&w, true);
    w.switch.wait_paused();
    // The host folds worker_failed into `closing` for new commands only.
    w.closing.store(true, Ordering::Release);
    thread::sleep(Duration::from_millis(60));
    let cell = lock(&w.switch.processing).clone().unwrap();
    assert_eq!(state(&cell), COMMITTED, "the caller did not settle it");
    w.switch.release(false);
    assert!(changed(1)(&caller.join().unwrap().0));
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
    assert_eq!(w.set(false, LONG), Err(SwitchError::Closing));
    stop(&w, host);
}

// ----------------------------------------------------------- slots, history

#[test]
fn five_unterminated_commands_make_the_sixth_busy_at_once() {
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    let first = w.submit(true, LONG);
    w.switch.wait_paused();
    let queued: Vec<_> = (0..4).map(|i| w.submit(i % 2 == 0, LONG)).collect();
    let start = Instant::now();
    assert_eq!(
        w.switch.submit(true, Instant::now() + FAR).err(),
        Some(SwitchError::Busy)
    );
    // At once, not at the 30 s deadline: well inside ten seconds.
    assert!(start.elapsed() < Duration::from_secs(10));
    w.switch.release(false);
    assert!(w.switch.wait(&first).is_ok());
    for c in &queued {
        // The control area has K = 4 slots; the model network never takes
        // markers here, so a fifth change is Busy — still one result each.
        let r = w.switch.wait(c);
        assert!(matches!(r, Ok(_) | Err(SwitchError::Busy)), "{r:?}");
    }
    stop(&w, host);
}

#[test]
fn history_eviction_is_unknown_and_the_epoch_decides() {
    let w = world(false);
    let host = spawn_host(&w);
    let first = w.submit(true, LONG);
    let r1 = w.switch.wait(&first).unwrap();
    for i in 0..HISTORY {
        w.net_consume();
        w.set(i % 2 == 0, LONG).unwrap();
        w.net_consume();
    }
    assert_eq!(
        w.switch.status(CommandId(first.id())),
        SwitchStatus::Unknown
    );
    assert!(w.switch.state().0 >= r1.epoch, "epoch ≥ e ⇒ published");
    stop(&w, host);
}

/// REV-084 RV-272: a settled command stays visible while it moves from the
/// processing slot to the history.
#[test]
fn status_has_no_gap_while_a_command_moves_to_the_history() {
    let w = world(false);
    w.switch.arm(At::Relocating, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, LONG);
    w.switch.wait_paused();
    let id = CommandId(cell.id());
    assert!(matches!(w.switch.status(id), SwitchStatus::Applied(r) if r.epoch == 1));
    w.switch.release(false);
    assert!(changed(1)(&w.switch.wait(&cell)));
    stop(&w, host);
    assert!(matches!(w.switch.status(id), SwitchStatus::Applied(r) if r.epoch == 1));
}

#[test]
fn ids_are_unique_from_one_and_busy_requests_create_no_command() {
    let w = world(false);
    let a = w.submit(true, LONG);
    let b = w.submit(false, LONG);
    assert_eq!((a.id(), b.id()), (1, 2));
    for _ in 0..2 {
        let _ = w.submit(true, LONG);
    }
    assert_eq!(
        w.switch.submit(true, Instant::now() + LONG).err(),
        Some(SwitchError::Busy)
    );
    assert_eq!(lock(&w.switch.queue).len(), QUEUE);
}

#[test]
fn the_reservation_covers_every_slot_and_grows_with_producers() {
    let one = control_bytes(1).unwrap();
    let two = control_bytes(2).unwrap();
    // Every cell's boundary plus the host's scratch.
    assert_eq!(two - one, (CELLS + 1) * size_of::<u64>());
    assert!(one >= (UNTERMINATED + HISTORY) * size_of::<Cell>());
    assert!(control_bytes(usize::MAX).is_none());
}

// ------------------------------------------------------------- REV-092

/// The caller's call on its own thread, with the result received by
/// `bound`; `None` if it did not return (the test then fails instead of
/// hanging on a lock it holds itself).
fn returns_within<T: Send + 'static>(
    bound: Duration,
    call: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (send, receive) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(call());
    });
    receive.recv_timeout(bound).ok()
}

/// RV-336: another thread holding the switch's locks never extends a
/// caller's bound — neither at submit nor while waiting.
#[test]
fn a_held_lock_does_not_extend_the_callers_bound() {
    let bound = Duration::from_millis(30) + GRACE + SLACK;
    let w = world(false);
    // Submit: the queue lock is held past the deadline.
    let held = lock(&w.switch.queue);
    let caller = Arc::clone(&w);
    let r = returns_within(bound, move || {
        caller.switch.set(true, Duration::from_millis(30))
    });
    drop(held);
    assert_eq!(r, Some(Err(SwitchError::Timeout)), "returned by the bound");
    assert!(w.queued().is_empty(), "no command was created");
    // Wait: queued, then every switch lock is taken after the caller
    // started waiting; parking needs none of them (RV-336 follow-up).
    let cell = w.submit(true, Duration::from_millis(60));
    let caller = Arc::clone(&w);
    let waiting = Arc::clone(&cell);
    let (send, receive) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(caller.switch.wait(&waiting));
    });
    // Let the caller enter its wait loop before taking the locks.
    thread::sleep(Duration::from_millis(10));
    let held = (
        lock(&w.switch.queue),
        lock(&w.switch.processing),
        lock(&w.switch.history),
    );
    let r = receive
        .recv_timeout(Duration::from_millis(60) + GRACE + SLACK)
        .ok();
    drop(held);
    assert_eq!(r, Some(Err(SwitchError::Timeout)), "returned by the bound");
    assert_eq!(
        w.queued(),
        vec![CANCELLED],
        "reclaimed later, not by the caller"
    );
}

/// RV-337: one `serve` settles only what was queued when it began; requests
/// that keep arriving wait for the next turn.
#[test]
fn a_turn_settles_only_the_commands_queued_when_it_began() {
    let w = world(false);
    let _a = w.submit(true, LONG);
    let _b = w.submit(false, LONG);
    let decisions = AtomicUsize::new(0);
    let closing = || {
        // Each decision brings a new request (a caller resubmitting); the
        // supply is finite so a broken bound fails instead of spinning.
        if decisions.fetch_add(1, Ordering::AcqRel) < 10 {
            let _ = w.switch.submit(true, Instant::now() + LONG);
        }
        false
    };
    let clock = || (Instant::now(), 7);
    w.switch.serve(
        &mut Model(&w),
        &Now {
            closing: &closing,
            clock: &clock,
        },
    );
    assert_eq!(decisions.load(Ordering::Acquire), 2);
    assert_eq!(w.queued(), vec![PENDING, PENDING], "the new ones wait");
}

/// RV-339: closing and the clock are read for each command, not once per
/// turn: an IO failure between two queued commands closes the second.
#[test]
fn each_command_reads_closing_and_the_clock_anew() {
    let w = world(false);
    let a = w.submit(true, LONG);
    let b = w.submit(false, LONG);
    let calls = AtomicU64::new(0);
    let closing = || calls.load(Ordering::Acquire) > 0;
    let clock = || (Instant::now(), 100 + calls.fetch_add(1, Ordering::AcqRel));
    w.switch.serve(
        &mut Model(&w),
        &Now {
            closing: &closing,
            clock: &clock,
        },
    );
    let ra = w.switch.wait(&a).unwrap();
    // The decision read 100, the deadline check right before the commit
    // 101 (RV-356); the change took effect at the third read.
    assert_eq!((ra.epoch, ra.at_ns), (1, 102));
    assert_eq!(w.switch.wait(&b), Err(SwitchError::Closing));
    assert_eq!(
        calls.load(Ordering::Acquire),
        4,
        "decision, deadline check, application, decision"
    );
}

/// RV-338: the published `(epoch, enabled)` changes as one value: before
/// the epoch step and after a panic there, the old pair; after it, the new.
#[test]
fn the_published_state_is_one_pair() {
    quiet_panics();
    let w = world(false);
    w.switch.arm(At::BeforeEpoch, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, LONG);
    w.switch.wait_paused();
    assert!(w.observe.load(Ordering::Acquire), "observe already changed");
    assert_eq!(w.switch.state(), (0, false), "not published yet");
    w.switch.release(true);
    let _ = host.join();
    assert!(matches!(
        w.switch.wait(&cell),
        Err(SwitchError::HostFailed { epoch: 1, .. })
    ));
    assert_eq!(
        w.switch.state(),
        (0, false),
        "the last published pair stays"
    );

    let w = world(false);
    w.switch.arm(At::AfterEpoch, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, LONG);
    w.switch.wait_paused();
    assert_eq!(w.switch.state(), (1, true));
    w.switch.release(false);
    assert!(changed(1)(&w.switch.wait(&cell)));
    stop(&w, host);
}

/// RV-340: at most `CELLS` cells exist; all are built at start. Callers that keep cells the
/// history already evicted hold their shares, so the next request is
/// `Busy` before anything is allocated; letting go frees the shares.
#[test]
fn live_cells_are_bounded_before_allocation() {
    let w = world(false);
    let host = spawn_host(&w);
    let mut kept = Vec::new();
    for i in 0..CELLS {
        let cell = w.submit(i % 2 == 0, LONG);
        w.net_consume();
        assert!(w.switch.wait(&cell).is_ok());
        w.net_consume();
        kept.push(cell);
    }
    assert_eq!(lock(&w.switch.history).len(), HISTORY);
    assert_eq!(w.switch.in_use(), CELLS);
    assert_eq!(
        w.switch.submit(true, Instant::now() + LONG).err(),
        Some(SwitchError::Busy)
    );
    assert_eq!(w.switch.in_use(), CELLS, "nothing allocated");
    kept.clear();
    assert_eq!(w.switch.in_use(), HISTORY);
    assert!(w.set(true, LONG).is_ok());
    stop(&w, host);
}

/// RV-340 follow-up: a full queue (four queued plus one being processed) is
/// `Busy` before anything is allocated, even with live-cell shares free.
#[test]
fn a_full_queue_is_busy_without_allocating() {
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    let first = w.submit(true, LONG);
    w.switch.wait_paused();
    let queued: Vec<_> = (0..QUEUE).map(|i| w.submit(i % 2 == 0, LONG)).collect();
    assert!(w.switch.in_use() < CELLS, "shares are free");
    let (r, allocations) =
        crate::test_alloc::allocations(|| w.switch.submit(true, Instant::now() + LONG));
    assert_eq!(r.err(), Some(SwitchError::Busy));
    assert_eq!(allocations, 0, "decided before allocating");
    w.switch.release(false);
    for c in std::iter::once(&first).chain(&queued) {
        let _ = w.switch.wait(c);
    }
    stop(&w, host);
}

/// The host side allocates nothing: settling a change writes the receipt
/// into the buffer the caller reserved (API §25.4).
#[test]
fn the_host_side_settles_a_change_without_allocating() {
    let w = world(false);
    let cell = w.submit(true, LONG);
    let (stepped, allocations) = crate::test_alloc::allocations(|| w.step());
    assert!(stepped);
    assert_eq!(allocations, 0);
    assert!(changed(1)(&w.switch.wait(&cell)));
}

/// RV-336·340 (2nd recheck): a successful submit allocates nothing — the
/// cell comes from the pool built at start, so no allocator stall can hold
/// the queue lock the host needs.
#[test]
fn a_submit_takes_a_prebuilt_cell_without_allocating() {
    let w = world(false);
    let (r, allocations) =
        crate::test_alloc::allocations(|| w.switch.submit(true, Instant::now() + LONG));
    assert!(r.is_ok());
    assert_eq!(allocations, 0);
    assert_eq!(w.switch.in_use(), 1);
    drop(r);
    w.step();
    assert_eq!(w.switch.in_use(), 1, "kept in the history");
}

/// RV-348: waiting does not use the caller thread's park token, so an
/// application's pending `unpark` survives a switch call.
#[test]
fn a_switch_call_keeps_the_callers_park_token() {
    let w = world(false);
    thread::current().unpark();
    assert_eq!(
        w.switch.set(true, Duration::from_millis(30)),
        Err(SwitchError::Timeout)
    );
    let begun = Instant::now();
    // A consumed token would make this wait the whole ten seconds.
    thread::park_timeout(Duration::from_secs(10));
    assert!(
        begun.elapsed() < Duration::from_secs(5),
        "the application's token was consumed: {:?}",
        begun.elapsed()
    );
}

/// RV-349: a successful call allocates nothing on the caller's thread —
/// submit, wait and the receipt with its boundary copied into the caller's
/// buffer — and neither does a status query of an applied command. Measured
/// on the first call of the thread, without a warm-up call.
#[test]
fn a_successful_call_and_its_status_allocate_nothing() {
    let w = world(false);
    let host = spawn_host(&w);
    let mut boundary = [0; PRODUCERS];
    let (r, allocations) =
        crate::test_alloc::allocations(|| w.switch.set_into(true, LONG, &mut boundary));
    let r = r.unwrap();
    assert_eq!(allocations, 0, "submit, wait and receipt");
    assert_eq!((r.epoch, r.changed), (1, true));
    assert_eq!(boundary, [1, 2, 3]);
    let mut again = [0; PRODUCERS];
    let (s, allocations) =
        crate::test_alloc::allocations(|| w.switch.status_into(CommandId(1), &mut again));
    assert_eq!(allocations, 0, "status of an applied command");
    assert_eq!(s, Ok(SwitchStatus::Applied(r)));
    assert_eq!(again, boundary);
    stop(&w, host);
}

/// RV-349: a boundary buffer of the wrong length is refused before a
/// command exists; the buffer is not written. Empty means not wanted.
#[test]
fn a_wrong_boundary_length_is_refused_before_anything() {
    let w = world(false);
    let refused = Err(SwitchError::BoundaryLength {
        producers: PRODUCERS,
    });
    let mut short = [7; PRODUCERS - 1];
    assert_eq!(w.switch.set_into(true, LONG, &mut short), refused);
    assert_eq!(short, [7; PRODUCERS - 1], "nothing written");
    assert_eq!(w.switch.in_use(), 0, "no command made");
    assert!(w.queued().is_empty());
    let mut long = [7; PRODUCERS + 1];
    assert_eq!(
        w.switch.status_into(CommandId(1), &mut long),
        Err(SwitchError::BoundaryLength {
            producers: PRODUCERS
        })
    );
    assert_eq!(long, [7; PRODUCERS + 1]);
    assert_eq!(w.switch.producers(), PRODUCERS);
}

/// A caller stalled anywhere in its call (its allocator, a late wake-up)
/// holds its cell and no lock (RV-336). Four callers that submitted and
/// then stalled — their cells taken, never waited for — do not hold up the
/// host or the next caller: the host settles their commands without them,
/// and the next caller is applied within its own bound.
#[test]
fn stalled_callers_do_not_delay_the_next_caller() {
    let w = world(false);
    let host = spawn_host(&w);
    let stalled: Vec<_> = (0..QUEUE)
        .map(|i| {
            w.net_consume();
            w.submit(i % 2 == 0, LONG)
        })
        .collect();
    let begun = Instant::now();
    // Committed is a step on the way to Applied, not the end.
    while stalled
        .iter()
        .any(|c| matches!(state(c), PENDING | COMMITTED))
    {
        assert!(begun.elapsed() < LONG, "the host waited for the callers");
        thread::sleep(Duration::from_millis(1));
    }
    assert!(stalled.iter().all(|c| state(c) == APPLIED));
    w.net_consume();
    // The call is applied on its own deadline, not held up: `Ok`, and not
    // counted late (the switch's own count of a return after deadline + grace).
    assert!(w.set(true, LONG).is_ok());
    assert_eq!(w.switch.lateness().0, 0);
    stop(&w, host);
}

/// Delay does not build up: calls one after another from one thread each
/// measure their own deadline and wait on their own cell, so the last calls
/// take as long as the first: the last 100 calls' median stays within a wide
/// margin of the first 100's (`* 4 + 50 ms`, see the assertion), all 400
/// calls are `Ok` on a 5 s deadline each and none is late. Run with
/// `--nocapture` to see the distribution.
#[test]
fn sequential_calls_do_not_build_up_delay() {
    const CALLS: usize = 400;
    const WINDOW: usize = 100;
    let w = world(false);
    let host = spawn_host(&w);
    let mut boundary = [0; PRODUCERS];
    let mut took = Vec::with_capacity(CALLS);
    for i in 0..CALLS {
        w.net_consume();
        let begun = Instant::now();
        let r = w.switch.set_into(i % 2 == 0, LONG, &mut boundary);
        took.push(begun.elapsed());
        assert!(r.is_ok(), "call {i}: {r:?}");
    }
    stop(&w, host);
    let sorted = |s: &[Duration]| {
        let mut v = s.to_vec();
        v.sort();
        v
    };
    let first = sorted(&took[..WINDOW]);
    let last = sorted(&took[CALLS - WINDOW..]);
    let all = sorted(&took);
    let at = |v: &[Duration], q: usize| v[(v.len() - 1) * q / 100];
    let (late, max_late) = w.switch.lateness();
    println!(
        "switch call: p50 {:?} p99 {:?} max {:?}; first {WINDOW} p50 {:?}, last {WINDOW} p50 {:?}; late returns {late} (max {max_late:?})",
        at(&all, 50),
        at(&all, 99),
        at(&all, 100),
        at(&first, 50),
        at(&last, 50),
    );
    // Delay must not build up with the call number. The margin is wide on
    // purpose: a call takes about one recheck (1 ms) on an idle machine, and
    // a loaded runner moves a median by milliseconds, so `* 4 + 50 ms` is far
    // above runner noise. A real build-up of g per call makes the last median
    // about 300 g above the first; the check fails once that exceeds
    // `3 * first + 50 ms`, i.e. for g of roughly 0.3 ms per call and up (a
    // mutation adding 1 ms per call fails it). Smaller drifts are TASK-053's
    // to measure.
    assert!(
        at(&last, 50) <= at(&first, 50) * 4 + Duration::from_millis(50),
        "built up: first p50 {:?}, last p50 {:?}",
        at(&first, 50),
        at(&last, 50)
    );
    assert_eq!(late, 0, "a 5 s deadline was never overrun");
}

/// RV-350: the count and the largest overrun, from given times.
#[test]
fn late_returns_count_only_overruns_and_keep_the_largest() {
    let w = world(false);
    let t = Instant::now();
    w.switch.note_return(t, t);
    w.switch.note_return(t + Duration::from_millis(1), t);
    assert_eq!(w.switch.lateness(), (0, Duration::ZERO), "on time");
    w.switch.note_return(t, t + Duration::from_millis(3));
    w.switch.note_return(t, t + Duration::from_millis(1));
    assert_eq!(w.switch.lateness(), (2, Duration::from_millis(3)));
}

/// RV-353: the host never waits for a lock a caller holds. A caller
/// stopped while holding the queue, processing or history lock makes the
/// host leave the switch for that turn (returning at once) and finish on a
/// later one; the command stays findable throughout.
#[test]
fn the_host_does_not_wait_for_a_lock_a_caller_holds() {
    // A host that waited for the held lock would not return until the test
    // lets it go, after this bound: a generous one tells them apart.
    let at_once = LONG;
    let w = world(false);
    // Queue lock held: neither `serve` nor a step waits.
    let cell = w.submit(true, LONG);
    let held = lock(&w.switch.queue);
    let host = Arc::clone(&w);
    assert_eq!(returns_within(at_once, move || host.serve()), Some(()));
    let host = Arc::clone(&w);
    assert_eq!(returns_within(at_once, move || host.step()), Some(false));
    drop(held);
    assert_eq!(state(&cell), PENDING, "left for a later turn");
    // Processing lock held: the command goes back to the queue.
    let held = lock(&w.switch.processing);
    let host = Arc::clone(&w);
    assert_eq!(returns_within(at_once, move || host.step()), Some(false));
    drop(held);
    assert_eq!(w.queued(), vec![PENDING], "still queued, still findable");
    // Processing lock taken between the free-slot check and the take (a
    // status query racing the host): the same.
    w.switch.arm(At::BeforeTake, Act::Pause);
    let host = Arc::clone(&w);
    let stepping = thread::spawn(move || host.step());
    w.switch.wait_paused();
    let held = lock(&w.switch.processing);
    w.switch.release(false);
    let host = Arc::clone(&w);
    let took = returns_within(at_once, move || stepping.join().unwrap());
    drop(held);
    drop(host);
    assert_eq!(took, Some(false), "returned without waiting");
    assert_eq!(w.queued(), vec![PENDING]);
    // History lock held: the command is settled, and waits in the
    // processing slot until the history is free.
    let held = lock(&w.switch.history);
    let host = Arc::clone(&w);
    assert_eq!(returns_within(at_once, move || host.step()), Some(true));
    assert_eq!(state(&cell), APPLIED);
    assert!(
        lock(&w.switch.processing)
            .as_ref()
            .is_some_and(|c| c.id() == cell.id()),
        "kept in the processing slot"
    );
    drop(held);
    assert!(!w.step(), "nothing queued; the move finishes");
    assert!(lock(&w.switch.processing).is_none());
    assert_eq!(lock(&w.switch.history).len(), 1);
    assert!(matches!(
        w.switch.status(CommandId(cell.id())),
        SwitchStatus::Applied(r) if r.epoch == 1
    ));
}

/// RV-352·353·357·360·361·364: a caller woken late is counted, and late
/// wake-ups do not add up within a call. The caller's clock jumps 100 ms on
/// every recheck once it has seen the command committed (the host is held
/// after its commit) — a late wake-up of known size, not slept. The deadline
/// is 5 s (grace to 5.1 s), so the host commits long before it however slow
/// the runner is.
///
/// What is judged is counted, not timed. The jumps applied (counted where
/// they are applied) show the run took the path: at least three, and the
/// clock moved exactly that many jumps. The deadline is absolute, so the
/// caller returns at the first recheck at or past 5.1 s of its own clock:
/// the clock before the last jump was still short of it, hence at most
/// `(deadline + grace) / jump` = 51 jumps whatever the real sleeps took. A
/// call that let its late wake-ups push the deadline on would need more. The
/// overrun itself is only checked to be counted (non-zero): how large it is
/// beyond one jump depends on the runner's wake-ups (macOS tens of
/// milliseconds, EV-143), which is TASK-053's to measure, not this test's to
/// bound. The next call, on the real clock, is not counted late.
#[test]
fn late_wakeups_are_counted_and_do_not_add_up() {
    const JUMP: Duration = Duration::from_millis(100);
    let deadline = LONG;
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    w.switch
        .hooks
        .skew
        .store(u64::try_from(JUMP.as_nanos()).unwrap(), Ordering::Relaxed);
    let host = spawn_host(&w);
    let r = w.switch.set(true, deadline);
    assert!(matches!(r, Err(SwitchError::Committed { .. })), "{r:?}");
    let (late, max_late) = w.switch.lateness();
    let jumps = w.switch.hooks.jumps.load(Ordering::Relaxed);
    let longest = Duration::from_nanos(w.switch.hooks.longest_recheck.load(Ordering::Relaxed));
    assert_eq!(late, 1, "woken after the grace: counted");
    assert!(jumps >= 3, "jumps applied, so a sum would show: {jumps}");
    let most = (deadline + GRACE).as_millis() / JUMP.as_millis();
    assert!(
        u128::from(jumps) <= most,
        "one late recheck, not a sum: {jumps} jumps of {JUMP:?}, at most {most} \
         (overrun {max_late:?}, longest real sleep {longest:?})"
    );
    assert_eq!(
        Duration::from_nanos(w.switch.hooks.ahead.load(Ordering::Relaxed)),
        JUMP * u32::try_from(jumps).unwrap(),
        "every counted jump moved the clock"
    );
    assert!(!max_late.is_zero(), "the overrun is counted");
    w.switch.hooks.skew.store(0, Ordering::Relaxed);
    w.switch.hooks.ahead.store(0, Ordering::Relaxed);
    w.switch.release(false);
    w.net_consume();
    // `World::set` asserts this call did not hang.
    assert!(w.set(false, LONG).is_ok());
    assert_eq!(
        w.switch.lateness(),
        (1, max_late),
        "the next call was on time"
    );
    stop(&w, host);
}

/// RV-351: a call returns the cell's state as the caller last saw it. A
/// caller that looks only after its grace ended and finds the command
/// `Applied` returns `Ok` with the boundary, not `Committed`. The effect is
/// the same either way: the CAS decided it, not the return.
#[test]
fn a_caller_waking_after_its_grace_returns_what_it_finds() {
    let w = world(false);
    let cell = w.submit(true, LONG);
    assert!(w.step());
    assert_eq!(state(&cell), APPLIED);
    // Deadline at the switch's start: its grace ended once 100 ms passed.
    cell.deadline_ns.store(0, Ordering::Relaxed);
    thread::sleep(GRACE + Duration::from_millis(10));
    let mut boundary = [0; PRODUCERS];
    let r = w.switch.wait_into(&cell, &mut boundary);
    assert!(changed(1)(&r), "{r:?}");
    assert_eq!(boundary, [1, 2, 3]);
}

/// RV-355: a move a busy history lock left over finishes on the next
/// `serve`, with nothing queued. Saturated: eight in the history, four
/// evicted cells still held by stalled callers, the thirteenth command
/// settled while the history was locked. Without the move its cell keeps
/// the last share and every request is `Busy`.
#[test]
fn serve_finishes_a_left_over_move_with_an_empty_queue() {
    let w = world(false);
    let mut held = Vec::new();
    for i in 0..HISTORY + QUEUE {
        let cell = w.submit(i % 2 == 0, LONG);
        w.net_consume();
        w.serve();
        assert_eq!(state(&cell), APPLIED);
        if i < QUEUE {
            held.push(cell); // evicted later, still held
        }
    }
    let last = w.submit(true, LONG);
    w.net_consume();
    let history = lock(&w.switch.history);
    let host = Arc::clone(&w);
    assert_eq!(returns_within(LONG, move || host.serve()), Some(()));
    drop(history);
    assert_eq!(state(&last), APPLIED);
    let oldest = CommandId(5);
    assert!(matches!(w.switch.status(oldest), SwitchStatus::Applied(_)));
    drop(last);
    assert_eq!(w.switch.in_use(), CELLS, "every share taken");
    w.serve();
    assert!(
        lock(&w.switch.processing).is_none(),
        "moved on an empty turn"
    );
    assert_eq!(w.switch.status(oldest), SwitchStatus::Unknown, "evicted");
    let next = w.switch.submit(true, Instant::now() + LONG);
    assert!(next.is_ok(), "a share is free again: {:?}", next.err());
}

/// RV-356: the deadline check is the host's last step before the commit
/// CAS. A host stopped between the two still commits after the deadline
/// if the caller has not cancelled — the documented remainder; a caller
/// that cancels first wins (`Timeout`, no effect). The host passes its check
/// with a deadline far away; once it is held before the CAS, the test makes
/// the deadline past (`lapse`) instead of sleeping past a short one.
#[test]
fn a_host_stopped_after_its_deadline_check_commits_unless_cancelled() {
    // The caller is not waiting: the commit lands after the deadline.
    let w = world(false);
    w.switch.arm(At::BeforeCommitCas, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, FAR);
    w.switch.wait_paused();
    w.lapse(&cell);
    w.switch.release(false);
    let begun = Instant::now();
    while state(&cell) == PENDING || state(&cell) == COMMITTED {
        assert!(begun.elapsed() < LONG, "never settled");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state(&cell), APPLIED);
    assert_eq!(w.effects.load(Ordering::Acquire), 1);
    stop(&w, host);
    // The caller cancels first: its CAS wins.
    let w = world(false);
    w.switch.arm(At::BeforeCommitCas, Act::Pause);
    let host = spawn_host(&w);
    let cell = w.submit(true, FAR);
    w.switch.wait_paused();
    w.lapse(&cell);
    assert_eq!(w.switch.wait(&cell), Err(SwitchError::Timeout));
    w.switch.release(false);
    stop(&w, host);
    assert_eq!(w.effects.load(Ordering::Acquire), 0);
}

/// RV-351, Human condition (2026-12-08 「실패보고가 정확하다면 마지막
/// 상태 반환」): a caller the OS wakes after its grace and that finds the
/// command already applied returns `Ok` with the boundary — and that late
/// return is counted. The order is fixed by the test: the host commits and
/// is held; the caller, held in its wake-up (`hold_wake`) after reading the
/// cell, is then made late by moving its clock `LATE` past its grace; the
/// host applies the change; only then the caller wakes, so its first look
/// after the grace finds `Applied`.
#[test]
fn a_late_ok_is_counted() {
    const LATE: Duration = Duration::from_millis(150);
    let w = world(false);
    w.switch.arm(At::AfterCommit, Act::Pause);
    let host = spawn_host(&w);
    w.switch.hooks.hold_wake.store(true, Ordering::Release);
    let caller = Arc::clone(&w);
    let call = thread::spawn(move || {
        let mut boundary = [0; PRODUCERS];
        let r = caller.switch.set_into(true, FAR, &mut boundary);
        (r, boundary)
    });
    w.switch.wait_paused();
    // The caller read the cell (committed) and is held; its next look comes
    // after the test lets it.
    let begun = Instant::now();
    while w.switch.hooks.held_wakes.load(Ordering::Acquire) == 0 {
        assert!(begun.elapsed() < LONG, "the caller never rechecked");
        thread::sleep(Duration::from_micros(100));
    }
    w.switch.hooks.ahead.store(
        u64::try_from((FAR + GRACE + LATE).as_nanos()).unwrap(),
        Ordering::Relaxed,
    );
    w.switch.release(false);
    let begun = Instant::now();
    while !matches!(w.switch.status(CommandId(1)), SwitchStatus::Applied(_)) {
        assert!(begun.elapsed() < LONG, "never applied");
        thread::sleep(Duration::from_millis(1));
    }
    w.switch.hooks.hold_wake.store(false, Ordering::Release);
    let (r, boundary) = call.join().unwrap();
    assert!(changed(1)(&r), "the state it found: {r:?}");
    assert_eq!(boundary, [1, 2, 3]);
    let (late, max_late) = w.switch.lateness();
    assert_eq!(late, 1, "the late Ok is counted");
    // Its clock was `LATE` past the grace, and the real clock only adds.
    assert!(max_late >= LATE, "{max_late:?}");
    stop(&w, host);
}

/// RV-359·362·365: a queue lock got only after the deadline admits
/// nothing. The order is fixed: the caller's first try fails (the lock is
/// held), its retry is held until the test let the lock go and the 30 ms
/// deadline passed, then the retry gets the lock, sees the deadline passed
/// and returns `Timeout` — no command, no ID used. The caller set its
/// deadline before its first try failed, so 30 ms + 10 ms counted from
/// when the test saw the retry begin are past it however late the caller
/// thread started (RV-366). The late-lock count shows the run took that
/// path.
#[test]
fn a_lock_got_after_the_deadline_admits_nothing() {
    let deadline = Duration::from_millis(30);
    let w = world(false);
    w.switch.hooks.hold_retry.store(true, Ordering::Release);
    let held = lock(&w.switch.queue);
    let caller = Arc::clone(&w);
    let begun = Instant::now();
    let call = thread::spawn(move || caller.switch.set(true, deadline));
    while w.switch.hooks.lock_retries.load(Ordering::Relaxed) == 0 {
        assert!(begun.elapsed() < LONG, "the caller never retried");
        thread::sleep(Duration::from_micros(100));
    }
    let seen = Instant::now();
    drop(held);
    thread::sleep((deadline + Duration::from_millis(10)).saturating_sub(seen.elapsed()));
    w.switch.hooks.hold_retry.store(false, Ordering::Release);
    assert_eq!(call.join().unwrap(), Err(SwitchError::Timeout));
    assert_eq!(
        w.switch.hooks.late_locks.load(Ordering::Relaxed),
        1,
        "the lock was got after the deadline"
    );
    assert!(w.queued().is_empty(), "no command was made");
    assert_eq!(w.switch.in_use(), 0);
    let next = w.submit(true, LONG);
    assert_eq!(next.id(), 1, "no ID was used");
}

/// RV-363: a zero deadline makes no command: `Timeout`, also when the
/// state asked for is already in effect (before RV-359 a same-state answer
/// could win and return `Ok(changed: false)`).
#[test]
fn a_zero_deadline_makes_no_command() {
    for observe in [false, true] {
        let w = world(observe);
        let host = spawn_host(&w);
        assert_eq!(
            w.switch.set(true, Duration::ZERO),
            Err(SwitchError::Timeout)
        );
        assert_eq!(w.switch.in_use(), 0);
        stop(&w, host);
        assert_eq!(w.effects.load(Ordering::Acquire), 0);
    }
}
