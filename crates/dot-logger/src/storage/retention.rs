use super::catalog::Catalog;
use super::*;
use crate::capture::CapturedRecord;
use crate::control::{SyncResult, SyncWork};
use crate::routing::Delivery;
use std::io;
use std::path::{Path, PathBuf};

/// Host-owned general-path file operations. Implementations must not overwrite
/// existing files, and must keep one exclusive session/target namespace.
/// The logger only removes closed sequences it published in its own catalog.
pub trait SegmentStore {
    /// Seekable file/adapter sink; logger buffering is separately reserved.
    type Sink: SyncSink;
    /// Whether this adapter meets its platform's directory-entry contract:
    /// `sync_directory` either makes created, renamed and removed entries
    /// durable or, where the platform offers no such call, relies on a
    /// documented guarantee instead (see [`FileStore`] on Windows). False
    /// means neither, and the logger refuses to start such a store.
    fn directory_sync_supported(&self) -> bool;
    /// Fresh observed filesystem free bytes. Concurrent external writes can race it.
    fn available_bytes(&mut self) -> io::Result<u64>;
    /// Create a new empty sequence.active file, refusing existing paths.
    fn create(&mut self, sequence: u64) -> io::Result<Self::Sink>;
    /// Rename the synced, closed active file to sequence.mcap without replacement.
    fn finalize(&mut self, sequence: u64) -> io::Result<()>;
    /// Synchronize directory metadata as `directory_sync_supported` describes;
    /// an adapter without any such contract must return an error, never `Ok`.
    fn sync_directory(&mut self) -> io::Result<()>;
    /// Remove only the named previously published closed file.
    fn remove(&mut self, sequence: u64) -> io::Result<()>;
    /// Take over a finished file: synchronize, finalize and synchronize the
    /// directory elsewhere, in the order of these calls. `Err` returns the file
    /// to a caller that then does it all itself, as by default.
    #[doc(hidden)]
    fn publish_later(&mut self, _sequence: u64, file: Self::Sink) -> Result<(), Self::Sink> {
        Err(file)
    }
    /// The result of the oldest file taken over; `None` when `wait` is false and
    /// it is not there yet. With `wait` the store may do the work in this call.
    /// Called only while one is outstanding.
    #[doc(hidden)]
    fn published(&mut self, _wait: bool) -> Option<io::Result<()>> {
        None
    }
}

/// Files a log may have handed over at once, and their bytes unless it is one.
/// They bound what waits for the disk behind the open file; beyond them the log
/// waits, as it did for every file.
pub(crate) const MAX_PENDING_FILES: usize = 4;
const MAX_PENDING_BYTES: u64 = 64 * 1024 * 1024;
/// Whether the unpublished files leave no room for one more of `next` bytes.
fn too_far_behind(pending: impl ExactSizeIterator<Item = u64>, next: u64) -> bool {
    pending.len() >= MAX_PENDING_FILES
        || pending.sum::<u64>().saturating_add(next) > MAX_PENDING_BYTES
}
/// Calls of a barrier that find its files unfinished before it waits for them.
const BARRIER_TRIES: u32 = 16;
/// Standard filesystem store in a fresh system-named session/target directory.
/// The host supplies an actual free-space probe; there is no invented capacity.
/// `remove` releases the file's space before it returns, which takes tens of
/// milliseconds for a large file. On Unix, directory entries are made durable with a directory fsync. On
/// Windows, which cannot open a directory for flushing through std, file
/// contents are still flushed (`FlushFileBuffers`) but the directory is not:
/// entries rely on local NTFS metadata journaling, which keeps each entry
/// change atomic but may apply it late. After a power loss a rename may be
/// missing, which loses nothing because recovery reads `.active` files, and a
/// ring file removed shortly before may reappear, so the directory can briefly
/// hold more than the ring limit. FAT32, exFAT and network shares (SMB) do not
/// journal entries and give no such guarantee; use a local NTFS directory.
/// Other hosts can implement SegmentStore with their own capability-aware
/// primitives.
pub struct FileStore<F: FnMut() -> io::Result<u64>> {
    directory: PathBuf,
    free: F,
}
pub(crate) fn sync_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(path)?.sync_all()
    }
    #[cfg(windows)]
    {
        // No std primitive flushes a directory; local NTFS journals the entry
        // (atomic, possibly late; see FileStore, REV-072 RV-194).
        let _ = path;
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(io::ErrorKind::Unsupported.into())
    }
}
/// Make a finished file durable and give it its final name, durably too. The
/// steps of `SegmentLog::publish`, for a store that takes them over.
pub(crate) fn publish_file(file: std::fs::File, active: &Path, closed: &Path) -> io::Result<()> {
    file.sync_all()?;
    drop(file);
    rename_new(active, closed)?;
    sync_dir(closed.parent().ok_or(io::ErrorKind::InvalidInput)?)
}
fn rename_new(active: &Path, closed: &Path) -> io::Result<()> {
    if closed.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    // The namespace is exclusively owned by this adapter/host; external
    // mutation of generated filenames is outside the SegmentStore contract.
    std::fs::rename(active, closed)
}
impl<F: FnMut() -> io::Result<u64>> FileStore<F> {
    /// Create a fresh target namespace below an existing trusted base directory.
    /// Existing target directories are rejected; recover existing files with
    /// the recovery API instead.
    /// An existing session path must be a real directory, not a symbolic link:
    /// the metadata check rejects symlink traversal into a different namespace.
    /// The host must keep the trusted base and session namespace exclusively
    /// controlled during use; this check does not prevent concurrent path replacement.
    pub fn new(base: &Path, budget: &WriterBudget, free: F) -> io::Result<Self> {
        if !cfg!(any(unix, windows)) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let session = base.join(format!("{:032x}", budget.session));
        match std::fs::create_dir(&session) {
            Ok(()) => {}
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && std::fs::symlink_metadata(&session)?.file_type().is_dir() => {}
            Err(e) => return Err(e),
        }
        sync_dir(base)?;
        let directory = session.join(budget.target.to_string());
        std::fs::create_dir(&directory)?;
        sync_dir(&session)?;
        sync_dir(&directory)?;
        Ok(Self { directory, free })
    }
    /// Owned namespace containing only system-generated segment filenames.
    pub fn directory(&self) -> &Path {
        &self.directory
    }
    /// A store over an existing directory, without a session namespace.
    #[cfg(test)]
    pub(crate) fn at(directory: &Path, free: F) -> Self {
        Self {
            directory: directory.to_path_buf(),
            free,
        }
    }
    /// Path of a file that is still written.
    pub(crate) fn active_path(&self, seq: u64) -> PathBuf {
        self.directory.join(format!("{seq}.active"))
    }
    /// Path of a published file.
    pub(crate) fn closed_path(&self, seq: u64) -> PathBuf {
        self.directory.join(format!("{seq}.mcap"))
    }
}
impl<F: FnMut() -> io::Result<u64>> SegmentStore for FileStore<F> {
    type Sink = std::fs::File;
    fn directory_sync_supported(&self) -> bool {
        cfg!(any(unix, windows))
    }
    fn available_bytes(&mut self) -> io::Result<u64> {
        (self.free)()
    }
    fn create(&mut self, seq: u64) -> io::Result<Self::Sink> {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(self.active_path(seq))
    }
    fn finalize(&mut self, seq: u64) -> io::Result<()> {
        rename_new(&self.active_path(seq), &self.closed_path(seq))
    }
    fn sync_directory(&mut self) -> io::Result<()> {
        sync_dir(&self.directory)
    }
    fn remove(&mut self, seq: u64) -> io::Result<()> {
        std::fs::remove_file(self.closed_path(seq))
    }
}
/// Fixed general-path retention failures; file IO errors preserve the OS cause.
#[derive(Debug)]
pub enum RetentionError {
    /// Invalid, overflowing, or undersized explicit configuration.
    InvalidConfig,
    /// Record identity/schema/sequence/length is invalid.
    InvalidRecord,
    /// Host management time moved backwards.
    TimeBackwards,
    /// Disk reserve, retention bytes/age, or catalog count cannot be satisfied.
    Capacity,
    /// Event slots or unique protected-byte quota is exhausted.
    EventQuota,
    /// Pin count, byte, or lifetime limit is exhausted.
    PinLimit,
    /// Further reads on a pin have expired; release still ends deletion protection.
    Expired,
    /// An event/pin/file identity does not belong to this live catalog.
    UnknownToken,
    /// Adapter cannot synchronize directory metadata; never treated as success.
    UnsupportedDirectorySync,
    /// An earlier IO/publication failure stopped this owner.
    Poisoned,
    /// Underlying single-segment storage error.
    Storage(StorageError),
    /// Filesystem/adapter error.
    Io(io::Error),
}
impl std::fmt::Display for RetentionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "retention error: {self:?}")
    }
}
impl std::error::Error for RetentionError {}
impl From<StorageError> for RetentionError {
    fn from(e: StorageError) -> Self {
        Self::Storage(e)
    }
}
impl From<io::Error> for RetentionError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
/// Retention batch failure with accepted, flushed, and reported prefixes.
/// A partial append rejection never authorizes replaying accepted file writes.
#[derive(Debug)]
pub struct RetentionBatchError {
    /// Capacity/protection/IO/completion cause, preserved without collapsing categories.
    pub error: RetentionError,
    /// Accepted prefix, possibly spanning already closed files.
    pub appended: usize,
    /// Prefix flushed or durably published before the failure, including earlier rotations.
    pub written: usize,
    /// Prefix with successful Written completion reports.
    pub reported: usize,
}
impl std::fmt::Display for RetentionBatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "retention batch error: {}", self.error)
    }
}
impl std::error::Error for RetentionBatchError {}
/// Limit responsible for rotating before accepting the next message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RotationReason {
    /// Next delivery belongs to another user configuration revision.
    Revision,
    /// Conservative encoded bytes including summary/footer.
    Bytes,
    /// Host monotonic segment age.
    Time,
    /// Per-segment message count.
    Records,
    /// Chunk/index count from the bounded MCAP writer.
    Index,
}
/// Accepted file location and optional preceding rotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppendReport {
    /// Sequence that accepted the record.
    pub segment: u64,
    /// Limit that forced a rotation before this append.
    pub rotated: Option<RotationReason>,
}
/// What became of the records of one of a log's files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fate {
    /// Not known yet: the file is open or being published.
    Open,
    Durable,
    /// Some or all of them will not become durable for certain.
    Lost,
}
/// A synchronization of a log's records, called for until it is not `Busy`.
pub(crate) struct Barrier {
    /// The file open when it began: its records are in no later one.
    last: u64,
    tries: u32,
}
struct Active {
    sequence: u64,
    opened: u64,
    records: usize,
    upper: u64,
    range: Option<(u64, u64)>,
    visible: Option<(u64, u64)>,
}
/// Exclusive management-path owner of a finite rotating file set.
/// Feed target deliveries in producer FIFO order; never skip a target delivery
/// and then claim its sync barrier. All time arguments share a host/session
/// monotonic nanosecond domain; record timestamps may still arrive out of order.
/// Drop performs no footer, rename, deletion, or synchronization IO.
pub struct SegmentLog<S: SegmentStore> {
    store: S,
    writer: Option<SegmentWriter<S::Sink>>,
    active: Option<Active>,
    config: WriterConfig,
    channels: Vec<StorageChannel>,
    first: Box<[u64]>,
    /// Per producer: first appended sequence not yet synced, 0 when none.
    unsynced: Box<[u64]>,
    last: Box<[u64]>,
    /// The target's appended marks when this log started.
    base: Box<[u64]>,
    /// Appended records not yet covered by a sync of their file.
    dirty: bool,
    appended_records: u64,
    published_records: u64,
    /// Closed files the store has taken over and not reported yet, oldest
    /// first. They are in the catalog for its accounting, but are neither
    /// durable nor deletable, and the log stays `dirty` with them.
    pending: std::collections::VecDeque<(u64, u64)>,
    /// Handed-over files that were not published.
    unpublished: Vec<u64>,
    /// The barrier a Busy `sync_work` returned, the file that was open at its
    /// first call (its records are in no later one), and its calls so far.
    barrier: Option<(crate::control::SyncToken, u64, u32)>,
    /// Free bytes left by this batch's last passed room check, less what the
    /// batch appended since. `None` before the first check of a batch or file.
    room_left: Option<u64>,
    now: u64,
    next: u64,
    poisoned: bool,
    sealed: bool,
    budget: WriterBudget,
    target: TargetLease,
    // Last: retained logger allocations are released before their reservation.
    catalog: Catalog,
}
impl<S: SegmentStore> Drop for SegmentLog<S> {
    fn drop(&mut self) {
        // Unsynced records stay owed: no later file of this target stands in
        // for them (REV-052 RV-128).
        if self.dirty {
            self.budget
                .target_state
                .files
                .owe(&self.unsynced, &self.last);
        }
    }
}
fn catalog_extra(
    config: WriterConfig,
    channels: usize,
    producers: usize,
) -> Result<usize, RetentionError> {
    config
        .max_metadata_bytes
        .checked_mul(4)
        .and_then(|n| n.checked_add(channels.checked_mul(1024)?))
        .and_then(|n| n.checked_add(producers.checked_mul(32)?))
        .and_then(|n| n.checked_add(config.max_payload_bytes.checked_add(codec::OVERHEAD)?))
        .ok_or(RetentionError::InvalidConfig)
}
/// Peak output bytes one log holds: its catalog plus one active writer
/// (rotation publishes the old writer before opening the next). Shared
/// with the facade sizing so both use the constructors' formulas.
/// Bytes an MCAP message record adds besides its data: opcode, length,
/// channel, sequence, log time and publish time.
const MESSAGE_HEADER_BYTES: u64 = 1 + 8 + 2 + 4 + 8 + 8;

/// Smallest closed segment a size- or count-based rotation can produce. A
/// segment rotates once its per-record upper bounds (`record_bound`) reach
/// `max_segment_bytes` or it holds `max_records`, while each record really
/// adds at least its MCAP message header. Time rotation and shutdown can
/// close smaller segments. Shared with the facade's segment-count sizing.
pub(crate) fn smallest_rotated_segment(max_segment_bytes: u64, max_records: usize) -> u64 {
    let by_bytes = max_segment_bytes.saturating_mul(MESSAGE_HEADER_BYTES) / RECORD_BOUND_OVERHEAD;
    let by_records = (max_records as u64).saturating_mul(MESSAGE_HEADER_BYTES);
    by_bytes.min(by_records).max(1)
}

/// `record_bound` of an empty payload.
const RECORD_BOUND_OVERHEAD: u64 = codec::OVERHEAD as u64 + 2048;

pub(crate) fn log_required(
    config: WriterConfig,
    channels: &[StorageChannel],
    producers: usize,
    retention: &RetentionConfig,
) -> Result<usize, RetentionError> {
    let writer = config.reservation(channels, producers)?;
    let catalog = Catalog::required(retention, catalog_extra(config, channels.len(), producers)?)?;
    writer
        .checked_add(catalog)
        .ok_or(RetentionError::InvalidConfig)
}
fn base_bound(
    config: WriterConfig,
    channels: usize,
    loss_rows: usize,
) -> Result<u64, RetentionError> {
    let reports = loss_rows
        .div_ceil(crate::loss::ROWS_PER_REPORT)
        .checked_mul(2)
        .ok_or(RetentionError::InvalidConfig)?;
    16384u64
        .checked_add(
            (reports as u64)
                .checked_mul(crate::loss::CONTROL_CHARGE)
                .ok_or(RetentionError::InvalidConfig)?,
        )
        .and_then(|n| {
            n.checked_add(if loss_rows > 0 {
                crate::loss::DESCRIPTOR.len() as u64 * 2 + 8192
            } else {
                0
            })
        })
        .and_then(|n| n.checked_add(include_bytes!("record_meta.bin").len() as u64 * 2))
        .and_then(|n| n.checked_add((config.max_metadata_bytes as u64).checked_mul(4)?))
        .and_then(|n| n.checked_add((channels as u64).checked_mul(1024)?))
        .ok_or(RetentionError::InvalidConfig)
}
pub(crate) fn native_file_minimum(
    config: WriterConfig,
    channels: usize,
    loss_rows: usize,
) -> Result<u64, RetentionError> {
    base_bound(config, channels, loss_rows)?
        .checked_add(
            (config.max_payload_bytes as u64)
                .checked_add(RECORD_BOUND_OVERHEAD)
                .ok_or(RetentionError::InvalidConfig)?,
        )
        .ok_or(RetentionError::InvalidConfig)
}

pub(crate) fn loss_checkpoint_bounds(
    rows: usize,
    chunk_target_bytes: usize,
    checkpoints: usize,
) -> Result<(usize, usize, usize), RetentionError> {
    let parts = rows.div_ceil(crate::loss::ROWS_PER_REPORT);
    let chunks = super::writer::loss_chunks(parts, chunk_target_bytes)
        .checked_mul(checkpoints)
        .ok_or(RetentionError::InvalidConfig)?;
    let parts = parts
        .checked_mul(checkpoints)
        .ok_or(RetentionError::InvalidConfig)?;
    let index_bytes = chunks
        .checked_mul(512)
        .and_then(|n| n.checked_add(parts.checked_mul(64)?))
        .and_then(|n| n.checked_add(usize::from(chunks > 0) * 512))
        .ok_or(RetentionError::InvalidConfig)?;
    Ok((parts, chunks, index_bytes))
}

impl<S: SegmentStore> SegmentLog<S> {
    /// Validate, reserve finite metadata, and create the first active file.
    pub fn new(
        budget: WriterBudget,
        config: WriterConfig,
        channels: Vec<StorageChannel>,
        retention: RetentionConfig,
        store: S,
        now: u64,
    ) -> Result<Self, RetentionError> {
        retention.validate()?;
        config.reservation(&channels, budget.producers)?;
        config.validate_loss(budget.loss_rows())?;
        let (_, _, control_index_bytes) =
            loss_checkpoint_bounds(budget.loss_rows(), config.chunk_target_bytes, 2)?;
        let minimum = super::writer::MIN_INDEX_BYTES
            .checked_add(control_index_bytes)
            .ok_or(RetentionError::InvalidConfig)?;
        if retention.max_index_bytes < minimum {
            return Err(RetentionError::InvalidConfig);
        }
        if !store.directory_sync_supported() {
            return Err(RetentionError::UnsupportedDirectorySync);
        }
        let base = base_bound(config, channels.len(), budget.loss_rows())?;
        if base
            .checked_add(Self::record_bound(config.max_payload_bytes)?)
            .is_none_or(|n| n > retention.max_segment_bytes)
        {
            return Err(RetentionError::InvalidConfig);
        }
        let extra = catalog_extra(config, channels.len(), budget.producers)?;
        let catalog = Catalog::new(&budget, retention, extra)?;
        let target = TargetLease::enter(&budget)?;
        let producers = budget.producers;
        let channels: Vec<_> = channels
            .into_iter()
            .map(|mut c| {
                c.topic = c.topic.into_boxed_str().into_string();
                c.payload_encoding = c.payload_encoding.into_boxed_str().into_string();
                if let Some(schema) = c.schema.as_mut() {
                    schema.name = schema.name.take().map(|n| n.into_boxed_str().into_string());
                    schema.encoding = std::mem::take(&mut schema.encoding)
                        .into_boxed_str()
                        .into_string();
                    schema.descriptor = std::mem::take(&mut schema.descriptor)
                        .into_boxed_slice()
                        .into_vec();
                }
                c
            })
            .collect::<Vec<_>>()
            .into_boxed_slice()
            .into_vec();
        let mut log = Self {
            store,
            writer: None,
            active: None,
            catalog,
            config,
            channels,
            first: vec![0; producers].into_boxed_slice(),
            unsynced: vec![0; producers].into_boxed_slice(),
            last: vec![0; producers].into_boxed_slice(),
            base: budget.target_state.files.base(),
            dirty: false,
            appended_records: 0,
            published_records: 0,
            pending: std::collections::VecDeque::with_capacity(MAX_PENDING_FILES),
            unpublished: Vec::new(),
            barrier: None,
            now,
            room_left: None,
            next: 0,
            poisoned: false,
            sealed: false,
            budget,
            target,
        };
        log.open(now)?;
        Ok(log)
    }
    fn record_bound(bytes: usize) -> Result<u64, RetentionError> {
        (bytes as u64)
            .checked_add(RECORD_BOUND_OVERHEAD)
            .ok_or(RetentionError::InvalidRecord)
    }
    fn clock(&mut self, now: u64) -> Result<(), RetentionError> {
        if now < self.now {
            return Err(RetentionError::TimeBackwards);
        }
        self.now = now;
        Ok(())
    }
    fn healthy(&self) -> Result<(), RetentionError> {
        if self.poisoned || self.sealed {
            Err(RetentionError::Poisoned)
        } else {
            Ok(())
        }
    }
    /// Take the results of handed-over files, oldest first; `wait` for them
    /// while it says so for the files still outstanding. A failure poisons the
    /// log: the file's records were reported Written and will not be durable.
    /// The files behind it are still published, each for itself: they stay
    /// handed over until the next call. This one ends with the failure, as even
    /// asking the store without waiting can make it publish a file here.
    fn settle(&mut self, wait: impl Fn(&Self) -> bool) -> Result<(), RetentionError> {
        while let Some(&(sequence, _)) = self.pending.front() {
            let wait = wait(self);
            match self.store.published(wait) {
                Some(Ok(())) => {
                    self.pending.pop_front();
                }
                Some(Err(e)) => {
                    self.poisoned = true;
                    self.unpublished.push(sequence);
                    // The catalog ends before it, whatever follows.
                    self.catalog.closed.retain(|s| s.sequence < sequence);
                    self.pending.pop_front();
                    return Err(e.into());
                }
                None if wait => {
                    self.poisoned = true;
                    let left = self.pending.drain(..).map(|(sequence, _)| sequence);
                    self.unpublished.extend(left);
                    return Err(RetentionError::Poisoned);
                }
                None => break,
            }
        }
        Ok(())
    }
    /// Notice handed-over files that are done, without waiting. The owner calls
    /// it in quiet times too, so a failure does not wait for the next record.
    pub(crate) fn poll_published(&mut self) -> Result<(), RetentionError> {
        if self.pending.is_empty() {
            return Ok(());
        }
        self.settle(|_| false)
    }
    /// The same, waiting for all of them, those behind a failed one too.
    pub(crate) fn wait_published(&mut self) -> Result<(), RetentionError> {
        let mut result = Ok(());
        while !self.pending.is_empty() {
            result = result.and(self.settle(|_| true));
        }
        result
    }
    /// Make room for the next segment, deleting files where the mode allows.
    fn room(&mut self, now: u64, rotating: bool) -> Result<(), RetentionError> {
        let mut unsynced = false;
        let result = self.make_room(now, rotating, &mut unsynced);
        if unsynced {
            if let Err(e) = self.store.sync_directory() {
                // A deletion that failed before this keeps its own error.
                if !std::mem::replace(&mut self.poisoned, true) {
                    return Err(e.into());
                }
            }
        }
        result
    }
    /// `unsynced` is set while deleted names await the one directory sync
    /// that covers them all.
    fn make_room(
        &mut self,
        now: u64,
        rotating: bool,
        unsynced: &mut bool,
    ) -> Result<(), RetentionError> {
        loop {
            let cfg = self.catalog.config;
            let old = self
                .catalog
                .closed
                .iter()
                .any(|s| now.saturating_sub(s.opened_ns) >= cfg.max_age_ns);
            let closed = self.catalog.closed.iter().map(|s| s.bytes).sum::<u64>();
            let active = self.active.as_ref().map_or(0, |a| {
                if rotating {
                    a.upper
                } else {
                    cfg.max_segment_bytes
                }
            });
            let needed = if self.active.is_none() || rotating {
                cfg.max_segment_bytes
            } else {
                0
            };
            let count = self.catalog.closed.len()
                + usize::from(self.active.is_some())
                + usize::from(self.active.is_none() || rotating);
            let mut free = self.store.available_bytes()?;
            if *unsynced && free < cfg.free_needed() {
                // A filesystem may count the space of deleted files only once
                // the deletion is durable; without this, one more would go.
                *unsynced = false;
                if let Err(e) = self.store.sync_directory() {
                    self.poisoned = true;
                    return Err(e.into());
                }
                free = self.store.available_bytes()?;
            }
            let fits = closed
                .checked_add(active)
                .and_then(|n| n.checked_add(needed))
                .is_some_and(|n| n <= cfg.disk_bytes)
                && count <= cfg.max_segments
                && free >= cfg.free_needed();
            if !cfg.deletes() {
                let active_old = self
                    .active
                    .as_ref()
                    .is_some_and(|a| now.saturating_sub(a.opened) >= cfg.max_age_ns);
                return if fits && !old && !active_old {
                    self.room_left = Some(free);
                    Ok(())
                } else {
                    Err(RetentionError::Capacity)
                };
            }
            let candidate = self.catalog.closed.iter().position(|s| {
                now.saturating_sub(s.opened_ns) >= cfg.max_age_ns
                    && !self.catalog.pinned(s.sequence)
                    && !self.catalog.protected(s.mono_range)
            });
            let delete = if !fits {
                self.catalog.oldest_deletable()
            } else {
                candidate
            };
            if let Some(index) = delete {
                let seq = self.catalog.closed[index].sequence;
                if self.pending.iter().any(|(pending, _)| *pending == seq) {
                    // It has no final name yet; the answer may change with it.
                    self.settle(|log| log.pending.front().is_some_and(|(n, _)| *n <= seq))?;
                    continue;
                }
                if let Err(e) = self.store.remove(seq) {
                    self.poisoned = true;
                    return Err(e.into());
                }
                // Unlink already changed the live namespace. Do not offer a pin
                // to a missing file when the subsequent durability step fails.
                self.catalog.closed.remove(index);
                *unsynced = true;
            } else {
                return if fits {
                    self.room_left = Some(free);
                    Ok(())
                } else {
                    Err(RetentionError::Capacity)
                };
            }
        }
    }
    fn open(&mut self, now: u64) -> Result<(), RetentionError> {
        self.room(now, false)?;
        let sequence = self.next;
        let next = sequence.checked_add(1).ok_or(RetentionError::Capacity)?;
        // Checked for a file that did not exist yet: its first append checks.
        self.room_left = None;
        let sink = self.store.create(sequence)?;
        let writer = SegmentWriter::with_target(
            self.budget.clone(),
            self.config,
            self.channels.clone(),
            sink,
            self.target.clone(),
            false,
            sequence,
        )?;
        self.writer = Some(writer);
        self.active = Some(Active {
            sequence,
            opened: now,
            records: 0,
            upper: base_bound(self.config, self.channels.len(), self.budget.loss_rows())?,
            range: None,
            visible: None,
        });
        self.next = next;
        Ok(())
    }
    /// The owner's own store, for work outside the log's operations.
    pub(crate) fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }
    /// Closed files, published or taken over by the store to be published.
    /// Active/uncommitted files are never included.
    pub fn segments(&self) -> &[SegmentInfo] {
        &self.catalog.closed
    }
    /// Unique event-protected file bytes, reserving the entire overlapping active file.
    pub fn protected_bytes(&self) -> u64 {
        self.catalog
            .protected_bytes(self.active.as_ref().and_then(|a| a.range))
    }
    /// Append without reporting completion. Invalid inputs/capacity are rejected
    /// before appending; a rotation may have durably published earlier messages.
    pub fn append(
        &mut self,
        record: CapturedRecord,
        payload: &[u8],
        now: u64,
    ) -> Result<AppendReport, RetentionError> {
        self.append_with_budget(self.budget.clone(), record, payload, now)
    }
    /// Append using an explicitly retained budget from this same router/target.
    /// A changed revision rotates before accepting the record; capacity rejection
    /// preserves the old active file. Foreign budgets/records are rejected before IO.
    pub fn append_with_budget(
        &mut self,
        budget: WriterBudget,
        record: CapturedRecord,
        payload: &[u8],
        now: u64,
    ) -> Result<AppendReport, RetentionError> {
        self.healthy()?;
        if !self.budget.same_target(&budget) {
            return Err(RetentionError::InvalidRecord);
        }
        self.room_left = None;
        let budget = (budget.revision != self.budget.revision).then_some(budget);
        self.append_inner(budget, record, payload, now)
    }
    /// `budget` is this target's budget of another revision, `None` for the
    /// revision of the open file.
    fn append_inner(
        &mut self,
        budget: Option<WriterBudget>,
        record: CapturedRecord,
        payload: &[u8],
        now: u64,
    ) -> Result<AppendReport, RetentionError> {
        self.healthy()?;
        let revision = budget.as_ref().map_or(self.budget.revision, |b| b.revision);
        self.clock(now)?;
        let next_count = self
            .appended_records
            .checked_add(1)
            .ok_or(RetentionError::Capacity)?;
        let p = record.receipt.producer_id as usize;
        let channel = self
            .channels
            .iter()
            .find(|c| c.channel.channel_id == record.metadata.channel_id)
            .ok_or(RetentionError::InvalidRecord)?;
        if record.receipt.session_id != self.budget.session
            || record.revision != revision
            || p >= self.last.len()
            || record.receipt.accepted_seq <= self.last[p]
            || record.metadata.schema_id != channel.channel.schema_id
            || record.metadata.schema_version != channel.channel.schema_version
        {
            return Err(RetentionError::InvalidRecord);
        }
        codec::validate_record(record, payload, self.config.max_payload_bytes)?;
        let charge = Self::record_bound(payload.len())?;
        let a = self.active.as_ref().ok_or(RetentionError::Poisoned)?;
        let mut rotated = if record.revision != self.budget.revision {
            Some(RotationReason::Revision)
        } else if a.records >= self.config.max_records {
            Some(RotationReason::Records)
        } else if a.records > 0 && now - a.opened >= self.catalog.config.max_segment_ns {
            Some(RotationReason::Time)
        } else if a
            .upper
            .checked_add(charge)
            .is_none_or(|n| n > self.catalog.config.max_segment_bytes)
        {
            Some(RotationReason::Bytes)
        } else if self
            .writer
            .as_ref()
            .ok_or(RetentionError::Poisoned)?
            .projected_index_bytes(record, payload.len())
            > self.catalog.config.max_index_bytes
        {
            Some(RotationReason::Index)
        } else {
            None
        };
        if rotated.is_some() {
            let budget = budget.unwrap_or_else(|| self.budget.clone());
            self.rotate_to(budget, now)?;
        } else if self
            .room_left
            .is_none_or(|left| left < self.catalog.config.free_needed())
        {
            // Within a batch the clock and the closed files stay the same, so
            // only this batch's own bytes can change the answer.
            self.room(now, false)?;
        }
        let mono = record.metadata.mono_ns;
        let range = |old: Option<(u64, u64)>| {
            Some(old.map_or((mono, mono), |(lo, hi)| (lo.min(mono), hi.max(mono))))
        };
        self.catalog
            .check_protection(range(self.active.as_ref().and_then(|a| a.range)))?;
        let result = self
            .writer
            .as_mut()
            .ok_or(RetentionError::Poisoned)?
            .append(record, payload);
        if matches!(result, Err(StorageError::NeedRotation)) {
            self.rotate(now)?;
            rotated = Some(RotationReason::Index);
            self.catalog.check_protection(range(None))?;
            if let Err(e) = self
                .writer
                .as_mut()
                .ok_or(RetentionError::Poisoned)?
                .append(record, payload)
            {
                self.poisoned = true;
                return Err(e.into());
            }
        } else if let Err(e) = result {
            self.poisoned = true;
            return Err(e.into());
        }
        let a = self.active.as_mut().ok_or(RetentionError::Poisoned)?;
        a.upper = a
            .upper
            .checked_add(charge)
            .ok_or(RetentionError::InvalidRecord)?;
        a.records += 1;
        a.range = range(a.range);
        self.room_left = self.room_left.map(|left| left.saturating_sub(charge));
        if self.first[p] == 0 {
            self.first[p] = record.receipt.accepted_seq;
        }
        if self.unsynced[p] == 0 {
            self.unsynced[p] = record.receipt.accepted_seq;
        }
        self.last[p] = record.receipt.accepted_seq;
        self.dirty = true;
        self.appended_records = next_count;
        Ok(AppendReport {
            segment: a.sequence,
            rotated,
        })
    }
    /// Observe shared counters and flush a bounded checkpoint before a sync.
    /// Control saturation rotates or leaves the old writer/counters intact on capacity.
    pub fn checkpoint(&mut self, now: u64) -> Result<(), RetentionError> {
        self.healthy()?;
        self.clock(now)?;
        if self.budget.loss.is_none() {
            return Ok(());
        }
        let parts = self
            .budget
            .loss_rows()
            .div_ceil(crate::loss::ROWS_PER_REPORT);
        let charge = (parts as u64)
            .checked_mul(crate::loss::CONTROL_CHARGE)
            .ok_or(RetentionError::InvalidConfig)?;
        let active = self.active.as_ref().ok_or(RetentionError::Poisoned)?;
        let fits = active
            .upper
            .checked_add(charge)
            .is_some_and(|v| v <= self.catalog.config.max_segment_bytes)
            && self
                .writer
                .as_ref()
                .ok_or(RetentionError::Poisoned)?
                .projected_loss_index_bytes()
                <= self.catalog.config.max_index_bytes;
        let result = if fits {
            self.writer
                .as_mut()
                .ok_or(RetentionError::Poisoned)?
                .checkpoint()
        } else {
            Err(StorageError::NeedRotation)
        };
        match result {
            Ok(()) => {
                self.active.as_mut().ok_or(RetentionError::Poisoned)?.upper += charge;
                Ok(())
            }
            Err(StorageError::NeedRotation) => {
                if let Some(writer) = self.writer.as_mut() {
                    writer.defer_loss();
                }
                self.rotate(now)
            }
            Err(error) => {
                self.poisoned = true;
                Err(error.into())
            }
        }
    }
    /// Flush the final complete chunk; this is Written, not durable synchronization.
    pub fn flush(&mut self) -> Result<(), RetentionError> {
        self.healthy()?;
        if let Some(writer) = self.writer.as_mut() {
            if let Err(e) = writer.flush_chunk() {
                self.poisoned = true;
                return Err(e.into());
            }
        }
        if let Some(a) = self.active.as_mut() {
            a.visible = a.range;
        }
        Ok(())
    }
    /// Close the open file and publish it. With `later` the store may take the
    /// durable part over; its result comes through [`settle`](Self::settle).
    fn publish(&mut self, now: u64, later: bool) -> Result<(), RetentionError> {
        let Some(writer) = self.writer.take() else {
            return Ok(());
        };
        self.poisoned = true;
        let finished = writer.finish()?;
        let bytes = finished.safe_offset();
        let sink = finished.into_inner();
        let a = self.active.as_ref().ok_or(RetentionError::Poisoned)?;
        if bytes > a.upper || bytes > self.catalog.config.max_segment_bytes {
            return Err(RetentionError::InvalidConfig);
        }
        let kept = if later {
            self.store.publish_later(a.sequence, sink)
        } else {
            Err(sink)
        };
        match kept {
            Ok(()) => self.pending.push_back((a.sequence, bytes)),
            Err(mut sink) => {
                sink.sync_all()?;
                drop(sink);
                self.store.finalize(a.sequence)?;
                self.store.sync_directory()?;
            }
        }
        self.catalog.closed.push(SegmentInfo {
            revision: self.budget.revision,
            sequence: a.sequence,
            bytes,
            opened_ns: a.opened,
            closed_ns: now,
            records: a.records,
            mono_range: a.range,
        });
        self.published_records = self.appended_records;
        self.active = None;
        self.synced();
        self.poisoned = false;
        Ok(())
    }
    /// The open file, if any, was just synced. The log holds nothing unsynced
    /// then, unless a handed-over file is outstanding: the range kept for the
    /// target's file ledger stays, larger than needed but never too small.
    fn synced(&mut self) {
        if self.pending.is_empty() {
            self.dirty = false;
            self.unsynced.fill(0);
        }
    }
    /// Explicit rotation. Capacity rejection preserves the current active writer.
    pub fn rotate(&mut self, now: u64) -> Result<(), RetentionError> {
        self.rotate_to(self.budget.clone(), now)
    }
    fn rotate_to(&mut self, budget: WriterBudget, now: u64) -> Result<(), RetentionError> {
        self.healthy()?;
        self.clock(now)?;
        let next = self.writer.as_ref().map_or(0, |w| w.safe_offset());
        self.settle(|log| too_far_behind(log.pending.iter().map(|(_, bytes)| *bytes), next))?;
        self.room(now, true)?;
        self.publish(now, true)?;
        self.budget = budget;
        if let Err(e) = self.open(now) {
            self.poisoned = true;
            return Err(e);
        }
        Ok(())
    }
    /// Close and publish the last file; retain this catalog for event/pin access.
    pub fn finish(&mut self, now: u64) -> Result<(), RetentionError> {
        self.healthy()?;
        self.clock(now)?;
        self.settle(|_| true)?;
        self.publish(now, false)?;
        self.sealed = true;
        Ok(())
    }
    /// Protect retained history and future records until explicit release/expiry.
    /// Flushes the active chunk first so actual bounds refer to complete file data.
    pub fn protect_event(
        &mut self,
        at: u64,
        expires: u64,
        now: u64,
    ) -> Result<EventReport, RetentionError> {
        self.clock(now)?;
        if !self.sealed {
            self.flush()?;
        }
        self.catalog.add_event(
            at,
            expires,
            self.active.as_ref().and_then(|a| a.visible),
            now,
        )
    }
    /// Current retained record extents; no claim of gap-free event coverage.
    pub fn event_report(&self, id: u64) -> Result<EventReport, RetentionError> {
        self.catalog
            .event_report(id, self.active.as_ref().and_then(|a| a.visible), self.now)
    }
    /// Explicitly release one event's references; overlapping windows remain protected.
    pub fn release_event(&mut self, id: u64) -> Result<(), RetentionError> {
        self.catalog.release_event(id)
    }
    /// Explicit expiry sweep. Other operations never silently expire protection.
    pub fn expire_events(&mut self, now: u64) -> Result<usize, RetentionError> {
        self.clock(now)?;
        Ok(self.catalog.expire_events(now))
    }
    /// Pin a published file for a bounded read; callers release after actual IO ends.
    /// Keep the returned permit until it can be passed to `release_pin`, including
    /// error/cancellation paths. Dropping it does not release catalog protection.
    pub fn pin(
        &mut self,
        seq: u64,
        bytes: u64,
        now: u64,
        deadline: u64,
    ) -> Result<ReadPin, RetentionError> {
        self.clock(now)?;
        self.catalog.pin(seq, bytes, now, deadline)
    }
    /// Freeze the active segment's sequence and complete-chunk OS write boundary.
    /// This is not a durability acknowledgment. Open an independent reader before
    /// allowing publication/deletion; a bare active source requires host protection.
    pub fn active_boundary(&self) -> Option<(u64, u64)> {
        Some((
            self.active.as_ref()?.sequence,
            self.writer.as_ref()?.safe_offset(),
        ))
    }
    /// Pin the current active file at its frozen complete-chunk offset. Protection
    /// follows the sequence through rotation until the actual reader is dropped.
    /// Open a separate descriptor for this exact active file before calling.
    pub fn active_query_source<R: std::io::Read + std::io::Seek>(
        &mut self,
        reader: R,
        bytes: u64,
        now: u64,
        deadline: u64,
    ) -> Result<crate::query::QuerySource<R>, RetentionError> {
        self.clock(now)?;
        let (sequence, safe) = self.active_boundary().ok_or(RetentionError::UnknownToken)?;
        let pin = self.catalog.pin_known(sequence, bytes, now, deadline)?;
        Ok(crate::query::QuerySource::pinned(
            reader,
            sequence,
            self.budget.revision,
            safe,
            super::ReadPermit::new(pin, bytes, deadline),
        ))
    }
    /// Transfer a published file's pin to a synchronous query source. The supplied
    /// reader must be independently opened and refer to this exact catalog file.
    /// Prefix mutation/replacement is forbidden; closing the reader precedes unpin.
    /// A failed construction drops the reader; no read is left in flight.
    pub fn query_source<R: std::io::Read + std::io::Seek>(
        &mut self,
        reader: R,
        seq: u64,
        bytes: u64,
        now: u64,
        deadline: u64,
    ) -> Result<crate::query::QuerySource<R>, RetentionError> {
        let pin = self.pin(seq, bytes, now, deadline)?;
        let segment = self
            .catalog
            .closed
            .iter()
            .find(|s| s.sequence == seq)
            .ok_or(RetentionError::UnknownToken)?;
        Ok(crate::query::QuerySource::pinned(
            reader,
            seq,
            segment.revision,
            segment.bytes,
            super::ReadPermit::new(pin, bytes, deadline),
        ))
    }
    /// Authorize the next read against this pin's remaining bytes and deadline.
    pub fn consume_pin(
        &mut self,
        pin: &ReadPin,
        bytes: u64,
        now: u64,
    ) -> Result<(), RetentionError> {
        self.clock(now)?;
        self.catalog.consume_pin(pin, bytes, now)
    }
    /// End actual read ownership; even expired permits keep files pinned until here.
    /// Call only after all reads using this permit have ended. A lost permit keeps
    /// its pin slot and file protection for this catalog's remaining lifetime.
    pub fn release_pin(&mut self, pin: ReadPin) -> Result<(), RetentionError> {
        self.catalog.release_pin(pin)
    }
    /// Synchronize all accepted files for one control barrier, including active data
    /// and directory metadata. Previously rotated files were synced before publication,
    /// or are waited for: while the store still publishes a file with records of this
    /// barrier, the work comes back with `Busy` to be passed in again.
    /// Pre-IO failures return the original work; IO failure completes Failed.
    pub fn sync_work<'c, 'o>(
        &mut self,
        work: SyncWork<'c, 'o>,
    ) -> Result<(), SyncWorkError<'c, 'o>> {
        let check = if self.poisoned || self.poll_published().is_err() {
            Err(StorageError::Poisoned)
        } else {
            super::writer::check_sync(&self.budget, &work, &self.first, &self.last, &self.base)
        };
        // The barrier's records are Written, so they are in the file open now or
        // in earlier ones. Files opened while it waits do not concern it.
        let open = self.active.as_ref().map_or(self.next, |a| a.sequence);
        let (last, tries) = match self.barrier.take() {
            Some((token, last, tries)) if token == work.token() => (last, tries),
            _ => (open, 0),
        };
        let check = check.and_then(|()| {
            let done = self.files_published(last, tries);
            if matches!(done, Err(StorageError::Busy)) {
                self.barrier = Some((work.token(), last, tries + 1));
            }
            done
        });
        if let Err(error) = check {
            return Err(SyncWorkError {
                error,
                work: Some(work),
            });
        }
        let result = self.synchronize_through(last);
        work.complete(if result.is_ok() {
            SyncResult::Synced
        } else {
            SyncResult::Failed
        });
        result.map_err(|error| SyncWorkError { error, work: None })
    }
    /// Whether every handed-over file up to `last` is published: `Busy` for the
    /// first calls that find one outstanding, then wait for it.
    fn files_published(&mut self, last: u64, tries: u32) -> Result<(), StorageError> {
        let concerns = |log: &Self| log.pending.front().is_some_and(|(n, _)| *n <= last);
        if concerns(self) && tries < BARRIER_TRIES {
            return Err(StorageError::Busy);
        }
        self.settle(concerns).map_err(|_| StorageError::Poisoned)
    }
    /// What became of `file`, whoever took its result.
    pub(crate) fn fate(&self, file: u64) -> Fate {
        if self.unpublished.contains(&file) {
            Fate::Lost
        } else if self.pending.iter().any(|(pending, _)| *pending == file) {
            Fate::Open
        } else if self.active.as_ref().is_some_and(|a| a.sequence == file) {
            // A poisoned log synchronizes nothing more.
            if self.poisoned {
                Fate::Lost
            } else {
                Fate::Open
            }
        } else {
            Fate::Durable
        }
    }
    /// Every appended record is durable.
    pub(crate) fn is_synchronized(&self) -> bool {
        !self.dirty
    }
    /// The last record of `producer` that was appended, 0 for none.
    pub(crate) fn appended_through(&self, producer: usize) -> u64 {
        self.last.get(producer).copied().unwrap_or(0)
    }
    /// Begin to synchronize every record appended so far.
    pub(crate) fn barrier(&self) -> Barrier {
        Barrier {
            last: self.active.as_ref().map_or(self.next, |a| a.sequence),
            tries: 0,
        }
    }
    /// Carry `barrier` out. `Busy` while a file with its records is still being
    /// published: call again. Any other failure is for good.
    pub(crate) fn synchronize(&mut self, barrier: &mut Barrier) -> Result<(), StorageError> {
        if self.poisoned || self.poll_published().is_err() {
            return Err(StorageError::Poisoned);
        }
        let done = self.files_published(barrier.last, barrier.tries);
        if matches!(done, Err(StorageError::Busy)) {
            barrier.tries += 1;
        }
        done?;
        self.synchronize_through(barrier.last)
    }
    /// Synchronize the records up to file `last`, and their file names. Every
    /// file before the open one must be published. Fails for good.
    fn synchronize_through(&mut self, last: u64) -> Result<(), StorageError> {
        let open = self.active.as_ref().map_or(self.next, |a| a.sequence);
        let result = if last < open {
            // Its last file was published, with the directory, meanwhile.
            Ok(())
        } else {
            self.writer
                .as_mut()
                .map_or(Ok(()), |w| w.synchronize())
                .and_then(|()| self.store.sync_directory().map_err(StorageError::Io))
        };
        if result.is_err() {
            self.poisoned = true;
        }
        if result.is_ok() && last == open {
            self.synced();
            if let Some(a) = self.active.as_mut() {
                a.visible = a.range;
            }
        }
        result
    }
    /// A batch of `append_next` calls begins; the free space is read again.
    /// Returns its place for [`published_since`](Self::published_since).
    pub(crate) fn begin_batch(&mut self) -> u64 {
        self.room_left = None;
        self.appended_records
    }
    /// Append one record of a batch, under the revision it carries.
    pub(crate) fn append_next(
        &mut self,
        record: CapturedRecord,
        payload: &[u8],
        now: u64,
    ) -> Result<AppendReport, RetentionError> {
        // The open file's revision needs no budget of its own.
        let budget = (record.revision != self.budget.revision).then(|| WriterBudget {
            revision: record.revision,
            ..self.budget.clone()
        });
        self.append_inner(budget, record, payload, now)
    }
    /// How many records of the batch that began at `start` are in files closed
    /// since: they stay whatever happens to the open one.
    pub(crate) fn published_since(&self, start: u64) -> usize {
        self.published_records.saturating_sub(start) as usize
    }
    /// Write a finite target batch across rotations, flush, then report Written.
    /// The free space is read once per batch and file, and again when the batch's
    /// own bytes could have used up the room; other writers of the same disk are
    /// seen by the next reading.
    /// Prefix/error meanings match SegmentWriter::write_batch; never append the
    /// accepted prefix again, and retry only reports after successful final flush.
    pub fn write_batch(
        &mut self,
        deliveries: &[&Delivery<'_>],
        now: u64,
    ) -> Result<(), RetentionBatchError> {
        let mut progress = RetentionBatchError {
            error: RetentionError::InvalidRecord,
            appended: 0,
            written: 0,
            reported: 0,
        };
        let start = self.begin_batch();
        for delivery in deliveries {
            let result = if !delivery.belongs_to(&self.budget) {
                Err(RetentionError::InvalidRecord)
            } else {
                self.append_next(delivery.record(), delivery.payload(), now)
            };
            if let Err(error) = result {
                progress.error = error;
                progress.written = self.published_since(start).min(progress.appended);
                // Preserve the primary append failure even if a completion report
                // is Busy. The caller can retry only the unreported prefix.
                let _ = Self::report_prefix(deliveries, &mut progress);
                return Err(progress);
            }
            progress.appended += 1;
        }
        if deliveries.is_empty() {
            return Ok(());
        }
        if let Err(error) = self.flush() {
            progress.error = error;
            progress.written = self.published_since(start).min(progress.appended);
            let _ = Self::report_prefix(deliveries, &mut progress);
            return Err(progress);
        }
        progress.written = deliveries.len();
        if let Err(error) = Self::report_prefix(deliveries, &mut progress) {
            progress.error = RetentionError::Storage(error);
            return Err(progress);
        }
        Ok(())
    }
    fn report_prefix(
        deliveries: &[&Delivery<'_>],
        progress: &mut RetentionBatchError,
    ) -> Result<(), StorageError> {
        let now = std::time::Instant::now();
        for delivery in &deliveries[progress.reported..progress.written] {
            super::writer::report_written(delivery, now)?;
            progress.reported += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `settle` asks only while a file is outstanding, so one file of any size
    /// can be.
    #[test]
    fn four_files_or_64_mib_wait_for_the_disk() {
        const MIB: u64 = 1 << 20;
        let behind = |pending: &[u64], next| too_far_behind(pending.iter().copied(), next);
        assert!(!behind(&[1; 3], 1));
        assert!(behind(&[1; 4], 1));
        assert!(!behind(&[32 * MIB], 32 * MIB));
        assert!(behind(&[32 * MIB], 32 * MIB + 1));
        assert!(behind(&[20 * MIB; 3], 5 * MIB));
    }

    /// A store that publishes what it is told to, and notes who waited.
    #[derive(Default)]
    struct Told {
        results: std::collections::VecDeque<bool>,
        asked: usize,
        files: u64,
    }
    struct Bytes(io::Cursor<Vec<u8>>);
    impl io::Write for Bytes {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl io::Seek for Bytes {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.0.seek(to)
        }
    }
    impl super::super::SyncSink for Bytes {
        fn sync_all(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl SegmentStore for Told {
        type Sink = Bytes;
        fn directory_sync_supported(&self) -> bool {
            true
        }
        fn available_bytes(&mut self) -> io::Result<u64> {
            Ok(u64::MAX)
        }
        fn create(&mut self, _: u64) -> io::Result<Bytes> {
            self.files += 1;
            Ok(Bytes(io::Cursor::new(Vec::new())))
        }
        fn finalize(&mut self, _: u64) -> io::Result<()> {
            Ok(())
        }
        fn sync_directory(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn remove(&mut self, _: u64) -> io::Result<()> {
            Ok(())
        }
        fn publish_later(&mut self, _: u64, _: Bytes) -> Result<(), Bytes> {
            Ok(())
        }
        fn published(&mut self, wait: bool) -> Option<io::Result<()>> {
            self.asked += 1;
            // Only a caller that waits gets a result.
            if !wait {
                return None;
            }
            let good = self.results.pop_front()?;
            Some(good.then_some(()).ok_or_else(|| io::Error::other("told")))
        }
    }

    /// Of three files handed over the second fails. Whoever waits for them is
    /// told at once; the third stays outstanding until all are waited for.
    #[test]
    #[allow(clippy::unwrap_used)]
    fn a_failed_publication_is_answered_without_waiting_for_the_next() {
        let channel = StorageChannel {
            channel: crate::capture::ChannelConfig::new(1, 7, 1),
            topic: "t".into(),
            payload_encoding: "raw".into(),
            schema: None,
        };
        let config = WriterConfig {
            max_loss_reports: 0,
            max_payload_bytes: 64,
            write_buffer_bytes: 0,
            chunk_target_bytes: 1024,
            max_records: 16,
            max_chunks: 16,
            max_metadata_bytes: 64,
        };
        let retention = RetentionConfig {
            mode: super::super::RetentionMode::Continuous,
            disk_bytes: 1 << 30,
            disk_reserve_bytes: 0,
            max_age_ns: u64::MAX,
            max_segment_bytes: 1 << 20,
            max_segment_ns: u64::MAX,
            max_segments: 16,
            max_index_bytes: 1 << 20,
            max_events: 0,
            protected_bytes: 0,
            pre_ns: 0,
            post_ns: 0,
            max_pins: 0,
            max_pin_bytes: 0,
            max_pin_ns: 0,
        };
        let budget = WriterBudget::unrouted(1, 1, 1, 1, 1 << 24, None).unwrap();
        let store = Told {
            results: [true, false, true].into(),
            ..Told::default()
        };
        let mut log = SegmentLog::new(budget, config, vec![channel], retention, store, 0).unwrap();
        for _ in 0..3 {
            log.rotate(0).unwrap();
        }
        assert_eq!(log.pending.len(), 3);
        log.store.asked = 0;
        // As a barrier of either write path waits for its files.
        let answer = log.files_published(2, BARRIER_TRIES);
        assert!(matches!(answer, Err(StorageError::Poisoned)));
        assert_eq!(log.store.asked, 2, "went on after the failure");
        let fates = [0, 1, 2, 3].map(|file| log.fate(file));
        assert_eq!(fates, [Fate::Durable, Fate::Lost, Fate::Open, Fate::Lost]);
        // The direct path then asks for the rest.
        log.wait_published().unwrap();
        assert_eq!((log.store.asked, log.fate(2)), (3, Fate::Durable));
    }
}
