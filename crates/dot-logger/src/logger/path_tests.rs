//! What the file logger does when its disk stalls or fails, seen through the
//! facade: admission, `health()`, the shutdown report, the loss counters and
//! the stored files. Nothing here reads the completion ledger, the dispatcher
//! or the output queues, so another write path behind the facade can be held to
//! the same tests.
//!
//! The disk is stalled or failed at the output file (`deleter::DiskHooks`).
//! Every logger keeps one file output with continuous retention, whose files
//! are written, synchronized and published on the file thread.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::deleter::DiskHooks;
use super::tests::{Temp, stored};
use super::{
    Budget, Channel, ConfigError, FacadeReport, Failure, HealthState, Level, LogError, Logged,
    Logger, LoggerBuilder, PendingShutdown, Retention, Shutdown, Writer, WriterQuota,
};
use crate::capture::CaptureCore;
use crate::completion::ProducerRange;
use crate::loss::{Cause, Scope};
use crate::storage::LossReader;

const MIB: usize = 1024 * 1024;
/// A shutdown deadline, or a sync period, that a test never reaches.
const LONG: Duration = Duration::from_secs(60);
/// Bound for waiting on a condition; only a failure reaches it.
const BOUND: Duration = Duration::from_secs(30);

fn builder(temp: &Temp, sync_every: Duration, retention_mib: usize) -> LoggerBuilder {
    Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(sync_every)
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::continuous((retention_mib * MIB) as u64))
        .channel::<[u8]>("blob")
}

/// A started logger with one writer, `w`, of the given quota.
fn single(
    temp: &Temp,
    sync_every: Duration,
    retention_mib: usize,
    quota: WriterQuota,
) -> (Logger, Writer, Channel<[u8]>) {
    let logger = builder(temp, sync_every, retention_mib)
        .writer_with("w", quota)
        .start()
        .unwrap();
    let writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    (logger, writer, blob)
}

/// The logger's disk. Dropping it releases both holds, so a failed assertion
/// leaves no thread stuck.
struct Disk(Arc<DiskHooks>);
impl Disk {
    fn of(logger: &Logger) -> Self {
        Self(Arc::clone(&logger.shared.disk))
    }
    fn release(&self) {
        self.0.hold_writes.store(false, Ordering::Release);
        self.0.hold_syncs.store(false, Ordering::Release);
    }
}
impl Drop for Disk {
    fn drop(&mut self) {
        self.release();
    }
}

fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !ready() {
        assert!(begun.elapsed() < BOUND, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Log records `from..to`, each `size` bytes led by its number, waiting for
/// room. Admission must stay open.
fn log(writer: &mut Writer, blob: Channel<[u8]>, from: u32, to: u32, size: usize) {
    let mut payload = vec![0u8; size];
    for number in from..to {
        payload[..4].copy_from_slice(&number.to_le_bytes());
        until("room for a record", || {
            match writer.try_log(blob, &payload[..]) {
                Ok(Logged::Accepted(_)) => true,
                Err(LogError::Capacity) => false,
                other => panic!("record {number}: {other:?}"),
            }
        });
    }
}

/// Numbers of the records in the published files, in order.
fn published(temp: &Temp) -> Vec<u32> {
    let mut records = Vec::new();
    stored(&temp.0, &mut records);
    let mut numbers: Vec<u32> = records
        .iter()
        .map(|(data, _)| u32::from_le_bytes(data[..4].try_into().unwrap()))
        .collect();
    numbers.sort_unstable();
    numbers
}

fn files(directory: &std::path::Path, extension: &str) -> usize {
    std::fs::read_dir(directory)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == extension)
        })
        .count()
}

/// Every nonzero count of records the output did not keep, summed by scope and
/// cause. Rejected submissions are not part of it.
fn output_losses(core: &CaptureCore) -> Vec<(Scope, Cause, u64)> {
    let counters = core.loss_tracking().unwrap();
    let mut sums = std::collections::BTreeMap::new();
    for row in (0..counters.len()).map(|i| counters.get(i).unwrap()) {
        let output = matches!(
            row.scope,
            Scope::OutputFailed | Scope::OutputDropped | Scope::OutputUnknown
        );
        if output && row.count > 0 {
            *sums.entry((row.scope, row.cause)).or_insert(0) += row.count;
        }
    }
    sums.into_iter()
        .map(|((scope, cause), count)| (scope, cause, count))
        .collect()
}

/// Output losses of `cause` that the loss reports in the published files hold.
/// The counts are cumulative: the largest value of each row is the last one.
fn file_losses(directory: &std::path::Path, cause: Cause) -> u64 {
    let mut rows = std::collections::BTreeMap::new();
    let mut reports = 0;
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "mcap") {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        for report in LossReader::new(&bytes, 64 * 1024, 1).unwrap() {
            reports += 1;
            for row in report.unwrap().counts {
                if row.scope == Scope::OutputFailed && row.cause == cause {
                    let count = rows.entry((row.producer, row.channel)).or_insert(0);
                    *count = row.count.max(*count);
                }
            }
        }
    }
    assert!(reports > 0, "no loss report in {directory:?}");
    rows.values().sum()
}

fn range(last: u64) -> Vec<ProducerRange> {
    vec![ProducerRange {
        producer_id: 0,
        first: 1,
        last,
    }]
}

fn incomplete(shutdown: Shutdown) -> (FacadeReport, PendingShutdown) {
    match shutdown {
        Shutdown::Incomplete { report, pending } => (report, pending),
        other => panic!("not Incomplete: {other:?}"),
    }
}

fn closed(shutdown: Shutdown) -> FacadeReport {
    match shutdown {
        Shutdown::Closed(report) => report,
        other => panic!("not Closed: {other:?}"),
    }
}

/// (accepted, complete, failed, pending) of the required output.
fn counts(report: &FacadeReport) -> (u64, u64, u64, u64) {
    let r = report.core.required;
    assert_eq!(r.assigned, r.records, "{report:?}");
    assert_eq!((r.dropped, r.unknown), (0, 0), "{report:?}");
    (r.records, r.complete, r.failed, r.pending)
}

/// A write that does not return: the shutdown answers at its deadline with
/// everything unfinished, and finishes the files once the disk is back.
#[test]
#[cfg_attr(miri, ignore)]
fn a_stalled_write_leaves_the_shutdown_incomplete_until_the_disk_returns() {
    const DEADLINE: Duration = Duration::from_millis(200);
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(&temp, LONG, 64, WriterQuota::small(64, 64));
    let directory = logger.directories()[0].clone();
    let disk = Disk::of(&logger);
    disk.0.hold_writes.store(true, Ordering::Release);
    log(&mut writer, blob, 0, 40, 8);
    drop(writer);

    let begun = Instant::now();
    // Past the deadline by the report grace it would be `Unresponsive`.
    let (report, pending) = incomplete(logger.shutdown(DEADLINE).unwrap());
    assert!(begun.elapsed() >= DEADLINE, "{:?}", begun.elapsed());
    assert_eq!(counts(&report), (40, 0, 0, 40));
    assert!(report.core.deadline_elapsed && !report.is_success());
    assert!(!report.io_failed && !report.worker_failed);
    assert_eq!((report.files_closed_at, report.files_late), (None, None));
    assert_eq!(report.unconfirmed, range(40));
    until("the write stalls", || disk.0.held.load(Ordering::Acquire));
    assert_eq!(files(&directory, "mcap"), 0);

    disk.release();
    let last = closed(pending.wait(BOUND).unwrap());
    assert_eq!(counts(&last), (40, 40, 0, 0));
    assert!(last.core.deadline_elapsed && !last.is_success());
    // The deadline also ended the shutdown's synchronization: what was written
    // late stays unconfirmed, although the published file was synchronized.
    assert!(last.core.sync_failed && !last.io_failed, "{last:?}");
    assert_eq!(last.unconfirmed, range(40));
    assert_eq!(last.files_late, Some(true));
    assert_eq!(published(&temp), (0..40).collect::<Vec<_>>());
    assert_eq!(files(&directory, "active"), 0);
}

/// The last synchronization does not return: the records already count as
/// complete at the deadline, and the file is not published yet.
#[test]
#[cfg_attr(miri, ignore)]
fn a_stalled_final_sync_reports_the_records_written_and_no_published_file() {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(&temp, LONG, 64, WriterQuota::small(64, 64));
    let directory = logger.directories()[0].clone();
    let disk = Disk::of(&logger);
    disk.0.hold_syncs.store(true, Ordering::Release);
    log(&mut writer, blob, 0, 40, 8);
    drop(writer);

    // The deadline comes when the sync has stalled, not by the clock.
    let shared = Arc::clone(&logger.shared);
    let expire = std::thread::spawn(move || {
        until("the sync stalls", || {
            shared.disk.held.load(Ordering::Acquire)
        });
        *shared.expire_at.lock().unwrap() = Some(Instant::now());
    });
    let first = logger.shutdown(LONG).unwrap();
    expire.join().unwrap();
    let (report, pending) = incomplete(first);
    assert_eq!(counts(&report), (40, 40, 0, 0));
    assert_eq!(report.core.sync_in_flight, 1, "{report:?}");
    assert!(report.core.deadline_elapsed && !report.is_success());
    assert_eq!((report.files_closed_at, report.files_late), (None, None));
    assert_eq!(report.unconfirmed, range(40));
    assert_eq!(files(&directory, "mcap"), 0);

    disk.release();
    let last = closed(pending.wait(BOUND).unwrap());
    assert_eq!(counts(&last), (40, 40, 0, 0));
    assert!(last.core.sync_failed && !last.is_success(), "{last:?}");
    assert_eq!(published(&temp), (0..40).collect::<Vec<_>>());
}

/// Records of the replaced configuration wait on a stalled disk: the change is
/// posted, the next one is `Busy` until they are written.
#[test]
#[cfg_attr(miri, ignore)]
fn a_stalled_disk_keeps_the_second_configuration_change_busy() {
    let temp = Temp::new();
    // `set_channel` waits `drop_deadline` for the previous change.
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(LONG)
                .drop_deadline(Duration::from_millis(500))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let disk = Disk::of(&logger);
    disk.0.hold_writes.store(true, Ordering::Release);
    log(&mut writer, blob, 0, 5, 8);

    assert_eq!(logger.set_channel(blob, Level::Debug, 1), Ok(2));
    // The writer applied it: only its records on the disk hold the next one.
    assert_eq!(writer.refresh(), 2);
    log(&mut writer, blob, 5, 10, 8);
    assert_eq!(
        logger.set_channel(blob, Level::Info, 1),
        Err(ConfigError::Busy)
    );
    assert_eq!(writer.refresh(), 2, "a Busy change was not posted");

    disk.release();
    let mut answer = Err(ConfigError::Busy);
    until("the second change is accepted", || {
        answer = logger.set_channel(blob, Level::Info, 1);
        answer != Err(ConfigError::Busy)
    });
    assert_eq!(answer, Ok(3));
    assert_eq!(writer.refresh(), 3);
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());
    assert!(report.is_success(), "{report:?}");
    assert_eq!(published(&temp), (0..10).collect::<Vec<_>>());
}

/// A full retention refuses records in the middle of the stream: those before
/// stay, the rest fail as `Adapter`, their slots come back, and the loss report
/// in the file holds the same number.
#[test]
#[cfg_attr(miri, ignore)]
fn a_refused_batch_tail_fails_as_adapter_and_returns_its_slots() {
    const SIZE: usize = 64 * 1024;
    const ALL: u32 = 192;
    let temp = Temp::new();
    // The smallest valid retention: one file, about 8 MiB.
    let (logger, mut writer, blob) = single(&temp, LONG, 8, WriterQuota::small(16, SIZE));
    let directory = logger.directories()[0].clone();
    let core = writer.core();
    // Far more records than slots: each refused one returns its slot.
    log(&mut writer, blob, 0, ALL, SIZE);
    drop(writer);
    let shared = Arc::clone(&logger.shared);
    let report = closed(logger.shutdown(LONG).unwrap());

    let (accepted, complete, failed, pending) = counts(&report);
    assert_eq!((accepted, pending), (u64::from(ALL), 0));
    assert_eq!(complete + failed, accepted);
    assert!(complete > 0 && failed > 0, "{report:?}");
    // The stored records are exactly the first `complete` ones.
    assert_eq!(published(&temp), (0..complete as u32).collect::<Vec<_>>());
    let health = shared.health(0, Duration::from_secs(1));
    assert_eq!(health.outputs[0].failed_records, failed);
    assert!(!health.outputs[0].failed);
    assert_eq!(
        output_losses(&core),
        [(Scope::OutputFailed, Cause::Adapter, failed)]
    );
    assert_eq!(file_losses(&directory, Cause::Adapter), failed);
    assert!(!report.io_failed && !report.is_success(), "{report:?}");
    assert!(!report.core.sync_failed, "{report:?}");
    assert_eq!(report.unconfirmed, range(u64::from(ALL)));
}

/// A write error part way through: the published file keeps its records, the
/// rest fail as `Io`, and admission stays open for records that will fail too.
#[test]
#[cfg_attr(miri, ignore)]
fn a_write_error_fails_the_rest_as_io_and_leaves_admission_open() {
    const SIZE: usize = 64 * 1024;
    const ALL: u32 = 192;
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(&temp, LONG, 64, WriterQuota::small(16, SIZE));
    let directory = logger.directories()[0].clone();
    let disk = Disk::of(&logger);
    // The first file is sound; every write to a later one fails.
    disk.0.sound_files.store(1, Ordering::Release);
    disk.0.fail_writes.store(true, Ordering::Release);
    let core = writer.core();
    log(&mut writer, blob, 0, ALL, SIZE);
    until("the output fails", || logger.health().outputs[0].failed);
    assert_eq!(
        logger.health().state,
        HealthState::Failed(Failure::IoPoisoned)
    );
    // Not `Closing`: `log` panics on any answer but Accepted and Capacity.
    log(&mut writer, blob, ALL, ALL + 32, SIZE);
    drop(writer);
    let shared = Arc::clone(&logger.shared);
    let report = closed(logger.shutdown(LONG).unwrap());

    let (accepted, complete, failed, pending) = counts(&report);
    assert_eq!((accepted, pending), (u64::from(ALL + 32), 0));
    assert_eq!(complete + failed, accepted);
    assert!(complete > 0 && failed > 32, "{report:?}");
    assert_eq!(published(&temp), (0..complete as u32).collect::<Vec<_>>());
    let health = shared.health(0, Duration::from_secs(1));
    assert_eq!(health.outputs[0].failed_records, failed);
    assert_eq!(
        output_losses(&core),
        [(Scope::OutputFailed, Cause::Io, failed)]
    );
    // The only file that could carry a loss report was closed before the
    // error, and the failed output writes no other.
    assert_eq!(file_losses(&directory, Cause::Io), 0);
    assert_eq!(files(&directory, "active"), 1);
    assert!(report.io_failed && !report.worker_failed, "{report:?}");
    assert!(report.core.sync_failed, "{report:?}");
    assert_eq!(report.unconfirmed, range(accepted));
}

/// The synchronization fails: the records stay `complete`, the counters hold
/// them as `Sync`, and nothing is published.
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_final_sync_counts_the_written_records_as_sync_losses() {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(&temp, LONG, 64, WriterQuota::small(64, 64));
    let directory = logger.directories()[0].clone();
    let disk = Disk::of(&logger);
    disk.0.fail_syncs.store(true, Ordering::Release);
    let core = writer.core();
    log(&mut writer, blob, 0, 40, 8);
    drop(writer);
    let shared = Arc::clone(&logger.shared);
    let report = closed(logger.shutdown(LONG).unwrap());

    assert_eq!(counts(&report), (40, 40, 0, 0));
    assert_eq!(
        output_losses(&core),
        [(Scope::OutputFailed, Cause::Sync, 40)]
    );
    assert!(report.core.sync_failed && report.io_failed, "{report:?}");
    assert!(!report.is_success() && !report.worker_failed);
    assert_eq!(report.unconfirmed, range(40));
    let health = shared.health(0, Duration::from_secs(1));
    assert_eq!(health.state, HealthState::Failed(Failure::IoPoisoned));
    assert_eq!(health.outputs[0].failed_records, 0);
    assert_eq!(files(&directory, "mcap"), 0);
    assert_eq!(files(&directory, "active"), 1);
}

/// Records synchronized before the failure are not counted as `Sync` losses.
/// `unconfirmed` still starts at the first record: it is the whole session up
/// to the close, not what follows the last good synchronization.
#[test]
#[cfg_attr(miri, ignore)]
fn a_later_failed_sync_counts_only_the_records_since_the_last_good_one() {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(
        &temp,
        Duration::from_millis(50),
        64,
        WriterQuota::small(64, 64),
    );
    let disk = Disk::of(&logger);
    let core = writer.core();
    log(&mut writer, blob, 0, 10, 8);
    // The second synchronization from here was requested after these records
    // were accepted, so it covers them.
    let seen = disk.0.syncs.load(Ordering::Acquire);
    until("two more syncs", || {
        disk.0.syncs.load(Ordering::Acquire) >= seen + 2
    });
    // The next one stalls, so the second one has ended.
    disk.0.hold_syncs.store(true, Ordering::Release);
    until("a sync stalls", || disk.0.held.load(Ordering::Acquire));
    log(&mut writer, blob, 10, 17, 8);
    // The stalled one succeeds; the one after it covers the new records.
    disk.0.fail_syncs.store(true, Ordering::Release);
    disk.release();
    until("the sync fails", || logger.health().outputs[0].failed);
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());

    assert_eq!(counts(&report), (17, 17, 0, 0));
    assert_eq!(
        output_losses(&core),
        [(Scope::OutputFailed, Cause::Sync, 7)]
    );
    assert!(report.core.sync_failed && report.io_failed, "{report:?}");
    assert_eq!(report.unconfirmed, range(17));
}

/// Today's undercount: a `Sync` loss is counted from the completion ledger,
/// which remembers per writer only as many records as twice the largest
/// writer's slots. Older records were never synchronized either, yet are not
/// counted; only `unconfirmed` covers them.
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_sync_counts_no_more_records_than_twice_the_slots() {
    const SLOTS: usize = 8;
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(&temp, LONG, 64, WriterQuota::small(SLOTS, 64));
    let disk = Disk::of(&logger);
    disk.0.fail_syncs.store(true, Ordering::Release);
    let core = writer.core();
    log(&mut writer, blob, 0, 100, 8);
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());

    assert_eq!(counts(&report), (100, 100, 0, 0));
    assert_eq!(
        output_losses(&core),
        [(Scope::OutputFailed, Cause::Sync, 2 * SLOTS as u64)]
    );
    assert_eq!(report.unconfirmed, range(100));
}

/// Log until `expected` records are accepted and no more follow, and return how
/// many were. Only for a stalled disk, where room never comes back once the
/// worker has moved everything it can; the quiet time gives it those turns.
fn fill(writer: &mut Writer, channel: Channel<[u8]>, expected: u32) -> u32 {
    let mut accepted = 0;
    let mut last = Instant::now();
    loop {
        match writer.try_log(channel, &[0u8; 8][..]) {
            Ok(Logged::Accepted(_)) => {
                accepted += 1;
                last = Instant::now();
                assert!(accepted <= 10_000, "admission never saturated");
                continue;
            }
            Err(LogError::Capacity) => {}
            other => panic!("after {accepted} records: {other:?}"),
        }
        let quiet = last.elapsed();
        // The long wait ends a failing run with the number reached.
        if quiet > Duration::from_secs(5)
            || (accepted >= expected && quiet > Duration::from_millis(100))
        {
            return accepted;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Stalled disk, one writer of `S` slots with `I` reserved: `2S - I` Normal
/// records are accepted, then exactly `I` Important ones.
#[test]
#[cfg_attr(miri, ignore)]
fn a_stalled_disk_admits_twice_the_slots_and_keeps_the_important_reserve() {
    const SLOTS: u32 = 16;
    for reserve in [0, 4] {
        let temp = Temp::new();
        let quota = WriterQuota::small(SLOTS as usize, 64).important(reserve as usize);
        let (logger, mut writer, blob) = single(&temp, LONG, 64, quota);
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        let normal = fill(&mut writer, blob, 2 * SLOTS - reserve);
        assert_eq!(normal, 2 * SLOTS - reserve, "reserve {reserve}");
        let important = fill(&mut writer, blob.important(), reserve);
        assert_eq!(important, reserve);
        drop(writer);
        disk.release();
        let report = closed(logger.shutdown(LONG).unwrap());
        assert!(report.is_success(), "{report:?}");
        let all = u64::from(2 * SLOTS);
        assert_eq!(counts(&report), (all, all, 0, 0));
    }
}

/// Stalled disk, two writers of different sizes: they share one copy budget,
/// the sum of their slots, on top of each one's own slots, and each is also
/// held to twice the slots of the largest. So what one writer gets depends on
/// who filled first.
#[test]
#[cfg_attr(miri, ignore)]
fn writers_of_different_sizes_share_the_room_of_a_stalled_disk() {
    // (slots, reserve)
    const SMALL: (u32, u32) = (8, 2);
    const LARGE: (u32, u32) = (32, 4);
    // (writers in fill order, (Normal, Important) accepted by each)
    let cases = [
        // The small one also takes the whole copy budget: 8 + 40.
        (["small", "large"], [(46, 2), (28, 4)]),
        // The large one stops at 64, having filled the copy budget with 40 of
        // them: the small one gets its own 8 only, 72 in all rather than 80.
        (["large", "small"], [(60, 4), (6, 2)]),
    ];
    for (order, expected) in cases {
        let temp = Temp::new();
        let quota = |(slots, reserve): (u32, u32)| {
            WriterQuota::small(slots as usize, 64).important(reserve as usize)
        };
        let logger = builder(&temp, LONG, 64)
            .writer_with("small", quota(SMALL))
            .writer_with("large", quota(LARGE))
            .start()
            .unwrap();
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let mut writers = order.map(|name| logger.take_writer(name).unwrap());
        let got: Vec<(u32, u32)> = writers
            .iter_mut()
            .zip(expected)
            .map(|(writer, (normal, important))| {
                let normal = fill(writer, blob, normal);
                (normal, fill(writer, blob.important(), important))
            })
            .collect();
        assert_eq!(got, expected, "{order:?}");
        drop(writers);
        disk.release();
        let report = closed(logger.shutdown(LONG).unwrap());
        assert!(report.is_success(), "{report:?}");
    }
}

/// Bytes that depend on the write path: following records by number with twice
/// the ring, against the ledger with copies and queues. A user's quota never
/// costs more on the new path, whatever its size (ADR-020 decision 5).
#[test]
fn numbers_and_twice_the_ring_need_no_more_memory_than_the_ledger() {
    use crate::capture::CaptureOwner;
    use crate::completion::Registry;
    use crate::routing::Router;
    for bytes in [1, 16, 64, 256, 4096] {
        for writers in [1, 4, 32] {
            for slots in [1, 8, 64, 1250] {
                let quotas = vec![Some(WriterQuota::small(slots, bytes)); writers];
                let channel = crate::storage::StorageChannel {
                    channel: crate::capture::ChannelConfig::new(1, 7, 1),
                    topic: "blob".into(),
                    payload_encoding: "opaque".into(),
                    schema: None,
                };
                let derived = super::budget::derive(
                    &Budget::new()
                        .memory_bytes(usize::MAX / 4)
                        .sync_every(LONG)
                        .drop_deadline(LONG),
                    &quotas,
                    &[channel],
                    &[super::output::Selection::files(vec![1])],
                    &[Retention::continuous(64 * MIB as u64)],
                    super::budget::Extra::default(),
                )
                .unwrap();
                let window = derived.completion.window_records;
                let feedback = Some(derived.completion.feedback_events);
                let ring = |factor: usize| {
                    let quota = WriterQuota::small(slots * factor, bytes);
                    writers * CaptureOwner::input_entry_bytes(&quota.producer()).unwrap()
                };
                let ledger = Registry::required(writers, window, 1, &derived.routing).unwrap()
                    + Router::required(writers, &derived.routing, feedback).unwrap()
                    + ring(1);
                let numbers = crate::progress::Progress::required(writers).unwrap() + ring(2);
                assert!(
                    numbers <= ledger,
                    "{bytes} B, {writers} writers, {slots} slots: {numbers} > {ledger}"
                );
                println!("{bytes} {writers} {slots} {ledger} {numbers}");
            }
        }
    }
}
