//! Completion of records that end in the order they were accepted (ADR-020).
//!
//! Files written straight from the ingress rings need no state per record:
//! per producer, a number says up to where records have ended. The accepting
//! thread only stores its own number; the numbers of the writing thread change
//! together under a lock the accepting thread never takes.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::completion::{ActiveCall, ProducerRange, Registry};

/// What a session follows its accepted records with.
pub(crate) enum Follow {
    /// A state per record, for outputs that may end records in any order.
    Ledger(Registry),
    /// Numbers per producer, for outputs one thread ends in order.
    Numbers(Progress),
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
    /// How many of their copies failed: one a record and output.
    pub(crate) failed: u64,
    /// A synchronization that succeeded covered everything up to here.
    pub(crate) synced: u64,
}

/// How many further records of one producer ended, and how many of their
/// copies failed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ended {
    pub(crate) records: u64,
    pub(crate) failed: u64,
}

/// One producer's counts at one moment; `synced <= settled <= accepted`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Counts {
    pub(crate) accepted: u64,
    pub(crate) written: Written,
}

impl Counts {
    /// Records the only file holds.
    #[cfg(test)]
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

/// What the writing thread's numbers say together.
struct Ending {
    producers: Box<[Written]>,
    /// Copies of the ended records beyond one each: a record of two outputs
    /// has one more.
    extra: u64,
}

pub(crate) struct Progress {
    accepting: Box<[Accepting]>,
    written: Mutex<Ending>,
}

impl Progress {
    pub(crate) fn new(producers: usize) -> Self {
        Self {
            accepting: (0..producers).map(|_| Accepting::default()).collect(),
            written: crate::sync::warm_mutex(Ending {
                producers: vec![Written::default(); producers].into(),
                extra: 0,
            }),
        }
    }

    /// Bytes of a [`Follow`] on the heap that holds the numbers.
    pub(crate) fn required(producers: usize) -> Option<usize> {
        producers
            .checked_mul(size_of::<Accepting>() + size_of::<Written>())?
            .checked_add(size_of::<Follow>() + crate::sync::MUTEX_BYTES)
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

    /// The next records of each producer ended, with `extra` copies beyond one
    /// each, in one step for all producers.
    /// Call it once per batch, never while waiting for the disk. The batch is
    /// counted and checked before: nothing under the lock can fail halfway.
    pub(crate) fn settle(&self, ended: &[Ended], extra: u64) {
        debug_assert_eq!(ended.len(), self.accepting.len());
        debug_assert!(ended.iter().all(|e| e.failed <= e.records + extra));
        let mut all = self.lock();
        all.extra = all.extra.wrapping_add(extra);
        for (written, ended) in all.producers.iter_mut().zip(ended) {
            written.settled = written.settled.wrapping_add(ended.records);
            written.failed = written.failed.wrapping_add(ended.failed);
        }
    }

    /// A synchronization that began when each producer's records had ended up
    /// to `through` succeeded.
    pub(crate) fn synchronized(&self, through: &[u64]) {
        debug_assert_eq!(through.len(), self.accepting.len());
        for (written, through) in self.lock().producers.iter_mut().zip(through) {
            written.synced = written.synced.max(*through).min(written.settled);
        }
    }

    /// Read the counts of the first `out.len()` producers. The numbers of the
    /// writing thread come from one moment, and `accepted` is read after them,
    /// so it is never behind. Returns the ended records' copies beyond one each.
    pub(crate) fn read(&self, out: &mut [Counts]) -> u64 {
        let extra = {
            let all = self.lock();
            for (count, written) in out.iter_mut().zip(&all.producers) {
                count.written = *written;
            }
            all.extra
        };
        for (count, accepting) in out.iter_mut().zip(&self.accepting) {
            count.accepted = accepting.accepted.load(Ordering::Acquire);
        }
        extra
    }

    /// The numbers stay usable after a panic elsewhere: their holders only add
    /// and store whole steps.
    fn lock(&self) -> std::sync::MutexGuard<'_, Ending> {
        self.written
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn count<const N: usize>(progress: &Progress) -> [Counts; N] {
        let mut out = [Counts::default(); N];
        progress.read(&mut out);
        out
    }
    fn ended(records: u64, failed: u64) -> Ended {
        Ended { records, failed }
    }

    #[test]
    fn counts_add_up_through_accepting_writing_failing_and_synchronizing() {
        let progress = Progress::new(2);
        let of = || count::<2>(&progress)[1];
        assert_eq!(count(&progress), [Counts::default(); 2]);
        assert_eq!(of().unconfirmed(1), None);
        for sequence in 1..=10 {
            progress.accept(1, sequence);
        }
        let from = |first| {
            Some(ProducerRange {
                producer_id: 1,
                first,
                last: 10,
            })
        };
        assert_eq!((of().complete(), of().pending()), (0, 10));
        assert_eq!(of().unconfirmed(1), from(1));
        // Seven ended, two of them failed.
        progress.settle(&[ended(0, 0), ended(4, 0)], 0);
        progress.settle(&[ended(0, 0), ended(3, 2)], 0);
        assert_eq!((of().complete(), of().pending()), (5, 3));
        // Three more end while that much is synchronized.
        progress.settle(&[ended(0, 0), ended(3, 0)], 0);
        progress.synchronized(&[0, 7]);
        assert_eq!(of().unconfirmed(1), from(8));
        progress.synchronized(&[0, 10]);
        assert_eq!((of().complete(), of().pending()), (8, 0));
        assert_eq!(of().unconfirmed(1), None);
        assert_eq!(count::<2>(&progress)[0], Counts::default());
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
        let progress = Progress::new(2);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                for n in 1..=RECORDS {
                    progress.accept(0, n);
                    progress.accept(1, n);
                }
            });
            let writing = threads.spawn(|| {
                let mut done = 0;
                while done < RECORDS {
                    // The second producer is accepted last: both have this many.
                    let now = count::<2>(&progress)[1].accepted;
                    // Every third record fails; every batch is synchronized.
                    let step = ended(now - done, now / 3 - done / 3);
                    progress.settle(&[step; 2], 0);
                    progress.synchronized(&[now; 2]);
                    done = now;
                }
            });
            while !writing.is_finished() {
                let both = count::<2>(&progress);
                assert_eq!(both[0].written, both[1].written, "one step for all");
                for c in both {
                    let w = c.written;
                    assert!(w.synced <= w.settled && w.settled <= c.accepted, "{c:?}");
                    assert_eq!(w.failed, w.settled / 3);
                    assert_eq!(c.complete() + w.failed + c.pending(), c.accepted);
                }
            }
        });
        assert_eq!(count::<1>(&progress)[0].unconfirmed(0), None);
    }

    /// A wrong count of a later producer is found before the first one changes.
    #[test]
    #[cfg(debug_assertions)]
    fn a_wrong_batch_changes_no_producer() {
        let progress = Progress::new(2);
        progress.accept(0, 5);
        progress.accept(1, 5);
        progress.settle(&[ended(1, 0), ended(2, 1)], 0);
        let before = count::<2>(&progress);
        for wrong in [&[ended(1, 0), ended(1, 2)][..], &[ended(1, 0)]] {
            let settled = std::panic::AssertUnwindSafe(|| progress.settle(wrong, 0));
            assert!(std::panic::catch_unwind(settled).is_err());
            assert_eq!(count::<2>(&progress), before);
        }
    }

    /// A thread that panics while it holds the lock leaves the last whole step.
    #[test]
    fn a_panic_under_the_lock_leaves_the_numbers_usable() {
        let progress = Progress::new(1);
        progress.accept(0, 5);
        progress.settle(&[ended(3, 1)], 0);
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = progress.lock();
            panic!("the holder");
        }));
        assert!(panicked.is_err() && progress.written.is_poisoned());
        let c = count::<1>(&progress)[0];
        assert_eq!((c.complete(), c.written.failed, c.pending()), (2, 1, 2));
        progress.settle(&[ended(2, 0)], 0);
        assert_eq!(count::<1>(&progress)[0].pending(), 0);
    }
}
