//! Completion of records that end in the order they were accepted (ADR-020).
//!
//! One file written straight from the ingress rings needs no state per record:
//! per producer, a number says up to where records have ended. The accepting
//! thread only stores its own number; the numbers of the writing thread change
//! together under a lock the accepting thread never takes.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::capture::Importance;
use crate::completion::{
    ActiveCall, Completion, CompletionError, ProducerRange, Registry, Reservation,
};
use crate::control::config_update;

/// What a session follows its accepted records with.
pub(crate) enum Follow {
    /// A state per record, for outputs that may end records in any order.
    Ledger(Registry),
    /// Numbers per producer, for one output that ends them in order.
    Numbers(Progress),
}

/// How an admission call follows its record: with a state in the ledger, which
/// can be full, or by its number.
#[derive(Clone, Copy)]
pub(crate) enum Tracking<'a> {
    Ledger(Completion<'a>),
    Numbers(&'a Progress),
}

impl<'a> Tracking<'a> {
    #[inline]
    pub(crate) fn enter(self, producer: u32) -> ActiveCall<'a> {
        match self {
            Self::Ledger(completion) => completion.enter(producer),
            Self::Numbers(progress) => progress.enter(producer),
        }
    }

    /// The last step of an admission that can fail: a slot of the ledger, or
    /// nothing. The record is not accepted before [`accept`](Self::accept).
    #[inline]
    pub(crate) fn reserve(
        self,
        producer: u32,
        sequence: u64,
        channel: u32,
        importance: Importance,
        revision: u64,
        updates: Option<&'a config_update::State>,
    ) -> Result<Option<Reservation<'a>>, CompletionError> {
        match self {
            Self::Ledger(completion) => completion
                .reserve(producer, sequence, channel, importance, revision, updates)
                .map(Some),
            Self::Numbers(_) => Ok(None),
        }
    }

    /// The record is accepted; its producer publishes it in the ring next.
    #[inline]
    pub(crate) fn accept(self, reserved: Option<Reservation<'_>>, producer: u32, sequence: u64) {
        match (self, reserved) {
            (_, Some(reservation)) => reservation.commit(),
            (Self::Numbers(progress), None) => progress.accept(producer, sequence),
            // `reserve` always gives a slot of the ledger or fails.
            (Self::Ledger(_), None) => {}
        }
    }
}

/// What the accepting thread of one producer publishes. On a cache line of its
/// own: another producer's thread writes the next one.
#[repr(align(64))]
#[derive(Default)]
struct Accepting {
    active: AtomicBool,
    accepted: AtomicU64,
}

/// How far the writing thread is with one producer's records. Sequences start
/// at 1 and have no holes, so the number of ended records is `settled`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Written {
    /// Records up to here ended: in the file, or counted as failed.
    pub(crate) settled: u64,
    /// How many of them failed.
    pub(crate) failed: u64,
    /// A synchronization that succeeded covered everything up to here.
    pub(crate) synced: u64,
}

/// One producer's counts at one moment; `synced <= settled <= accepted`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Counts {
    pub(crate) accepted: u64,
    pub(crate) written: Written,
}

impl Counts {
    /// Records the file holds.
    pub(crate) fn complete(self) -> u64 {
        self.written.settled - self.written.failed
    }
    /// Accepted records that have not ended.
    pub(crate) fn pending(self) -> u64 {
        self.accepted - self.written.settled
    }
    /// Accepted records no successful synchronization covered.
    pub(crate) fn unconfirmed(self, producer_id: u32) -> Option<ProducerRange> {
        (self.written.synced < self.accepted).then(|| ProducerRange {
            producer_id,
            first: self.written.synced + 1,
            last: self.accepted,
        })
    }
}

pub(crate) struct Progress {
    accepting: Box<[Accepting]>,
    written: Mutex<Box<[Written]>>,
}

impl Progress {
    pub(crate) fn new(producers: usize) -> Self {
        Self {
            accepting: (0..producers).map(|_| Accepting::default()).collect(),
            written: crate::sync::warm_mutex(vec![Written::default(); producers].into()),
        }
    }

    /// Bytes `new` allocates.
    pub(crate) fn required(producers: usize) -> Option<usize> {
        producers
            .checked_mul(size_of::<Accepting>() + size_of::<Written>())?
            .checked_add(size_of::<Self>() + crate::sync::MUTEX_BYTES)
    }

    /// Mark an admission call of `producer` as running until the guard drops.
    pub(crate) fn enter(&self, producer: u32) -> ActiveCall<'_> {
        ActiveCall::new(&self.accepting[producer as usize].active)
    }

    /// Admission calls running now.
    pub(crate) fn active_calls(&self) -> usize {
        self.accepting
            .iter()
            .filter(|p| p.active.load(Ordering::SeqCst))
            .count()
    }

    /// `sequence` is accepted. The producer calls this before the record is
    /// visible in its ring: a record can never end before it was accepted.
    pub(crate) fn accept(&self, producer: u32, sequence: u64) {
        self.accepting[producer as usize]
            .accepted
            .store(sequence, Ordering::Release);
    }

    /// Change the writing thread's numbers of all producers in one step. Call
    /// it once per batch or synchronization, never while waiting for the disk.
    pub(crate) fn update(&self, change: impl FnOnce(&mut [Written])) {
        change(&mut self.lock());
    }

    /// Counts of every producer. Numbers of the writing thread come from one
    /// moment, and `accepted` is read after them, so it is never behind.
    pub(crate) fn counts(&self) -> Vec<Counts> {
        let written = self.lock().clone();
        self.accepting
            .iter()
            .zip(written)
            .map(|(p, written)| Counts {
                accepted: p.accepted.load(Ordering::Acquire),
                written,
            })
            .collect()
    }

    /// A holder that panicked left whole numbers: `update` only stores them.
    fn lock(&self) -> std::sync::MutexGuard<'_, Box<[Written]>> {
        self.written
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn counts_add_up_through_accepting_writing_failing_and_synchronizing() {
        let progress = Progress::new(2);
        assert_eq!(progress.counts(), [Counts::default(); 2]);
        assert_eq!(progress.counts()[0].unconfirmed(0), None);
        for sequence in 1..=10 {
            progress.accept(1, sequence);
        }
        let last = |first| {
            Some(ProducerRange {
                producer_id: 1,
                first,
                last: 10,
            })
        };
        let of = || progress.counts()[1];
        assert_eq!((of().complete(), of().pending()), (0, 10));
        assert_eq!(of().unconfirmed(1), last(1));
        // Seven ended, two of them failed.
        progress.update(|w| {
            w[1].settled = 7;
            w[1].failed = 2;
        });
        assert_eq!((of().complete(), of().pending()), (5, 3));
        progress.update(|w| w[1].synced = w[1].settled);
        assert_eq!(of().unconfirmed(1), last(8));
        progress.update(|w| w[1].settled = 10);
        progress.update(|w| w[1].synced = 10);
        assert_eq!((of().complete(), of().pending()), (8, 0));
        assert_eq!(of().unconfirmed(1), None);
        assert_eq!(progress.counts()[0], Counts::default());
    }

    #[test]
    fn a_running_call_is_seen_until_its_guard_drops() {
        let progress = Progress::new(3);
        let first = progress.enter(0);
        let second = progress.enter(2);
        assert_eq!(progress.active_calls(), 2);
        drop(first);
        assert_eq!(progress.active_calls(), 1);
        drop(second);
        assert_eq!(progress.active_calls(), 0);
    }

    /// The thread that reads sees whole steps only, whatever the others do.
    #[test]
    fn counts_read_at_any_moment_never_contradict_each_other() {
        const RECORDS: u64 = if cfg!(miri) { 200 } else { 100_000 };
        let progress = Progress::new(1);
        std::thread::scope(|threads| {
            threads.spawn(|| (1..=RECORDS).for_each(|n| progress.accept(0, n)));
            let writing = threads.spawn(|| {
                let mut ended = 0;
                while ended < RECORDS {
                    // Every third record fails; every batch is synchronized.
                    ended = progress.counts()[0].accepted;
                    progress.update(|w| {
                        w[0].settled = ended;
                        w[0].failed = ended / 3;
                    });
                    progress.update(|w| w[0].synced = ended);
                }
            });
            while !writing.is_finished() {
                let c = progress.counts()[0];
                let w = c.written;
                assert!(w.synced <= w.settled && w.settled <= c.accepted, "{c:?}");
                assert_eq!(w.failed, w.settled / 3);
                assert_eq!(c.complete() + w.failed + c.pending(), c.accepted);
            }
        });
        assert_eq!(progress.counts()[0].unconfirmed(0), None);
    }

    #[test]
    fn a_panic_during_an_update_leaves_the_numbers_readable() {
        let progress = Progress::new(1);
        progress.accept(0, 5);
        progress.update(|w| w[0].settled = 3);
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            progress.update(|_| panic!("the writing thread"));
        }));
        assert!(panicked.is_err());
        assert_eq!(progress.counts()[0].pending(), 2);
    }
}
