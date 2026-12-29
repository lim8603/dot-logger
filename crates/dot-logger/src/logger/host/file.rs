//! What either write path does for one file output besides writing its records:
//! which errors end the output, its event windows, the loss counters it stores
//! and its last file.
//!
//! An output ends when its file or disk fails. A full retention or a refused
//! record costs records, not the output (RV-125).

use std::sync::atomic::Ordering;
use std::time::Instant;

use super::super::event::Marks;
use super::super::health::{OutputStatus, Shared};
use super::{Log, failure, ns};
use crate::completion::FailureReason;
use crate::storage::RetentionError;

pub(super) struct FileOutput<'a> {
    pub(super) log: &'a mut Log,
    pub(super) status: &'a OutputStatus,
    /// Event windows of an output declared with `Retention::events`.
    pub(super) marks: Option<Marks>,
}

impl FileOutput<'_> {
    /// The file or its disk failed: this output is over, admission is not.
    pub(super) fn fail(&self, flags: &Shared) {
        fail(self.status, flags);
    }

    /// Store the loss counters as of `now`. A full retention leaves the
    /// cumulative counters for the next time.
    pub(super) fn checkpoint(&mut self, now: u64, flags: &Shared) {
        if let Err(error) = self.log.checkpoint(now) {
            if !matches!(error, RetentionError::Capacity | RetentionError::EventQuota) {
                self.fail(flags);
            }
        }
    }

    /// Release the event windows whose hold is over at `now`.
    pub(super) fn expire_events(&mut self, now: u64, flags: &Shared) {
        let Some(marks) = self.marks.as_mut() else {
            return;
        };
        if let Err(error) = marks.expire(self.log, now) {
            if failure(&error) == FailureReason::IoFailure {
                self.fail(flags);
            }
        }
    }

    /// Answer every queued mark and release request. Returns whether there was one.
    pub(super) fn serve_events(&mut self, origin: Instant, flags: &Shared) -> bool {
        let Some(marks) = self.marks.as_mut() else {
            return false;
        };
        let clock = || ns(origin, Instant::now());
        marks.serve(self.log, clock, |error| {
            if failure(error) == FailureReason::IoFailure {
                fail(self.status, flags);
            }
        })
    }

    /// See the result of a file handed over for publication. Returns whether one
    /// had failed; the files behind it have results of their own.
    pub(super) fn publication_failed(&mut self, flags: &Shared) -> bool {
        let failed = self.log.poll_published().is_err();
        if failed {
            self.fail(flags);
        }
        failed
    }

    /// Close and publish the last file.
    pub(super) fn finish(&mut self, now: u64, flags: &Shared) {
        // The test names the output by its place, from 1.
        #[cfg(test)]
        let injected = (flags.fail_finish.load(Ordering::Acquire).checked_sub(1))
            .is_some_and(|i| std::ptr::eq(self.status, &raw const flags.outputs[i as usize]));
        #[cfg(not(test))]
        let injected = false;
        if self.log.finish(now).is_err() || injected {
            self.fail(flags);
        }
    }

    /// After a panic of the file thread: event requests are answered `Closing`
    /// from here on, and nobody waits for a file whose deletion was interrupted.
    pub(super) fn abandon(&mut self) {
        self.marks = None;
        self.log.store_mut().abandon_deletion();
    }
}

fn fail(status: &OutputStatus, flags: &Shared) {
    flags.io_failed.store(true, Ordering::Release);
    status.fail();
}
