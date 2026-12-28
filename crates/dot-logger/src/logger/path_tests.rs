//! What the file logger does when its disk stalls or fails, seen through the
//! facade: admission, `health()`, the shutdown report, the loss counters and
//! the stored files. Nothing here reads the completion ledger, the dispatcher
//! or the output queues: every test runs on both write paths behind the facade,
//! the one through copies and a ledger and the one straight from the rings
//! (`direct`, ADR-020), and says where they differ.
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
    Budget, Channel, ConfigError, EventError, EventWindow, FacadeReport, Failure, HealthState,
    Level, LogError, Logged, Logger, LoggerBuilder, PendingShutdown, Retention, Shutdown,
    WritePath, Writer, WriterQuota,
};
use crate::capture::{CaptureCore, CaptureError, Importance};
use crate::completion::ProducerRange;
use crate::loss::{Cause, Scope};
use crate::pool::RawRecordOutcome;
use crate::storage::LossReader;

/// Run each test on both write paths.
macro_rules! on_both_paths {
    ($($test:ident)*) => {
        mod ledger {
            $(#[test]
            #[cfg_attr(miri, ignore)]
            fn $test() {
                super::$test(false);
            })*
        }
        mod direct {
            $(#[test]
            #[cfg_attr(miri, ignore)]
            fn $test() {
                super::$test(true);
            })*
        }
    };
}
on_both_paths! {
    a_stalled_write_leaves_the_shutdown_incomplete_until_the_disk_returns
    a_stalled_final_sync_reports_the_records_written_and_no_published_file
    a_stalled_disk_keeps_the_second_configuration_change_busy
    a_refused_batch_tail_fails_as_adapter_and_returns_its_slots
    a_write_error_fails_the_rest_as_io_and_leaves_admission_open
    a_failed_final_sync_counts_the_written_records_as_sync_losses
    a_later_failed_sync_counts_only_the_records_since_the_last_good_one
    a_failed_sync_counts_records_older_than_the_ledger_remembers
    the_exact_budget_runs_and_one_byte_less_does_not
    both_paths_store_what_each_writer_logged
    a_last_file_that_cannot_be_published_names_its_records
    a_stalled_disk_admits_twice_the_slots_and_keeps_the_important_reserve
    writers_of_different_sizes_on_a_stalled_disk
    a_stalled_disk_admits_each_raw_slot_once_beside_the_small_ones
    a_loan_dropped_while_the_disk_stalls_can_be_taken_again
    refused_and_failed_raw_records_return_their_slots
    half_of_the_raw_slots_make_a_batch_due
    a_loan_held_at_the_shutdown_keeps_it_incomplete
    small_and_raw_records_are_stored_in_their_order
    an_unanswered_event_request_ends_with_the_file_thread
}

const MIB: usize = 1024 * 1024;
/// A shutdown deadline, or a sync period, that a test never reaches.
const LONG: Duration = Duration::from_secs(60);
/// Bound for waiting on a condition; only a failure reaches it.
const BOUND: Duration = Duration::from_secs(30);

fn builder(direct: bool, temp: &Temp, sync_every: Duration, retention_mib: usize) -> LoggerBuilder {
    Logger::builder()
        .write_directly(direct)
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
    direct: bool,
    temp: &Temp,
    sync_every: Duration,
    retention_mib: usize,
    quota: WriterQuota,
) -> (Logger, Writer, Channel<[u8]>) {
    let logger = builder(direct, temp, sync_every, retention_mib)
        .writer_with("w", quota)
        .start()
        .unwrap();
    let writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    (logger, writer, blob)
}

/// `single` with a raw pool or event windows, on the path it asks for.
fn started(
    direct: bool,
    temp: &Temp,
    sync_every: Duration,
    retention: Retention,
    quota: WriterQuota,
) -> (Logger, Writer, Channel<[u8]>) {
    let logger = Logger::builder()
        .write_directly(direct)
        .budget(
            Budget::new()
                .memory_bytes(128 * MIB)
                .sync_every(sync_every)
                .drop_deadline(Duration::from_secs(3)),
        )
        .file_output(&temp.0, retention)
        .channel::<[u8]>("blob")
        .writer_with("w", quota)
        .start()
        .unwrap();
    assert_eq!(logger.health().write_path, WritePath::of(direct));
    let writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    (logger, writer, blob)
}

/// Submit one original of `size` bytes led by its number, or `false` when no
/// slot is free. Admission must stay open.
fn try_raw(writer: &mut Writer, blob: Channel<[u8]>, number: u32, size: usize) -> bool {
    let metadata = blob.metadata(writer.now_ns(), 1_798_000_000_000_000_000);
    let mut producer = writer.producer();
    let mut loan = match producer.try_acquire(size, Importance::Normal) {
        Ok(loan) => loan,
        Err(CaptureError::Capacity) => return false,
        Err(other) => panic!("record {number}: {other:?}"),
    };
    loan.payload_mut().fill(number as u8);
    loan.payload_mut()[..4].copy_from_slice(&number.to_le_bytes());
    match producer.try_record_raw(metadata, loan) {
        Ok(RawRecordOutcome::Accepted(_)) => true,
        // The queue has room for every slot: only an empty pool refuses.
        other => panic!("record {number}: {other:?}"),
    }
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

/// `unconfirmed` of a report whose last good synchronization covered `synced`
/// of `last` records. The ledger path names every record of the session.
fn unconfirmed(direct: bool, synced: u64, last: u64) -> Vec<ProducerRange> {
    let first = if direct { synced + 1 } else { 1 };
    Vec::from_iter((first <= last).then_some(ProducerRange {
        producer_id: 0,
        first,
        last,
    }))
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
fn a_stalled_write_leaves_the_shutdown_incomplete_until_the_disk_returns(direct: bool) {
    const DEADLINE: Duration = Duration::from_millis(200);
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(64, 64));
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
    assert_eq!(report.unconfirmed, unconfirmed(direct, 0, 40));
    // Its records are not written: the last synchronization has not begun.
    assert_eq!(report.core.sync_in_flight, 0, "{report:?}");
    until("the write stalls", || disk.0.held.load(Ordering::Acquire));
    assert_eq!(files(&directory, "mcap"), 0);

    disk.release();
    let last = closed(pending.wait(BOUND).unwrap());
    assert_eq!(counts(&last), (40, 40, 0, 0));
    assert!(last.core.deadline_elapsed && !last.is_success());
    // On the ledger path the deadline also ends the shutdown's synchronization:
    // what was written late stays unconfirmed, although the published file was
    // synchronized. The direct path goes on and says what became of it.
    assert_eq!(last.core.sync_failed, !direct, "{last:?}");
    assert!(!last.io_failed, "{last:?}");
    assert_eq!(last.unconfirmed, unconfirmed(direct, 40, 40));
    assert_eq!(last.files_late, Some(true));
    assert_eq!(published(&temp), (0..40).collect::<Vec<_>>());
    assert_eq!(files(&directory, "active"), 0);
}

/// The last synchronization does not return: the records already count as
/// complete at the deadline, and the file is not published yet.
fn a_stalled_final_sync_reports_the_records_written_and_no_published_file(direct: bool) {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(64, 64));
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
    assert_eq!(report.unconfirmed, unconfirmed(direct, 0, 40));
    assert_eq!(files(&directory, "mcap"), 0);

    disk.release();
    let last = closed(pending.wait(BOUND).unwrap());
    assert_eq!(counts(&last), (40, 40, 0, 0));
    assert_eq!(last.core.sync_failed, !direct, "{last:?}");
    assert!(last.core.deadline_elapsed && !last.is_success(), "{last:?}");
    assert_eq!(last.unconfirmed, unconfirmed(direct, 40, 40));
    assert_eq!(published(&temp), (0..40).collect::<Vec<_>>());
}

/// Records of the replaced configuration wait on a stalled disk: the change is
/// posted, the next one is `Busy` until they are written.
fn a_stalled_disk_keeps_the_second_configuration_change_busy(direct: bool) {
    let temp = Temp::new();
    // `set_channel` waits `drop_deadline` for the previous change.
    let logger = Logger::builder()
        .write_directly(direct)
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
fn a_refused_batch_tail_fails_as_adapter_and_returns_its_slots(direct: bool) {
    const SIZE: usize = 64 * 1024;
    const ALL: u32 = 192;
    let temp = Temp::new();
    // The smallest valid retention: one file, about 8 MiB.
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 8, WriterQuota::small(16, SIZE));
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
    // The last synchronization covered every record that ended, the refused
    // ones too: the failed count holds those.
    let all = u64::from(ALL);
    assert_eq!(report.unconfirmed, unconfirmed(direct, all, all));
}

/// A write error part way through: the published file keeps its records, the
/// rest fail as `Io`, and admission stays open for records that will fail too.
fn a_write_error_fails_the_rest_as_io_and_leaves_admission_open(direct: bool) {
    const SIZE: usize = 64 * 1024;
    const ALL: u32 = 192;
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(16, SIZE));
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
    assert_eq!(report.unconfirmed, unconfirmed(direct, 0, accepted));
}

/// The synchronization fails: the records stay `complete`, the counters hold
/// them as `Sync`, and nothing is published.
fn a_failed_final_sync_counts_the_written_records_as_sync_losses(direct: bool) {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(64, 64));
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
    assert_eq!(report.unconfirmed, unconfirmed(direct, 0, 40));
    let health = shared.health(0, Duration::from_secs(1));
    assert_eq!(health.state, HealthState::Failed(Failure::IoPoisoned));
    assert_eq!(health.outputs[0].failed_records, 0);
    assert_eq!(files(&directory, "mcap"), 0);
    assert_eq!(files(&directory, "active"), 1);
}

/// Records synchronized before the failure are not counted as `Sync` losses.
/// On the ledger path `unconfirmed` still starts at the first record: it is the
/// whole session up to the close, not what follows the last good one.
fn a_later_failed_sync_counts_only_the_records_since_the_last_good_one(direct: bool) {
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(
        direct,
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
    assert_eq!(report.unconfirmed, unconfirmed(direct, 10, 17));
}

/// The ledger path counts a `Sync` loss from the completion ledger, which
/// remembers per writer only as many records as twice the largest writer's
/// slots: older ones were never synchronized either, yet only `unconfirmed`
/// covers them. The direct path counts them all.
fn a_failed_sync_counts_records_older_than_the_ledger_remembers(direct: bool) {
    const SLOTS: usize = 8;
    let temp = Temp::new();
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(SLOTS, 64));
    let disk = Disk::of(&logger);
    disk.0.fail_syncs.store(true, Ordering::Release);
    let core = writer.core();
    log(&mut writer, blob, 0, 100, 8);
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());

    assert_eq!(counts(&report), (100, 100, 0, 0));
    assert_eq!(
        output_losses(&core),
        [(
            Scope::OutputFailed,
            Cause::Sync,
            if direct { 100 } else { 2 * SLOTS as u64 }
        )]
    );
    assert_eq!(report.unconfirmed, unconfirmed(direct, 0, 100));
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

/// Every record is synchronized, then the last file cannot be published, as on
/// Windows when its directory is gone: the report names records all the same.
fn a_last_file_that_cannot_be_published_names_its_records(direct: bool) {
    let temp = Temp::new();
    let quota = WriterQuota::small(64, 64);
    let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, quota);
    log(&mut writer, blob, 0, 10, 8);
    drop(writer);
    logger.shared.fail_finish.store(1, Ordering::Release);
    let report = closed(logger.shutdown(LONG).unwrap());
    assert!(report.io_failed && !report.is_success(), "{report:?}");
    assert!(!report.core.sync_failed && !report.worker_failed);
    assert_eq!(counts(&report), (10, 10, 0, 0));
    let all = ProducerRange {
        producer_id: 0,
        first: 1,
        last: 10,
    };
    assert_eq!(report.unconfirmed, [all]);
}

/// Stalled disk, one writer of `S` slots with `I` reserved: `2S - I` Normal
/// records are accepted, then exactly `I` Important ones.
fn a_stalled_disk_admits_twice_the_slots_and_keeps_the_important_reserve(direct: bool) {
    const SLOTS: u32 = 16;
    for reserve in [0, 4] {
        let temp = Temp::new();
        let quota = WriterQuota::small(SLOTS as usize, 64).important(reserve as usize);
        let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, quota);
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

/// Stalled disk, two writers of different sizes. On the ledger path they share
/// one copy budget, the sum of their slots, on top of each one's own slots, and
/// each is also held to twice the slots of the largest: what one writer gets
/// depends on who filled first. On the direct path each has twice its own.
fn writers_of_different_sizes_on_a_stalled_disk(direct: bool) {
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
    for (order, shared) in cases {
        let expected = if direct {
            order.map(|name| if name == "small" { (14, 2) } else { (60, 4) })
        } else {
            shared
        };
        let temp = Temp::new();
        let quota = |(slots, reserve): (u32, u32)| {
            WriterQuota::small(slots as usize, 64).important(reserve as usize)
        };
        let logger = builder(direct, &temp, LONG, 64)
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

/// A user's quota costs no more on the direct path with up to 100 channels; with
/// thousands and few slots the plan warns (`PlanWarning::DirectMemory`)
/// (ADR-020 decision 5): the plan's whole requirement, with twice the ring.
#[test]
fn the_direct_path_needs_no_more_memory_than_the_ledger() {
    for bytes in [1, 64, 4096] {
        for writers in [1, 4, 32] {
            for (slots, raw) in [(1, 0), (8, 0), (1250, 0), (1, 1), (8, 64), (250, 250)] {
                for (channels, events) in [(1, false), (100, false), (1, true)] {
                    // Only sums: Miri has little to see, and takes minutes.
                    if cfg!(miri) && (bytes > 1 || writers > 1 || slots > 8 || channels > 1) {
                        continue;
                    }
                    let required = |direct| {
                        let quota = WriterQuota::small(slots, bytes);
                        let quota = if raw > 0 {
                            quota.with_raw(raw, 4096)
                        } else {
                            quota
                        };
                        let mut retention = Retention::ring(1024 * MIB as u64);
                        if events {
                            let window = EventWindow::new(LONG, LONG).hold(LONG);
                            retention = retention.events(window.limits(16, 64 * MIB as u64));
                        }
                        let channel = |id: u32| crate::storage::StorageChannel {
                            channel: crate::capture::ChannelConfig::new(id, 7, 1),
                            topic: format!("blob{id}"),
                            payload_encoding: "opaque".into(),
                            schema: None,
                        };
                        let budget = Budget::new()
                            .memory_bytes(usize::MAX / 4)
                            .sync_every(LONG)
                            .drop_deadline(LONG);
                        let derived = super::budget::derive(
                            &budget,
                            &vec![Some(quota); writers],
                            &(1..=channels).map(channel).collect::<Vec<_>>(),
                            &vec![super::output::Selection::files(vec![1]); channels as usize],
                            &[retention],
                            super::budget::Extra {
                                direct,
                                ..Default::default()
                            },
                        )
                        .unwrap();
                        assert_eq!(derived.direct, direct);
                        derived.required
                    };
                    let (ledger, direct) = (required(false), required(true));
                    assert!(
                        direct <= ledger,
                        "{bytes} B, {writers} writers, {slots} + {raw} slots, {channels} channels: \
                         {direct} > {ledger}"
                    );
                }
            }
        }
    }
}

fn direct_with(temp: &Temp, writers: &[&str], quota: WriterQuota, sync: Duration) -> Logger {
    let mut logger = builder(true, temp, sync, 64);
    for name in writers {
        logger = logger.writer_with(name, quota);
    }
    logger.start().unwrap()
}

/// Let the writing thread stop at `place` of the batch that holds the record
/// `log` adds.
fn pause(logger: &Logger, place: u8, log: impl FnOnce()) {
    let shared = &logger.shared;
    shared.pause.store(place, Ordering::Release);
    log();
    until("the batch pauses", || {
        shared.paused.load(Ordering::Acquire) == place
    });
}

/// The writing thread panics in the middle of a batch: admission closes at
/// once, and every record that did not end is counted once, those already
/// handed to the file too. The shutdown waits for nothing.
#[test]
#[cfg_attr(miri, ignore)]
fn a_panic_of_the_writing_thread_counts_what_did_not_end_once() {
    for (in_batch, raw) in [(false, false), (true, false), (false, true), (true, true)] {
        let temp = Temp::new();
        let quota = WriterQuota::small(64, 64).with_raw(64, 64);
        let logger = direct_with(&temp, &["w"], quota, LONG);
        let mut writer = logger.take_writer("w").unwrap();
        let blob = logger.channel::<[u8]>("blob").unwrap();
        let core = writer.core();
        pause(&logger, 1, || log(&mut writer, blob, 0, 1, 8));
        log(&mut writer, blob, 1, 21, 8);
        for number in 21..41 {
            if raw {
                assert!(try_raw(&mut writer, blob, number, 64));
            } else {
                log(&mut writer, blob, number, number + 1, 8);
            }
        }
        // One record ends; the panic comes before, or within, the next batch.
        if in_batch {
            logger.shared.pause.store(3, Ordering::Release);
        } else {
            logger.shared.inject.store(2, Ordering::Release);
            logger.shared.pause.store(0, Ordering::Release);
        }
        until("admission closes", || {
            matches!(writer.try_log(blob, &[0; 8][..]), Err(LogError::Closing))
        });
        assert_eq!(
            logger.health().state,
            HealthState::Failed(Failure::WorkerFailed)
        );
        drop(writer);
        let begun = Instant::now();
        let report = closed(logger.shutdown(LONG).unwrap());
        assert!(begun.elapsed() < Duration::from_secs(5));

        let r = report.core.required;
        assert_eq!(r.records, r.complete + r.unknown, "{report:?}");
        assert_eq!((r.failed, r.pending), (0, 0), "{report:?}");
        assert!(r.unknown > 0, "{report:?}");
        assert!(report.worker_failed && report.io_failed && report.core.sync_failed);
        // The ended record is in no synchronized file either.
        let mut losses = vec![(Scope::OutputUnknown, Cause::Unconfirmed, r.unknown)];
        if r.complete > 0 {
            losses.push((Scope::OutputFailed, Cause::Sync, r.complete));
        }
        let mut counted = output_losses(&core);
        counted.sort_by_key(|(_, cause, _)| *cause != Cause::Unconfirmed);
        assert_eq!(counted, losses, "in_batch {in_batch}");
        assert_eq!(report.unconfirmed, unconfirmed(true, 0, r.records));
    }
}

/// A call that was preempted after it numbered its record and before it put it
/// in the ring: nobody waits for that record, and no count goes below zero.
#[test]
#[cfg_attr(miri, ignore)]
fn a_numbered_record_not_yet_in_its_ring_delays_no_synchronization() {
    let temp = Temp::new();
    let quota = WriterQuota::small(64, 64);
    let logger = direct_with(&temp, &["w"], quota, Duration::from_millis(20));
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let disk = Disk::of(&logger);
    let core = writer.core();
    log(&mut writer, blob, 0, 10, 8);
    drop(writer);
    let numbers = core.numbers().unwrap();
    let call = numbers.enter(0);
    numbers.accept(0, 11);
    let seen = disk.0.syncs.load(Ordering::Acquire);
    until("three more syncs", || {
        disk.0.syncs.load(Ordering::Acquire) >= seen + 3
    });
    let (report, pending) = incomplete(logger.shutdown(Duration::from_millis(50)).unwrap());
    assert_eq!(counts(&report), (11, 10, 0, 1));
    assert_eq!(report.core.producer_calls, 1);
    assert_eq!(report.unconfirmed, unconfirmed(true, 10, 11));
    // The call ends; here it leaves no record behind, which none can.
    drop(call);
    let last = closed(pending.wait(BOUND).unwrap());
    let r = last.core.required;
    assert_eq!((r.records, r.complete, r.unknown), (11, 10, 1));
    assert_eq!(published(&temp), (0..10).collect::<Vec<_>>());
}

/// A configuration is in use until its records ended and left the ring: a
/// change on either side of the end is `Busy`, and accepted after it.
#[test]
#[cfg_attr(miri, ignore)]
fn a_configuration_is_released_only_after_its_records_ended() {
    let temp = Temp::new();
    let logger = Logger::builder()
        .write_directly(true)
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(LONG)
                .drop_deadline(Duration::from_millis(200))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let mut posted = 1;
    let mut level = Level::Info;
    let mut change = |writer: &mut Writer| {
        level = if level == Level::Info {
            Level::Debug
        } else {
            Level::Info
        };
        let answer = logger.set_channel(blob, level, 1);
        writer.refresh();
        answer
    };
    for place in [1, 2] {
        pause(&logger, place, || log(&mut writer, blob, 0, 1, 8));
        posted += 1;
        assert_eq!(change(&mut writer), Ok(posted), "place {place}");
        assert_eq!(change(&mut writer), Err(ConfigError::Busy), "place {place}");
        logger.shared.pause.store(0, Ordering::Release);
        posted += 1;
        // The refused change flipped the level; this one flips it back.
        assert_eq!(change(&mut writer), Ok(posted - 1), "place {place}");
        assert_eq!(change(&mut writer), Ok(posted), "place {place}");
    }
    drop(writer);
    assert!(closed(logger.shutdown(LONG).unwrap()).is_success());
}

/// One writer that never stops does not keep the others waiting: it fills a
/// whole batch when it is first, and the next batch begins with the next ring.
#[test]
#[cfg_attr(miri, ignore)]
fn a_busy_writer_does_not_delay_the_others() {
    const BATCH: u32 = 256;
    let temp = Temp::new();
    let quota = WriterQuota::small(2 * BATCH as usize, 64);
    let logger = direct_with(&temp, &["b", "busy", "c"], quota, LONG);
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let [mut busy, mut b, mut c] = ["busy", "b", "c"].map(|n| logger.take_writer(n).unwrap());
    pause(&logger, 1, || log(&mut busy, blob, 0, 1, 8));
    // Four batches of the busy writer are waiting before the others log.
    log(&mut busy, blob, 1, 1 + 4 * BATCH - 1, 8);
    log(&mut b, blob, 100_000, 100_003, 8);
    log(&mut c, blob, 200_000, 200_003, 8);
    logger.shared.pause.store(0, Ordering::Release);
    drop((busy, b, c));
    assert!(closed(logger.shutdown(LONG).unwrap()).is_success());
    let mut records = Vec::new();
    stored(&temp.0, &mut records);
    let last = records
        .iter()
        .rposition(|(data, _)| u32::from_le_bytes(data[..4].try_into().unwrap()) >= 100_000)
        .unwrap();
    assert_eq!(records.len(), 4 * BATCH as usize + 6);
    assert!(last < 1 + BATCH as usize + 6, "the last one is at {last}");
}

/// The plan's requirement is enough for a session with a shutdown past its
/// deadline, and is needed to the byte.
fn the_exact_budget_runs_and_one_byte_less_does_not(direct: bool) {
    let temp = Temp::new();
    let with = |bytes| {
        let mut logger = Logger::builder()
            .write_directly(direct)
            .budget(
                Budget::new()
                    .memory_bytes(bytes)
                    .sync_every(LONG)
                    .drop_deadline(LONG)
                    .writer_quota(WriterQuota::small(8, 64)),
            )
            .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
            .channel::<[u8]>("blob");
        for name in ["a", "b", "c"] {
            logger = logger.writer(name);
        }
        logger
    };
    let required = with(64 * MIB).plan().unwrap().required_bytes;
    assert!(with(required - 1).start().is_err());
    let logger = with(required).start().unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let disk = Disk::of(&logger);
    disk.0.hold_writes.store(true, Ordering::Release);
    for name in ["a", "b", "c"] {
        log(&mut logger.take_writer(name).unwrap(), blob, 0, 8, 64);
    }
    let (report, pending) = incomplete(logger.shutdown(Duration::from_millis(50)).unwrap());
    assert_eq!(counts(&report), (24, 0, 0, 24));
    assert_eq!(report.unconfirmed.len(), 3);
    disk.release();
    assert_eq!(
        counts(&closed(pending.wait(BOUND).unwrap())),
        (24, 24, 0, 0)
    );
}

/// Real loggers choose their own batches, checkpoints and synchronizations, so
/// their files differ in bytes. What they say does not: per writer the same
/// records in the same order with the same metadata, and no loss.
fn both_paths_store_what_each_writer_logged(direct: bool) {
    const EACH: u32 = 3_000;
    let temp = Temp::new();
    let mut logger = builder(direct, &temp, Duration::from_millis(5), 64).channel::<[u8]>("more");
    for name in ["a", "b", "c"] {
        logger = logger.writer_with(name, WriterQuota::small(64, 256).important(8));
    }
    let logger = logger.start().unwrap();
    let directory = logger.directories()[0].clone();
    let channels = ["blob", "more"].map(|name| logger.channel::<[u8]>(name).unwrap());
    let payload = |writer: u32, n: u32| -> Vec<u8> {
        let head = [writer.to_le_bytes(), n.to_le_bytes()].concat();
        let body = (0..(n * 7 + writer) % 240).map(|i| (i ^ n) as u8);
        head.into_iter().chain(body).collect()
    };
    let real = |n: u32| 1_798_000_000_000_000_000 + i64::from(n);
    std::thread::scope(|threads| {
        for (id, name) in (0u32..).zip(["a", "b", "c"]) {
            let mut writer = logger.take_writer(name).unwrap();
            threads.spawn(move || {
                for n in 0..EACH {
                    let channel = channels[(n % 2) as usize];
                    until("room", || {
                        let at = u64::from(n) * 10;
                        match writer.try_log_at(channel, &payload(id, n)[..], at, real(n)) {
                            Ok(Logged::Accepted(_)) => true,
                            Err(LogError::Capacity) => false,
                            other => panic!("{other:?}"),
                        }
                    });
                }
            });
        }
    });
    assert!(closed(logger.shutdown(LONG).unwrap()).is_success());
    let mut next = [0u32; 3];
    let mut names: Vec<_> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort_by_key(|p| {
        p.file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
    });
    for path in names {
        let bytes = std::fs::read(path).unwrap();
        for message in mcap::MessageStream::new(&bytes).unwrap() {
            let message = message.unwrap();
            let Some(topic) = ["blob", "more"]
                .iter()
                .position(|t| message.channel.topic == *t)
            else {
                continue;
            };
            let word = |at: usize| u32::from_le_bytes(message.data[at..at + 4].try_into().unwrap());
            let (id, n) = (word(0), word(4));
            assert_eq!(n, next[id as usize], "writer {id}");
            next[id as usize] += 1;
            assert_eq!(message.data[..], payload(id, n)[..]);
            assert_eq!(topic as u32, n % 2);
            assert_eq!(message.log_time, real(n) as u64);
            assert_eq!(message.sequence, n + 1);
        }
        for report in LossReader::new(&bytes, 64 * 1024, 3).unwrap() {
            for row in report.unwrap().counts {
                assert!(
                    row.scope != Scope::OutputFailed || row.count == 0,
                    "{row:?}"
                );
            }
        }
    }
    assert_eq!(next, [EACH; 3]);
}

/// A synchronization that is due when a batch is, too, covers the records that
/// waited then, not those that follow while that batch is written.
#[test]
#[cfg_attr(miri, ignore)]
fn a_due_synchronization_does_not_follow_later_records() {
    let temp = Temp::new();
    let quota = WriterQuota::small(64, 64);
    let logger = direct_with(&temp, &["w"], quota, Duration::from_millis(20));
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let disk = Disk::of(&logger);
    let core = writer.core();
    // Stop after a batch no synchronization asked for, which takes one record
    // after the other until one is not written by a synchronization.
    let shared = &logger.shared;
    shared.pause.store(5, Ordering::Release);
    let mut before = 0;
    until("the batch pauses", || {
        log(&mut writer, blob, before, before + 1, 8);
        before += 1;
        std::thread::sleep(Duration::from_millis(5));
        shared.paused.load(Ordering::Acquire) == 5
    });
    // Enough for a batch at once, and past the next synchronization.
    log(&mut writer, blob, before, before + 64, 8);
    std::thread::sleep(Duration::from_millis(40));
    disk.0.hold_writes.store(true, Ordering::Release);
    disk.0.held.store(false, Ordering::Release);
    shared.pause.store(0, Ordering::Release);
    until("the batch stalls", || disk.0.held.load(Ordering::Acquire));
    log(&mut writer, blob, before + 64, before + 67, 8);
    disk.0.hold_syncs.store(true, Ordering::Release);
    disk.0.hold_writes.store(false, Ordering::Release);
    until("the sync stalls", || {
        disk.0.held_sync.load(Ordering::Acquire)
    });
    let mut counts = [Default::default()];
    core.numbers().unwrap().read(&mut counts);
    let waited = u64::from(before) + 64;
    assert_eq!(
        (counts[0].accepted, counts[0].written.settled),
        (waited + 3, waited)
    );
    disk.release();
    drop(writer);
    assert!(closed(logger.shutdown(LONG).unwrap()).is_success());
}

/// The writing thread panics while a file it handed over cannot be published:
/// what became of the records is known at once, and the report comes at the
/// deadline, not when the disk returns.
#[test]
#[cfg(target_os = "linux")]
#[cfg_attr(miri, ignore)]
fn a_panic_is_reported_while_a_file_is_still_being_published() {
    const SIZE: usize = 64 * 1024;
    let temp = Temp::new();
    let logger = Logger::builder()
        .write_directly(true)
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(LONG)
                .drop_deadline(LONG)
                .writer_quota(WriterQuota::small(16, SIZE)),
        )
        .file_output(&temp.0, Retention::ring(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer("w")
        .start()
        .unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let core = writer.core();
    let shared = Arc::clone(&logger.shared);
    let deletion = Arc::clone(&shared.deletion);
    deletion.hold_begun.store(true, Ordering::Release);
    let mut logged = 0;
    until("a file is being published", || {
        log(&mut writer, blob, logged, logged + 1, SIZE);
        logged += 1;
        deletion.held_begun.load(Ordering::Acquire)
    });
    shared.pause.store(3, Ordering::Release);
    until("admission closes", || {
        let closing = matches!(writer.try_log(blob, &[0; 8][..]), Err(LogError::Closing));
        closing || !logger.worker_failed()
    });
    until("the records are counted", || {
        output_losses(&core)
            .iter()
            .any(|(_, cause, _)| *cause == Cause::Unconfirmed)
    });
    drop(writer);
    let (report, pending) = incomplete(logger.shutdown(Duration::from_millis(100)).unwrap());
    let r = report.core.required;
    assert_eq!((r.records, r.pending), (r.complete + r.unknown, 0));
    assert!(r.unknown > 0 && report.worker_failed && report.io_failed);
    deletion.hold_begun.store(false, Ordering::Release);
    let last = closed(pending.wait(BOUND).unwrap());
    assert_eq!(last.core.required, r);
    // The first file was published after all: no record of it that had ended is
    // a loss. The batch that did not end may have reached into it.
    let in_files = published(&temp).len() as u64;
    assert!(in_files > 0);
    let of = |cause| -> u64 {
        let losses = output_losses(&core);
        let rows = losses.iter().filter(|(_, c, _)| *c == cause);
        rows.map(|(_, _, count)| count).sum()
    };
    assert_eq!(of(Cause::Unconfirmed), r.unknown);
    assert_eq!(of(Cause::Sync), r.complete.saturating_sub(in_files));
}

/// Submit originals until `expected` are accepted and no more follow, as `fill`.
fn fill_raw(writer: &mut Writer, blob: Channel<[u8]>, expected: u32, size: usize) -> u32 {
    let (mut accepted, mut last) = (0, Instant::now());
    loop {
        if try_raw(writer, blob, accepted, size) {
            accepted += 1;
            last = Instant::now();
            continue;
        }
        let quiet = last.elapsed();
        if quiet > Duration::from_secs(5)
            || (accepted >= expected && quiet > Duration::from_millis(100))
        {
            return accepted;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Stalled disk: a raw slot is held until its record is in the file, so there
/// are as many originals as slots, and twice the small slots beside them. On
/// the ledger path small records also take the records of its shared budget
/// that no original uses, as long as their bytes fit.
fn a_stalled_disk_admits_each_raw_slot_once_beside_the_small_ones(direct: bool) {
    const SMALL: u32 = 8;
    const RAW: u32 = 6;
    for raw_first in [true, false] {
        let temp = Temp::new();
        let quota = WriterQuota::small(SMALL as usize, 64).with_raw(RAW as usize, 4096);
        let ring = Retention::continuous(64 * MIB as u64);
        let (logger, mut writer, blob) = started(direct, &temp, LONG, ring, quota);
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        let small = if raw_first || direct {
            2 * SMALL
        } else {
            2 * SMALL + RAW
        };
        let got = if raw_first {
            let raw = fill_raw(&mut writer, blob, RAW, 4096);
            (raw, fill(&mut writer, blob, small))
        } else {
            let got = fill(&mut writer, blob, small);
            (fill_raw(&mut writer, blob, RAW, 4096), got)
        };
        assert_eq!(got, (RAW, small), "raw first: {raw_first}");
        drop(writer);
        disk.release();
        let report = closed(logger.shutdown(LONG).unwrap());
        assert!(report.is_success(), "{report:?}");
        let all = u64::from(RAW + small);
        assert_eq!(counts(&report), (all, all, 0, 0));
    }
}

/// Originals taken and not submitted come back although the thread that writes
/// the file waits for the disk.
fn a_loan_dropped_while_the_disk_stalls_can_be_taken_again(direct: bool) {
    let temp = Temp::new();
    let quota = WriterQuota::small(8, 64).with_raw(2, 4096);
    let ring = Retention::continuous(64 * MIB as u64);
    let (logger, mut writer, blob) = started(direct, &temp, LONG, ring, quota);
    let disk = Disk::of(&logger);
    disk.0.hold_writes.store(true, Ordering::Release);
    assert!(try_raw(&mut writer, blob, 0, 4096));
    until("the write stalls", || disk.0.held.load(Ordering::Acquire));
    for _ in 0..20 {
        until("a slot", || {
            match writer.producer().try_acquire(4096, Importance::Normal) {
                Ok(_) => true,
                Err(CaptureError::Capacity) => false,
                Err(other) => panic!("{other:?}"),
            }
        });
    }
    drop(writer);
    disk.release();
    let report = closed(logger.shutdown(LONG).unwrap());
    assert!(report.is_success(), "{report:?}");
    assert_eq!(counts(&report), (1, 1, 0, 0));
}

/// Originals that a full retention refuses, or that a write error loses, give
/// their slots back: far more records than slots go through, and they count
/// like small ones.
fn refused_and_failed_raw_records_return_their_slots(direct: bool) {
    const SIZE: usize = 64 * 1024;
    const ALL: u32 = 192;
    for (mib, fails, cause) in [(8, false, Cause::Adapter), (64, true, Cause::Io)] {
        let temp = Temp::new();
        let quota = WriterQuota::small(8, 64).with_raw(4, SIZE);
        let files = Retention::continuous(mib * MIB as u64);
        let (logger, mut writer, blob) = started(direct, &temp, LONG, files, quota);
        let disk = Disk::of(&logger);
        disk.0.sound_files.store(1, Ordering::Release);
        disk.0.fail_writes.store(fails, Ordering::Release);
        let core = writer.core();
        for number in 0..ALL {
            until("a slot", || try_raw(&mut writer, blob, number, SIZE));
        }
        drop(writer);
        let report = closed(logger.shutdown(LONG).unwrap());
        let (accepted, complete, failed, pending) = counts(&report);
        assert_eq!((accepted, pending), (u64::from(ALL), 0));
        assert!(complete > 0 && failed > 0, "{report:?}");
        assert_eq!(complete + failed, accepted);
        assert_eq!(report.io_failed, fails);
        assert_eq!(published(&temp), (0..complete as u32).collect::<Vec<_>>());
        assert_eq!(output_losses(&core), [(Scope::OutputFailed, cause, failed)]);
    }
}

/// `Budget::batching`: half of a writer's raw slots end the wait for a batch.
/// The small records beside them do not count towards that.
fn half_of_the_raw_slots_make_a_batch_due(direct: bool) {
    let temp = Temp::new();
    let logger = Logger::builder()
        .write_directly(direct)
        .budget(
            Budget::new()
                .memory_bytes(64 * MIB)
                .sync_every(LONG)
                .drop_deadline(Duration::from_secs(3))
                .batching(256, LONG),
        )
        .file_output(&temp.0, Retention::continuous(64 * MIB as u64))
        .channel::<[u8]>("blob")
        .writer_with("w", WriterQuota::small(64, 64).with_raw(6, 4096))
        .start()
        .unwrap();
    assert_eq!(logger.health().write_path, WritePath::of(direct));
    let mut writer = logger.take_writer("w").unwrap();
    let blob = logger.channel::<[u8]>("blob").unwrap();
    let directory = logger.directories()[0].clone();
    // Of the files themselves: on Windows a directory lists an open file with
    // the size it had when it was last closed.
    let bytes = || -> u64 {
        let files = std::fs::read_dir(&directory).unwrap();
        let size = |path| std::fs::metadata(path).unwrap().len();
        files.map(|e| size(e.unwrap().path())).sum()
    };
    let before = bytes();
    log(&mut writer, blob, 0, 4, 8);
    for number in 4..6 {
        assert!(try_raw(&mut writer, blob, number, 4096));
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(bytes(), before, "written before the batch was due");
    assert!(try_raw(&mut writer, blob, 6, 4096));
    until("the batch is written", || bytes() > before + 3 * 4096);
    drop(writer);
    assert!(closed(logger.shutdown(LONG).unwrap()).is_success());
    assert_eq!(published(&temp), (0..7).collect::<Vec<_>>());
}

/// The application still holds an original at the deadline: the report says so,
/// and the logger closes once it is back. Every record is stored meanwhile.
fn a_loan_held_at_the_shutdown_keeps_it_incomplete(direct: bool) {
    let temp = Temp::new();
    let quota = WriterQuota::small(8, 64).with_raw(2, 4096);
    let files = Retention::continuous(64 * MIB as u64);
    let (logger, mut writer, blob) = started(direct, &temp, LONG, files, quota);
    assert!(try_raw(&mut writer, blob, 0, 4096));
    let mut producer = writer.producer();
    let mut loan = None;
    until("a slot", || {
        loan = producer.try_acquire(16, Importance::Normal).ok();
        loan.is_some()
    });
    let (report, pending) = incomplete(logger.shutdown(Duration::from_millis(300)).unwrap());
    assert_eq!(report.core.raw_loaned, 1, "{report:?}");
    assert_eq!(counts(&report), (1, 1, 0, 0));
    drop(loan);
    let report = closed(pending.wait(BOUND).unwrap());
    assert_eq!(report.core.raw_loaned, 0);
    assert_eq!(report.core.raw_return_pending, 0);
    assert!(report.core.deadline_elapsed, "{report:?}");
    assert_eq!(counts(&report), (1, 1, 0, 0));
    drop(writer);
    assert_eq!(published(&temp), [0]);
}

/// Small records and originals of one writer in turn, with more bytes than one
/// batch takes: each is stored once, whole, in the order it was accepted.
fn small_and_raw_records_are_stored_in_their_order(direct: bool) {
    const SIZE: usize = 200 * 1024;
    const ALL: u32 = 120;
    let temp = Temp::new();
    let quota = WriterQuota::small(16, 64).with_raw(16, SIZE);
    let files = Retention::continuous(64 * MIB as u64);
    let sync = Duration::from_millis(5);
    let (logger, mut writer, blob) = started(direct, &temp, sync, files, quota);
    for number in 0..ALL {
        if number % 3 == 0 {
            log(&mut writer, blob, number, number + 1, 8);
        } else {
            let size = SIZE - number as usize;
            until("a slot", || try_raw(&mut writer, blob, number, size));
        }
    }
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());
    assert!(report.is_success(), "{report:?}");
    let mut records = Vec::new();
    stored(&temp.0, &mut records);
    assert_eq!(records.len(), ALL as usize);
    assert_eq!(published(&temp), (0..ALL).collect::<Vec<_>>());
    for (data, _) in &records {
        let number = u32::from_le_bytes(data[..4].try_into().unwrap());
        if number % 3 != 0 {
            assert_eq!(data.len(), SIZE - number as usize);
            assert!(data[4..].iter().all(|b| *b == number as u8), "{number}");
        }
    }
}

/// A `mark_event` whose request waits when the file thread dies is answered at
/// once, not at its deadline, four synchronization periods later.
fn an_unanswered_event_request_ends_with_the_file_thread(direct: bool) {
    let temp = Temp::new();
    let window = EventWindow::new(Duration::from_millis(10), Duration::from_millis(10))
        .hold(LONG)
        .limits(2, 16 * MIB as u64);
    let ring = Retention::ring(64 * MIB as u64).events(window);
    let quota = WriterQuota::small(64, 64);
    let (logger, mut writer, blob) = started(direct, &temp, LONG, ring, quota);
    let mark = logger.mark_event().unwrap();
    logger.release_event(mark).unwrap();
    let disk = Disk::of(&logger);
    disk.0.hold_writes.store(true, Ordering::Release);
    log(&mut writer, blob, 0, 1, 8);
    until("the write stalls", || disk.0.held.load(Ordering::Acquire));
    std::thread::scope(|threads| {
        let asked = threads.spawn(|| logger.mark_event());
        std::thread::sleep(Duration::from_millis(50));
        assert!(!asked.is_finished(), "answered while the disk stalls");
        logger.shared.inject.store(2, Ordering::Release);
        disk.release();
        let begun = Instant::now();
        // Served after that write, or closed by the panic of the next turn.
        let answer = asked.join().unwrap();
        assert!(begun.elapsed() < BOUND);
        assert!(
            matches!(answer, Ok(_) | Err(EventError::Closing)),
            "{answer:?}"
        );
    });
    until("the thread is gone", || {
        logger.mark_event() == Err(EventError::Closing)
    });
    drop(writer);
    let report = closed(logger.shutdown(LONG).unwrap());
    assert!(report.worker_failed, "{report:?}");
}
