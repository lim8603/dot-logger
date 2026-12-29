//! The disk thread. It takes the slow disk work that need not hold the file
//! thread: closing deleted files, writing out the open one ahead of its sync, and
//! publishing full ones. One serves every output of a logger that has a `ring`
//! output or asks for it with `Budget::sync_ahead` (`budget::derive` decides);
//! without one the file thread does all of this itself, and nothing is written
//! ahead.
//!
//! Deleting a file has two parts. Removing its name takes microseconds, can
//! fail, and decides that the file no longer belongs to the log: the caller
//! does it and has the answer at once. Releasing its contents happens when
//! the last handle closes and takes tens of milliseconds for a full segment
//! (mostly its page cache): a thread does it, so the file thread goes on
//! writing and returning slots.
//!
//! Each output has at most one file waiting to be closed, which bounds how
//! far the disk can exceed the ring. Whatever cannot be handed over is
//! deleted to the end by the caller.
//!
//! The name goes while the file is open. Where the system does not support
//! that (Windows before version 1909, file systems other than NTFS there),
//! it stays visible until the file is closed; sequences are never reused, so
//! nothing collides with it.
//!
//! Writing ahead (Linux): the file thread waits in `sync_all` for whatever the
//! disk does not have yet. So after every [`AHEAD_BYTES`] the thread here syncs
//! the open file too. That is only a head start: the file thread's own sync
//! still decides what is durable and when it is reported, and finds less to
//! wait for. It uses a descriptor of its own, because Linux reports a failed
//! write-out once per open file description: on a shared one the sync here
//! could take the error away from the sync that counts. At most one such sync
//! per output waits; while it does, the file thread only counts bytes. A
//! waiting one does not keep its file open, so a file deleted meanwhile gives
//! its space back.
//!
//! Publishing (Linux): a full file is synced and renamed here while the file
//! thread writes the next one. The retention takes the result before it reports
//! a sync, deletes that file or ends, and limits how many files are here. When
//! it has to wait for one that was not started (a deletion can take long), the
//! file thread takes it back and publishes it itself, so it never waits for
//! more than the work on that file.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread::{Scope, ScopedJoinHandle};
use std::time::Duration;

use super::budget::DISK_STACK_BYTES;
use crate::storage::{FileStore, RetentionConfig, SegmentStore, SyncSink, publish_file};

/// Bytes written to a file before the next sync ahead.
const AHEAD_BYTES: u64 = 1024 * 1024;

/// The way to the disk thread: deleted files to close, open ones to sync ahead
/// and full ones to publish.
#[derive(Clone)]
pub(crate) struct DiskQueue {
    queue: Sender<Work>,
    /// Files being deleted and not yet closed, over all outputs.
    open: Arc<AtomicUsize>,
}

pub(crate) enum Work {
    Close(Unnamed),
    SyncAhead(Ahead),
    Publish(Publish),
    Stop,
}

/// A file without a name. The handle is declared first, so the two marks
/// report the end only after the contents were released, wherever this is
/// dropped: on the thread, with a queue the thread left behind, or by the
/// caller.
pub(crate) struct Unnamed {
    _file: File,
    bytes: u64,
    _closing: Closing,
    _open: Open,
}

/// One deletion counted in [`DiskQueue::open`], from before the name goes.
struct Open(Arc<AtomicUsize>);
impl Open {
    fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(count))
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}

/// Clears the output's `closing` flag, which only a handed-over file sets.
/// The flag of the syncs ahead works the same way.
struct Closing(Arc<AtomicBool>);
impl Drop for Closing {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// One sync of an open file on its way to the thread.
pub(crate) struct Ahead {
    /// Gone once the file thread is done with the file: synced it, or handed
    /// it over to be published.
    file: Weak<File>,
    _waiting: Closing,
}
impl Ahead {
    fn sync(&self) {
        if let Some(file) = self.file.upgrade() {
            // The file thread's own sync meets the same error and reports it.
            let _ = file.sync_data();
        }
    }
}

/// A finished file on its way to its final name.
struct Finished {
    file: File,
    active: PathBuf,
    closed: PathBuf,
}
impl Finished {
    fn publish(self) -> io::Result<()> {
        publish_file(self.file, &self.active, &self.closed)
    }
}

/// Holds the file until the thread starts on it or the file thread takes it
/// back, whichever is first.
type Slot = Arc<Mutex<Option<Finished>>>;
fn take(slot: &Slot) -> Option<Finished> {
    // The lock is held for this move only; a panic cannot leave it half done.
    slot.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The thread's side of one publication. Dropped without a result, the
/// retention sees that and counts it as failed.
pub(crate) struct Publish {
    slot: Slot,
    result: SyncSender<io::Result<()>>,
}
impl Publish {
    /// `taken` runs once the file is this thread's.
    fn run(self, taken: impl FnOnce()) {
        if let Some(file) = take(&self.slot) {
            taken();
            // The receiver is gone when the log was dropped: nobody asks.
            let _ = self.result.try_send(file.publish());
        }
    }
}

/// Decides when the open file is worth a sync ahead.
struct AheadSync {
    queue: Sender<Work>,
    /// A descriptor of its own (see the module text).
    file: Arc<File>,
    /// This output's last sync ahead has not ended yet.
    waiting: Arc<AtomicBool>,
    /// Written since the last sync of either kind.
    written: u64,
}
impl AheadSync {
    fn wrote(&mut self, bytes: usize) {
        self.written = self.written.saturating_add(bytes as u64);
        if self.written < AHEAD_BYTES || self.waiting.swap(true, Ordering::AcqRel) {
            return;
        }
        self.written = 0;
        // After the thread ended this drops, and the flag clears.
        let _ = self.queue.send(Work::SyncAhead(Ahead {
            file: Arc::downgrade(&self.file),
            _waiting: Closing(Arc::clone(&self.waiting)),
        }));
    }
}

/// Test-only: stalls or fails the writes and synchronizations of one logger's
/// output files. The disk thread's publications do not pass through it.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct DiskHooks {
    /// The only output, by target ID, that stalls and fails; 0 for all.
    pub(crate) output: std::sync::atomic::AtomicU32,
    pub(crate) hold_writes: AtomicBool,
    pub(crate) hold_syncs: AtomicBool,
    /// Some call has reached a hold, and a synchronization its own.
    pub(crate) held: AtomicBool,
    pub(crate) held_sync: AtomicBool,
    /// Writes to files of sequence `sound_files` and later fail.
    pub(crate) fail_writes: AtomicBool,
    pub(crate) sound_files: std::sync::atomic::AtomicU64,
    /// Synchronizations that start while this is set fail, also after a hold.
    pub(crate) fail_syncs: AtomicBool,
    /// Synchronizations let through to the file.
    pub(crate) syncs: std::sync::atomic::AtomicU64,
}

#[cfg(test)]
impl DiskHooks {
    fn stall(&self, hold: &AtomicBool) {
        while hold.load(Ordering::Acquire) {
            self.held.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn spares(&self, target: u32) -> bool {
        let output = self.output.load(Ordering::Acquire);
        output != 0 && output != target
    }
    fn write(&self, target: u32, sequence: u64) -> io::Result<()> {
        if self.spares(target) {
            return Ok(());
        }
        self.stall(&self.hold_writes);
        if self.fail_writes.load(Ordering::Acquire)
            && sequence >= self.sound_files.load(Ordering::Acquire)
        {
            return Err(io::Error::other("injected write error"));
        }
        Ok(())
    }
    fn sync(&self, target: u32) -> io::Result<()> {
        if self.spares(target) {
            return Ok(());
        }
        let fail = self.fail_syncs.load(Ordering::Acquire);
        while self.hold_syncs.load(Ordering::Acquire) {
            self.held_sync.store(true, Ordering::Release);
            self.held.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
        if fail {
            return Err(io::Error::other("injected sync error"));
        }
        self.syncs.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
}

/// The open file of an output.
pub(crate) struct OutputFile {
    file: File,
    /// `None` without a thread, and on systems other than Linux.
    ahead: Option<AheadSync>,
    /// The logger's test hooks, this file's output and its sequence.
    #[cfg(test)]
    disk: Option<(Arc<DiskHooks>, u32, u64)>,
}
impl Write for OutputFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        #[cfg(test)]
        if let Some((disk, target, sequence)) = &self.disk {
            disk.write(*target, *sequence)?;
        }
        let written = self.file.write(bytes)?;
        if let Some(ahead) = &mut self.ahead {
            ahead.wrote(written);
        }
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}
impl Seek for OutputFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}
impl SyncSink for OutputFile {
    fn sync_all(&mut self) -> io::Result<()> {
        if let Some(ahead) = &mut self.ahead {
            ahead.written = 0;
        }
        #[cfg(test)]
        if let Some((disk, target, _)) = &self.disk {
            disk.sync(*target)?;
        }
        self.file.sync_all()
    }
}

impl DiskQueue {
    pub(crate) fn new() -> (Self, Receiver<Work>) {
        let (queue, work) = mpsc::channel();
        let open = Arc::default();
        (Self { queue, open }, work)
    }

    fn any_open(&self) -> bool {
        self.open.load(Ordering::Acquire) > 0
    }

    /// Wait until every file being deleted is closed. Returns whether there
    /// was one. The caller holds none itself. Polls: only a full disk gets
    /// here.
    fn wait_closed(&self) -> bool {
        let waited = self.any_open();
        while self.any_open() {
            std::thread::sleep(Duration::from_millis(1));
        }
        waited
    }
}

/// Deletes the files of one output.
struct Deleter {
    disk_queue: DiskQueue,
    /// This output's last file was handed over and is not closed yet.
    closing: Arc<AtomicBool>,
    /// Its name is removed; handed over once the directory is synchronized,
    /// which the retention does before it returns.
    unnamed: Option<Unnamed>,
}

impl Deleter {
    /// Remove the name of `path` and keep the contents for `hand_over`. An
    /// error means nothing was removed.
    fn remove(&mut self, path: &Path) -> io::Result<()> {
        // Counted until the end, also where the caller closes the file here:
        // another IO thread may read the free space meanwhile.
        let open = Open::new(&self.disk_queue.open);
        if self.closing.load(Ordering::Acquire) {
            return std::fs::remove_file(path);
        }
        // Without a handle (e.g. no descriptor left) the caller releases it.
        let Ok(file) = File::open(path) else {
            return std::fs::remove_file(path);
        };
        let bytes = file.metadata().map_or(0, |m| m.len());
        std::fs::remove_file(path)?;
        let file = Unnamed {
            _file: file,
            bytes,
            _closing: Closing(Arc::clone(&self.closing)),
            _open: open,
        };
        // Of several files deleted together only the largest is worth it.
        if self.unnamed.as_ref().is_none_or(|held| held.bytes < bytes) {
            self.unnamed = Some(file);
        }
        Ok(())
    }

    fn hand_over(&mut self) {
        let Some(file) = self.unnamed.take() else {
            return;
        };
        self.closing.store(true, Ordering::Release);
        // After the thread ended this drops, and so closes, the file here.
        let _ = self.disk_queue.queue.send(Work::Close(file));
    }
}

/// The files of one facade output: a [`FileStore`] that leaves to the disk
/// thread, where there is one, what the module text says.
pub(crate) struct OutputStore<F: FnMut() -> io::Result<u64>> {
    files: FileStore<F>,
    /// `None` when the logger has no disk thread.
    disk_queue: Option<DiskQueue>,
    /// `None` when this output never deletes.
    deleter: Option<Deleter>,
    /// Free bytes the retention needs for the next segment.
    free_needed: u64,
    /// This output's last sync ahead has not ended yet.
    syncing: Arc<AtomicBool>,
    /// Results of the files being published, oldest first.
    publishing: VecDeque<(Slot, Receiver<io::Result<()>>)>,
    #[cfg(test)]
    pub(crate) disk: Option<(Arc<DiskHooks>, u32)>,
}

impl<F: FnMut() -> io::Result<u64>> OutputStore<F> {
    pub(crate) fn new(
        files: FileStore<F>,
        retention: &RetentionConfig,
        disk_queue: Option<&DiskQueue>,
    ) -> Self {
        Self {
            files,
            disk_queue: disk_queue.cloned(),
            deleter: disk_queue
                .filter(|_| retention.deletes())
                .map(|disk_queue| Deleter {
                    disk_queue: disk_queue.clone(),
                    closing: Arc::default(),
                    unnamed: None,
                }),
            free_needed: retention.free_needed(),
            syncing: Arc::default(),
            publishing: VecDeque::new(),
            #[cfg(test)]
            disk: None,
        }
    }

    /// Close a file whose deletion was interrupted by a panic. It counts as
    /// open, and the store outlives its thread, so the other IO threads would
    /// wait for it forever.
    pub(crate) fn abandon_deletion(&mut self) {
        if let Some(deleter) = &mut self.deleter {
            deleter.unnamed = None;
        }
    }

    /// Files another output would wait for on a full disk.
    #[cfg(test)]
    pub(crate) fn open_deletions(&self) -> usize {
        self.disk_queue
            .as_ref()
            .map_or(0, |d| d.open.load(Ordering::Acquire))
    }
}

impl<F: FnMut() -> io::Result<u64>> SegmentStore for OutputStore<F> {
    type Sink = OutputFile;
    fn directory_sync_supported(&self) -> bool {
        self.files.directory_sync_supported()
    }
    /// Too little space may only mean that deleted files are still open. The
    /// answer then comes after they are closed, or the retention would delete
    /// a further file or reject a record. It waits for every output of the
    /// logger, without knowing which of them share a disk.
    fn available_bytes(&mut self) -> io::Result<u64> {
        // Read before the space: a file closed in between is not missed.
        let open = self.disk_queue.as_ref().is_some_and(DiskQueue::any_open)
            || self.syncing.load(Ordering::Acquire);
        let free = self.files.available_bytes()?;
        if free >= self.free_needed {
            return Ok(free);
        }
        // Closed here, so that the caller's directory sync comes after it, and
        // before the wait: two outputs never wait for each other's file.
        let own = self.deleter.as_mut().and_then(|d| d.unnamed.take());
        let closed = own.map(drop).is_some();
        let waited = self.disk_queue.as_ref().is_some_and(DiskQueue::wait_closed);
        // A sync ahead that runs holds its file, which may be deleted by now.
        while self.syncing.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        if open || closed || waited {
            self.files.available_bytes()
        } else {
            Ok(free)
        }
    }
    fn create(&mut self, sequence: u64) -> io::Result<OutputFile> {
        let file = self.files.create(sequence)?;
        // Without a second descriptor the file thread's sync does it all.
        let ahead = self
            .disk_queue
            .as_ref()
            .filter(|_| cfg!(target_os = "linux"))
            .and_then(|disk_queue| {
                Some(AheadSync {
                    queue: disk_queue.queue.clone(),
                    file: Arc::new(File::open(self.files.active_path(sequence)).ok()?),
                    waiting: Arc::clone(&self.syncing),
                    written: 0,
                })
            });
        Ok(OutputFile {
            file,
            ahead,
            #[cfg(test)]
            disk: self
                .disk
                .clone()
                .map(|(disk, target)| (disk, target, sequence)),
        })
    }
    fn finalize(&mut self, sequence: u64) -> io::Result<()> {
        self.files.finalize(sequence)
    }
    fn sync_directory(&mut self) -> io::Result<()> {
        let result = self.files.sync_directory();
        if let Some(deleter) = &mut self.deleter {
            deleter.hand_over();
        }
        result
    }
    fn remove(&mut self, sequence: u64) -> io::Result<()> {
        match &mut self.deleter {
            Some(deleter) => deleter.remove(&self.files.closed_path(sequence)),
            None => self.files.remove(sequence),
        }
    }
    fn publish_later(&mut self, sequence: u64, file: OutputFile) -> Result<(), OutputFile> {
        let Some(disk_queue) = self
            .disk_queue
            .as_ref()
            .filter(|_| cfg!(target_os = "linux"))
        else {
            return Err(file);
        };
        let (result, published) = mpsc::sync_channel(1);
        let slot: Slot = Arc::new(Mutex::new(Some(Finished {
            file: file.file,
            active: self.files.active_path(sequence),
            closed: self.files.closed_path(sequence),
        })));
        // After the thread ended the file stays in its slot, and waiting for
        // it publishes it here.
        let _ = disk_queue.queue.send(Work::Publish(Publish {
            slot: Arc::clone(&slot),
            result,
        }));
        self.publishing.push_back((slot, published));
        Ok(())
    }
    fn published(&mut self, wait: bool) -> Option<io::Result<()>> {
        let (slot, oldest) = self.publishing.front()?;
        let result = if !wait {
            match oldest.try_recv() {
                Err(TryRecvError::Empty) => return None,
                // The thread ended before it started on this file.
                Err(TryRecvError::Disconnected) => take(slot).map(Finished::publish),
                Ok(result) => Some(result),
            }
        } else if let Some(file) = take(slot) {
            Some(file.publish())
        } else {
            oldest.recv().ok()
        };
        let result =
            result.unwrap_or_else(|| Err(io::Error::other("publishing a file was interrupted")));
        self.publishing.pop_front();
        Some(result)
    }
}

/// The thread that closes deleted files, syncs ahead and publishes full files.
/// The outputs keep their end of the queue longer than the thread's scope, so
/// the queue never disconnects by itself: dropping this stops the thread,
/// whichever way the scope is left.
pub(crate) struct DiskThread<'scope> {
    /// Taken by the one stop request.
    stop: Option<Sender<Work>>,
    handle: Option<ScopedJoinHandle<'scope, ()>>,
}

impl<'scope> DiskThread<'scope> {
    /// Spawned by the host thread, whose CPU placement it inherits.
    pub(crate) fn spawn(
        scope: &'scope Scope<'scope, '_>,
        disk_queue: DiskQueue,
        work: Receiver<Work>,
        #[cfg(test)] hooks: Arc<TestHooks>,
    ) -> io::Result<Self> {
        let handle = std::thread::Builder::new()
            .name("dot-logger-disk".into())
            .stack_size(DISK_STACK_BYTES)
            .spawn_scoped(scope, move || {
                loop {
                    match work.recv() {
                        Ok(Work::Close(file)) => {
                            #[cfg(test)]
                            hooks.pass();
                            drop(file);
                        }
                        Ok(Work::SyncAhead(ahead)) => {
                            ahead.sync();
                            #[cfg(test)]
                            hooks.ahead.fetch_add(1, Ordering::Release);
                        }
                        Ok(Work::Publish(publish)) => {
                            #[cfg(test)]
                            hooks.pass();
                            #[cfg(test)]
                            publish.run(|| hooks.stall_publication());
                            #[cfg(not(test))]
                            publish.run(|| ());
                        }
                        Ok(Work::Stop) | Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            stop: Some(disk_queue.queue),
            handle: Some(handle),
        })
    }

    fn request_stop(&mut self) {
        if let Some(queue) = self.stop.take() {
            // Already ended: nothing to stop.
            let _ = queue.send(Work::Stop);
        }
    }

    /// Let the thread end after the files already handed over. Returns
    /// whether it has ended; never waits.
    pub(crate) fn poll_stopped(&mut self) -> bool {
        self.request_stop();
        if self.handle.as_ref().is_some_and(|h| !h.is_finished()) {
            return false;
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        true
    }
}

impl Drop for DiskThread<'_> {
    fn drop(&mut self) {
        self.request_stop();
    }
}

/// Test-only hold of the thread before it closes or publishes a file.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestHooks {
    pub(crate) hold: AtomicBool,
    /// The thread is stopped at `hold`.
    pub(crate) held: AtomicBool,
    /// The same for a file it has begun to publish: nobody can take it back.
    pub(crate) hold_begun: AtomicBool,
    pub(crate) held_begun: AtomicBool,
    /// Syncs ahead the thread has run.
    pub(crate) ahead: AtomicUsize,
}
#[cfg(test)]
impl TestHooks {
    fn stall_publication(&self) {
        while self.hold_begun.load(Ordering::Acquire) {
            self.held_begun.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn pass(&self) {
        while self.hold.load(Ordering::Acquire) {
            self.held.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

// The files are real ones, which only these platforms' `FileStore` accepts.
#[cfg(all(test, any(unix, windows)))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::super::tests::Temp;
    use super::*;
    use crate::storage::RetentionMode;
    use std::sync::atomic::AtomicU64;

    const NEEDED: u64 = 1_000;

    fn retention(mode: RetentionMode) -> RetentionConfig {
        RetentionConfig {
            mode,
            disk_bytes: 10_000,
            disk_reserve_bytes: NEEDED - 100,
            max_age_ns: 1,
            max_segment_bytes: 100,
            max_segment_ns: 1,
            max_index_bytes: 1,
            protected_bytes: 0,
            pre_ns: 0,
            post_ns: 0,
            max_segments: 8,
            max_events: 0,
            max_pins: 0,
            max_pin_bytes: 0,
            max_pin_ns: 0,
        }
    }
    fn store<F: FnMut() -> io::Result<u64>>(
        temp: &Temp,
        disk_queue: Option<&DiskQueue>,
        free: F,
    ) -> OutputStore<F> {
        let files = FileStore::at(&temp.0, free);
        OutputStore::new(files, &retention(RetentionMode::Circular), disk_queue)
    }
    fn file(temp: &Temp, sequence: u64, bytes: usize) {
        std::fs::write(temp.0.join(format!("{sequence}.mcap")), vec![1; bytes]).unwrap();
    }
    fn names(temp: &Temp) -> usize {
        std::fs::read_dir(&temp.0).unwrap().count()
    }
    fn enough() -> io::Result<u64> {
        Ok(NEEDED)
    }
    /// Poll `ready`; only a hang reaches the bound.
    fn until(ready: impl Fn() -> bool) {
        let begun = std::time::Instant::now();
        while !ready() {
            assert!(begun.elapsed() < Duration::from_secs(30), "never ready");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    /// The next file the caller handed over, if any.
    fn handed(work: &Receiver<Work>) -> Option<Unnamed> {
        match work.try_recv() {
            Ok(Work::Close(file)) => Some(file),
            Ok(Work::SyncAhead(_) | Work::Publish(_)) => panic!("nothing was written"),
            Ok(Work::Stop) => panic!("no stop was requested"),
            Err(_) => None,
        }
    }

    /// Every `AHEAD_BYTES` one sync ahead, never a second while one waits, and
    /// none for what the file thread synced itself.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn an_open_file_is_synced_ahead_one_sync_at_a_time() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        let mut sink = store.create(0).unwrap();
        let half = vec![1; (AHEAD_BYTES / 2) as usize];
        let ahead = || match work.try_recv() {
            Ok(Work::SyncAhead(ahead)) => Some(ahead),
            Ok(_) => panic!("nothing was deleted"),
            Err(_) => None,
        };
        sink.write_all(&half).unwrap();
        assert!(ahead().is_none(), "too little for a sync");
        sink.write_all(&half).unwrap();
        let first = ahead().unwrap();
        for _ in 0..6 {
            sink.write_all(&half).unwrap();
        }
        assert!(ahead().is_none(), "one at a time");
        // The file can be finished and renamed while a sync ahead waits.
        drop(first);
        sink.write_all(&half).unwrap();
        let late = ahead().unwrap();
        sink.sync_all().unwrap();
        store.finalize(0).unwrap();
        late.sync();
        drop(late);
        sink.write_all(&half).unwrap();
        assert!(ahead().is_none(), "the file thread synced the rest");
        assert_eq!(names(&temp), 1);
    }

    /// The sync ahead has its own open file description: on Linux the first
    /// sync on a description takes a write-out error with it.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_sync_ahead_shares_no_file_description() {
        let (temp, (disk_queue, _work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        let mut sink = store.create(0).unwrap();
        sink.write_all(&[1; 100]).unwrap();
        // A shared description would share the position too.
        let ahead = sink.ahead.as_ref().unwrap();
        assert_eq!((&*ahead.file).stream_position().unwrap(), 0);
        assert_eq!(sink.stream_position().unwrap(), 100);
    }

    /// Without the thread nothing changes for the file thread: the request is
    /// dropped and the next one is tried again.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn writing_goes_on_after_the_thread_ended() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        drop(work);
        let mut store = store(&temp, Some(&disk_queue), enough);
        let mut sink = store.create(0).unwrap();
        for _ in 0..4 {
            sink.write_all(&vec![1; AHEAD_BYTES as usize]).unwrap();
            assert!(!store.syncing.load(Ordering::Acquire));
        }
        sink.sync_all().unwrap();
    }

    /// The thread gives a finished file its name. One it has not started is
    /// published by a caller that waits, held thread or ended thread alike.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_finished_file_is_published_by_the_thread_or_by_who_waits() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        let finish = |store: &mut OutputStore<_>, sequence| {
            let mut sink = store.create(sequence).unwrap();
            sink.write_all(&[1; 10]).unwrap();
            assert!(store.publish_later(sequence, sink).is_ok());
        };
        let closed = |sequence: u64| temp.0.join(format!("{sequence}.mcap")).exists();
        finish(&mut store, 0);
        finish(&mut store, 1);
        assert!(store.published(false).is_none());
        assert!(!closed(0));
        let Ok(Work::Publish(first)) = work.try_recv() else {
            panic!("handed over");
        };
        first.run(|| ());
        assert!(store.published(false).unwrap().is_ok());
        assert!(closed(0) && !closed(1));
        assert!(store.published(true).unwrap().is_ok(), "taken back");
        assert!(closed(1));
        // The thread finds an empty slot and leaves the result alone.
        let Ok(Work::Publish(second)) = work.try_recv() else {
            panic!("handed over");
        };
        second.run(|| ());
        assert!(store.published(true).is_none(), "nothing is outstanding");
        drop(work);
        finish(&mut store, 2);
        assert!(store.published(false).unwrap().is_ok(), "the thread ended");
        assert!(closed(2));
        // A name that is taken fails, whoever publishes.
        file(&temp, 3, 1);
        finish(&mut store, 3);
        assert!(store.published(true).unwrap().is_err());
    }

    /// A file that cannot be synced keeps its unfinished name: the sync comes
    /// first and its error counts. A socket is a file that cannot be synced.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_file_that_cannot_be_synced_is_not_published() {
        let temp = Temp::new();
        let (active, closed) = (temp.0.join("0.active"), temp.0.join("0.mcap"));
        std::fs::write(&active, [1]).unwrap();
        let (socket, _other) = std::os::unix::net::UnixStream::pair().unwrap();
        let file = File::from(std::os::fd::OwnedFd::from(socket));
        assert!(publish_file(file, &active, &closed).is_err());
        assert!(active.exists() && !closed.exists());
    }

    /// The new name counts only once the directory is synced. One without the
    /// read permission allows the rename but cannot be opened for the sync.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_directory_that_cannot_be_synced_fails_the_publication() {
        use std::os::unix::fs::PermissionsExt;
        let temp = Temp::new();
        let (active, closed) = (temp.0.join("0.active"), temp.0.join("0.mcap"));
        std::fs::write(&active, [1]).unwrap();
        let file = File::open(&active).unwrap();
        let allow = |mode| {
            std::fs::set_permissions(&temp.0, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o300);
        // Root opens it anyway, and then nothing fails.
        let root = File::open(&temp.0).is_ok();
        let result = publish_file(file, &active, &closed);
        allow(0o700);
        assert!(closed.exists());
        assert_eq!(result.is_err(), !root);
    }

    /// The thread reports a failure as one, and so does a publication that
    /// ended without a result.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_publication_that_failed_or_broke_off_is_an_error() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        for (sequence, wait) in [(0, false), (1, false), (2, true)] {
            let mut sink = store.create(sequence).unwrap();
            sink.write_all(&[1; 10]).unwrap();
            assert!(store.publish_later(sequence, sink).is_ok());
            let Ok(Work::Publish(publish)) = work.try_recv() else {
                panic!("handed over");
            };
            if sequence == 0 {
                file(&temp, sequence, 1);
                publish.run(|| ());
            } else {
                // The thread took the file and never answered.
                drop(take(&publish.slot).unwrap());
                drop(publish);
            }
            assert!(store.published(wait).unwrap().is_err(), "file {sequence}");
        }
    }

    /// A waiting sync ahead does not hold the space of a file deleted since,
    /// and a running one is waited for on a full disk.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_sync_ahead_does_not_hide_the_space_of_a_deleted_file() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let (free, probes) = (AtomicU64::new(NEEDED - 1), AtomicU64::new(0));
        let mut store = store(&temp, Some(&disk_queue), || {
            let answer = free.load(Ordering::Acquire);
            probes.fetch_add(1, Ordering::AcqRel);
            Ok(answer)
        });
        let mut sink = store.create(0).unwrap();
        sink.write_all(&vec![1; AHEAD_BYTES as usize]).unwrap();
        let Ok(Work::SyncAhead(ahead)) = work.try_recv() else {
            panic!("handed over");
        };
        let running = ahead.file.upgrade().unwrap();
        assert!(store.publish_later(0, sink).is_ok());
        assert!(store.published(true).unwrap().is_ok());
        store.remove(0).unwrap();
        assert_eq!(Arc::strong_count(&running), 1, "only the running sync");
        let (free, probes) = (&free, &probes);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                until(|| probes.load(Ordering::Acquire) == 1);
                drop(running);
                assert!(ahead.file.upgrade().is_none(), "nothing left to sync");
                free.store(NEEDED, Ordering::Release);
                drop(ahead);
            });
            assert_eq!(store.available_bytes().unwrap(), NEEDED);
        });
        assert_eq!(probes.load(Ordering::Acquire), 2, "read again");
    }

    /// A sync ahead that ends right after the space was read may have held a
    /// deleted file: that value is not the answer.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_sync_ahead_that_ends_during_the_probe_is_not_missed() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), || {
            Ok(match work.try_recv() {
                Ok(Work::SyncAhead(_)) => NEEDED - 1,
                _ => NEEDED,
            })
        });
        let mut sink = store.create(0).unwrap();
        sink.write_all(&vec![1; AHEAD_BYTES as usize]).unwrap();
        assert_eq!(store.available_bytes().unwrap(), NEEDED);
    }

    /// The name is gone when `remove` returns, the contents follow after the
    /// directory sync, and a file that cannot be removed is an error at once.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn the_name_goes_at_once_and_the_contents_after_the_sync() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        file(&temp, 0, 10);
        store.remove(0).unwrap();
        assert_eq!(names(&temp), 0);
        assert!(handed(&work).is_none(), "before the directory sync");
        store.sync_directory().unwrap();
        assert!(handed(&work).is_some());
        assert_eq!(store.remove(0).unwrap_err().kind(), io::ErrorKind::NotFound);
        store.sync_directory().unwrap();
        assert!(handed(&work).is_none(), "nothing was removed");
    }

    /// While this output's last file is still being closed, the next one is
    /// deleted to the end by the caller. Another output is not affected.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn one_file_per_output_waits_and_outputs_are_independent() {
        let (a, b, (disk_queue, work)) = (Temp::new(), Temp::new(), DiskQueue::new());
        let mut first = store(&a, Some(&disk_queue), enough);
        let mut second = store(&b, Some(&disk_queue), enough);
        for n in 0..3 {
            file(&a, n, 10);
            file(&b, n, 10);
        }
        first.remove(0).unwrap();
        first.sync_directory().unwrap();
        let open = handed(&work).unwrap();
        first.remove(1).unwrap();
        assert!(
            first.deleter.as_ref().unwrap().unnamed.is_none(),
            "deleted to the end by the caller"
        );
        first.sync_directory().unwrap();
        assert!(handed(&work).is_none());
        assert_eq!(names(&a), 1);
        second.remove(0).unwrap();
        second.sync_directory().unwrap();
        assert!(handed(&work).is_some(), "the other output hands over");
        drop(open);
        first.remove(2).unwrap();
        first.sync_directory().unwrap();
        assert!(handed(&work).is_some(), "closed: the next is handed over");
    }

    /// Of several files deleted together, the largest is handed over.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn the_largest_of_several_files_is_handed_over() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), enough);
        for (n, bytes) in [(0, 10), (1, 300), (2, 20)] {
            file(&temp, n, bytes);
            store.remove(n).unwrap();
        }
        store.sync_directory().unwrap();
        assert_eq!(names(&temp), 0);
        let largest = handed(&work).unwrap();
        assert_eq!(largest.bytes, 300);
        assert_eq!(largest._file.metadata().unwrap().len(), 300);
        assert!(handed(&work).is_none());
    }

    /// Space short because a file of another output is still being closed:
    /// the probe waits for it and reads again, so nothing else is deleted.
    /// With nothing to wait for it answers at once.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_full_disk_waits_for_the_files_of_every_output() {
        let (a, b, (disk_queue, work)) = (Temp::new(), Temp::new(), DiskQueue::new());
        let free = AtomicU64::new(NEEDED - 1);
        let probes = AtomicU64::new(0);
        // Counted after the value is read: the count releases the file.
        let probe = || {
            let answer = free.load(Ordering::Acquire);
            probes.fetch_add(1, Ordering::AcqRel);
            Ok(answer)
        };
        let mut first = store(&a, Some(&disk_queue), enough);
        let mut second = store(&b, Some(&disk_queue), probe);
        assert_eq!(second.available_bytes().unwrap(), NEEDED - 1);
        assert_eq!(probes.load(Ordering::Acquire), 1, "nothing to wait for");
        file(&a, 0, 10);
        first.remove(0).unwrap();
        first.sync_directory().unwrap();
        let (open, free, probes) = (handed(&work).unwrap(), &free, &probes);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                // Closed only after the short answer was given.
                until(|| probes.load(Ordering::Acquire) == 2);
                free.store(NEEDED, Ordering::Release);
                drop(open);
            });
            assert_eq!(second.available_bytes().unwrap(), NEEDED);
        });
        assert_eq!(probes.load(Ordering::Acquire), 3, "read again");
        // Enough space never waits, whatever is still open.
        file(&a, 1, 10);
        first.remove(1).unwrap();
        first.sync_directory().unwrap();
        assert_eq!(second.available_bytes().unwrap(), NEEDED);
    }

    /// With several IO threads, another output can ask while this one holds
    /// a file it has not handed over yet, or closes one itself: that file
    /// counts as open from before its name goes.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_file_not_yet_handed_over_is_waited_for() {
        let (a, b, (disk_queue, _work)) = (Temp::new(), Temp::new(), DiskQueue::new());
        let (free, probes) = (AtomicU64::new(NEEDED - 1), AtomicU64::new(0));
        let mut first = store(&a, Some(&disk_queue), enough);
        let mut second = store(&b, Some(&disk_queue), || {
            let answer = free.load(Ordering::Acquire);
            probes.fetch_add(1, Ordering::AcqRel);
            Ok(answer)
        });
        file(&a, 0, 10);
        first.remove(0).unwrap();
        let (free, probes) = (&free, &probes);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                until(|| probes.load(Ordering::Acquire) == 1);
                free.store(NEEDED, Ordering::Release);
                drop(first);
            });
            assert_eq!(second.available_bytes().unwrap(), NEEDED);
        });
        assert_eq!(probes.load(Ordering::Acquire), 2, "read again");
    }

    /// A file closed right after the space was read: the value read before is
    /// not the answer, although nothing is left to wait for.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_file_closed_during_the_probe_is_not_missed() {
        let (a, b, (disk_queue, work)) = (Temp::new(), Temp::new(), DiskQueue::new());
        let mut first = store(&a, Some(&disk_queue), enough);
        file(&a, 0, 10);
        first.remove(0).unwrap();
        first.sync_directory().unwrap();
        let mut open = handed(&work);
        let mut second = store(&b, Some(&disk_queue), || {
            Ok(if open.take().is_some() {
                NEEDED - 1
            } else {
                NEEDED
            })
        });
        assert_eq!(second.available_bytes().unwrap(), NEEDED);
    }

    /// On a full disk this output's own file is closed by the caller, before
    /// the directory sync: a filesystem that counts deleted space only once
    /// the deletion is durable then has it in the next value.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_full_disk_closes_the_own_file_before_the_sync() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), || Ok(0));
        file(&temp, 0, 10);
        store.remove(0).unwrap();
        store.available_bytes().unwrap();
        assert!(store.deleter.as_ref().unwrap().unnamed.is_none());
        store.sync_directory().unwrap();
        assert!(handed(&work).is_none());
    }

    /// Whoever sees no open file finds it closed: the count drops after the
    /// close, never before. The other end of a socket shows the close; the
    /// rounds make the short window of a wrong order visible.
    #[test]
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)]
    fn the_count_drops_only_after_the_close() {
        use std::io::Read;
        use std::os::unix::net::UnixStream;
        let _undisturbed = super::super::tests::OPEN_FILES.lock();
        let (disk_queue, work) = DiskQueue::new();
        let closer = std::thread::spawn(move || {
            while let Ok(Work::Close(file)) = work.recv() {
                drop(file);
            }
        });
        for round in 0..5_000 {
            let (mut seen, held) = UnixStream::pair().unwrap();
            seen.set_nonblocking(true).unwrap();
            let file = Unnamed {
                _file: File::from(std::os::fd::OwnedFd::from(held)),
                bytes: 0,
                _closing: Closing(Arc::default()),
                _open: Open::new(&disk_queue.open),
            };
            assert!(disk_queue.queue.send(Work::Close(file)).is_ok());
            while disk_queue.any_open() {
                std::hint::spin_loop();
            }
            assert_eq!(seen.read(&mut [0]).ok(), Some(0), "open in round {round}");
        }
        drop(disk_queue);
        closer.join().unwrap();
    }

    /// Without the thread the caller releases the contents, and nobody waits
    /// for a file that was still queued when it ended.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn an_ended_thread_leaves_no_file_open_and_nobody_waiting() {
        let (temp, (disk_queue, work)) = (Temp::new(), DiskQueue::new());
        let mut store = store(&temp, Some(&disk_queue), || Ok(0));
        file(&temp, 0, 10);
        file(&temp, 1, 10);
        store.remove(0).unwrap();
        store.sync_directory().unwrap();
        assert_eq!(disk_queue.open.load(Ordering::Acquire), 1);
        drop(work);
        assert_eq!(disk_queue.open.load(Ordering::Acquire), 0);
        store.remove(1).unwrap();
        store.sync_directory().unwrap();
        assert_eq!(disk_queue.open.load(Ordering::Acquire), 0);
        assert!(!disk_queue.wait_closed());
        assert_eq!(names(&temp), 0);
    }

    /// An output keeps its end of the queue beyond the scope, so only the
    /// dropped guard ends the thread when the scope is left early.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn leaving_the_scope_early_stops_the_thread() {
        let (disk_queue, work) = DiskQueue::new();
        let kept = disk_queue.clone();
        let (done, ended) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::thread::scope(|scope| {
                let _thread = DiskThread::spawn(scope, disk_queue, work, Arc::default())?;
                Err::<(), _>(io::Error::other("a later start step failed"))
            });
            done.send(result.is_err()).unwrap();
        });
        assert!(ended.recv_timeout(Duration::from_secs(10)).unwrap());
        assert!(kept.queue.send(Work::Stop).is_err(), "the thread ended");
    }

    /// A continuous output never deletes, but shares the disk with one that
    /// does: it waits as well, before its retention rejects a record.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn a_continuous_output_waits_for_the_files_of_a_ring() {
        let (a, b, (disk_queue, work)) = (Temp::new(), Temp::new(), DiskQueue::new());
        let mut ring = store(&a, Some(&disk_queue), enough);
        file(&a, 0, 10);
        ring.remove(0).unwrap();
        ring.sync_directory().unwrap();
        let mut open = handed(&work);
        let files = FileStore::at(&b.0, || {
            Ok(if open.take().is_some() {
                NEEDED - 1
            } else {
                NEEDED
            })
        });
        let mut continuous = OutputStore::new(
            files,
            &retention(RetentionMode::Continuous),
            Some(&disk_queue),
        );
        assert!(continuous.deleter.is_none());
        assert_eq!(continuous.available_bytes().unwrap(), NEEDED);
    }

    /// The retention after `records` one-record files (the last one active),
    /// over a store whose free space is what the open files really leave: a
    /// deleted file gives its space back once no handle is left. `short` is
    /// how many files' worth of space is missing.
    #[cfg(target_os = "linux")]
    fn with_full_disk(
        records: u64,
        short: u64,
        test: impl FnOnce(
            &mut crate::storage::SegmentLog<OutputStore<Probe>>,
            &Temp,
            &DiskQueue,
            &TestHooks,
            &AtomicU64,
        ),
    ) {
        use crate::capture::{CaptureOwner, ChannelConfig};
        use crate::config::SessionBuilder;
        use crate::logger::{Budget, Retention, WriterQuota, budget, output::Selection};
        use crate::storage::{SegmentLog, StorageChannel};

        // The probe reads `/proc/self/fd`.
        let _undisturbing = super::super::tests::OPEN_FILES.lock();
        let temp = Temp::new();
        let channel = ChannelConfig::new(1, 7, 1);
        let channels = vec![StorageChannel {
            channel,
            topic: "blob".into(),
            payload_encoding: "opaque".into(),
            schema: None,
        }];
        let settings = Budget::new()
            .memory_bytes(64 << 20)
            .sync_every(Duration::from_millis(20))
            .drop_deadline(Duration::from_secs(3))
            .writer_quota(WriterQuota::small(64, 64));
        let mut d = budget::derive(
            &settings,
            &[None],
            &channels,
            &[Selection::files(vec![1])],
            &[Retention::ring(32 << 20)],
            budget::Extra::default(),
        )
        .unwrap();
        d.writer.max_records = 1;
        let plan = SessionBuilder::new(d.session)
            .validate(&d.platform)
            .unwrap();
        let mut owner =
            CaptureOwner::new_tracked(&plan, 42, 1, &[channel], &d.routing, d.completion).unwrap();
        owner.scope(|mut scope| {
            let (_, input) = scope.next().unwrap();
            let router = crate::routing::Router::new(&plan, vec![input], d.routing).unwrap();
            let budget = router.writer_budget(1).unwrap();
            let needed = d.retention[0].free_needed();
            let (base, full) = (temp.0.clone(), Arc::new(AtomicBool::new(false)));
            let filled = Arc::clone(&full);
            // Answers given on the full disk.
            let probes = Arc::new(AtomicU64::new(0));
            let answered = Arc::clone(&probes);
            let probe: Probe = Box::new(move || {
                if !filled.load(Ordering::Acquire) {
                    return Ok(u64::MAX);
                }
                // One unit per file that is gone and closed.
                let unnamed = std::fs::read_dir("/proc/self/fd")?
                    .filter_map(|fd| std::fs::read_link(fd.ok()?.path()).ok())
                    .filter(|p| p.starts_with(&base) && p.to_string_lossy().ends_with("(deleted)"))
                    .count() as u64;
                let created =
                    std::fs::read_dir(base.join(format!("{:032x}/1", 42)))?.count() as u64;
                let free = needed - short + (records - created.min(records)) - unnamed;
                answered.fetch_add(1, Ordering::AcqRel);
                Ok(free)
            });
            let files = FileStore::new(&temp.0, &budget, probe).unwrap();
            let (disk_queue, work) = DiskQueue::new();
            let store = OutputStore::new(files, &d.retention[0], Some(&disk_queue));
            let mut log =
                SegmentLog::new(budget, d.writer, channels, d.retention[0], store, 0).unwrap();
            for n in 1..=records {
                log.append(record(n), &[1], n).unwrap();
            }
            let hooks = Arc::<TestHooks>::default();
            full.store(true, Ordering::Release);
            std::thread::scope(|scope| {
                let _thread =
                    DiskThread::spawn(scope, disk_queue.clone(), work, Arc::clone(&hooks)).unwrap();
                test(&mut log, &temp, &disk_queue, &hooks, &probes);
            });
        });
    }
    #[cfg(target_os = "linux")]
    type Probe = Box<dyn FnMut() -> io::Result<u64>>;
    #[cfg(target_os = "linux")]
    fn record(sequence: u64) -> crate::capture::CapturedRecord {
        use crate::capture::{CaptureReceipt, CapturedRecord, Importance, Level, RecordMetadata};
        CapturedRecord {
            receipt: CaptureReceipt {
                session_id: 42,
                producer_id: 0,
                accepted_seq: sequence,
            },
            metadata: RecordMetadata {
                channel_id: 1,
                schema_id: 7,
                schema_version: 1,
                mono_ns: sequence,
                real_ns: 0,
                source_time: None,
                level: Level::Info,
                importance: Some(Importance::Normal),
            },
            revision: 1,
            payload_len: 1,
        }
    }

    /// End to end on a full disk: exactly the files whose space is needed are
    /// deleted, although their space comes back only when they are closed.
    #[test]
    #[cfg(target_os = "linux")]
    #[cfg_attr(miri, ignore)]
    fn a_full_disk_costs_exactly_the_files_it_needs() {
        with_full_disk(5, 2, |log, _, _, _, _| {
            log.append(record(6), &[1], 6).unwrap();
            let left: Vec<_> = log.segments().iter().map(|s| s.sequence).collect();
            assert_eq!(left, [2, 3, 4], "0 and 1 made room");
        });
    }
    /// Space short only because another output's deleted file is still open:
    /// nothing is deleted for it, and an output without a file to delete does
    /// not reject the record.
    #[test]
    #[cfg(target_os = "linux")]
    #[cfg_attr(miri, ignore)]
    fn a_file_of_another_output_costs_neither_a_file_nor_a_record() {
        for records in [1, 5] {
            with_full_disk(records, 0, |log, temp, disk_queue, hooks, probes| {
                let other = temp.0.join("other");
                std::fs::create_dir(&other).unwrap();
                std::fs::write(other.join("0.mcap"), [1; 10]).unwrap();
                let files = FileStore::at(&other, enough);
                let circular = retention(RetentionMode::Circular);
                let mut other = OutputStore::new(files, &circular, Some(disk_queue));
                hooks.hold.store(true, Ordering::Release);
                other.remove(0).unwrap();
                other.sync_directory().unwrap();
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                        until(|| probes.load(Ordering::Acquire) > 0);
                        hooks.hold.store(false, Ordering::Release);
                    });
                    log.append(record(records + 1), &[1], records + 1).unwrap();
                });
                assert_eq!(log.segments().len() as u64, records, "all are kept");
            });
        }
    }
}
