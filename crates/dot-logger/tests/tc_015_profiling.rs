//! Feature `profiling`: the file path's measuring points count a real run.
//!
//! The network-only K14 test of the client crate never reaches the file
//! thread; this one writes through a file output and checks that the
//! target-queue and batch measurements counted every record.
#![cfg(all(feature = "profiling", any(unix, windows)))]
#![allow(clippy::unwrap_used)]

use dot_logger::logger::{Budget, Logger, Retention, Shutdown, WriterQuota};
use dot_logger::profiling::{Counter, Section, count, timing};
use std::time::Duration;

#[test]
fn a_file_output_counts_the_target_queue_and_every_batch() {
    let dir = std::env::temp_dir().join(format!("dot-logger-prof-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let ring = Retention::ring(64 << 20);
    let logger = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 << 20)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64)),
        )
        .file_output(&dir, ring)
        .channel::<[u8]>("x")
        .writer("w")
        .start()
        .unwrap();
    let channel = logger.channel::<[u8]>("x").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let sections = [
        Section::TargetQueue,
        Section::BatchHold,
        Section::BatchWrite,
    ];
    let before = sections.map(timing);
    let batches = count(Counter::FileBatches);
    let records = count(Counter::FileBatchRecords);
    const SENT: u64 = 50;
    for _ in 0..SENT {
        while writer.try_log(channel, &[1; 16]).is_err() {
            std::thread::yield_now();
        }
    }
    drop(writer);
    let Shutdown::Closed(_) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("not closed");
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert!(count(Counter::FileBatches) > batches, "batches counted");
    assert_eq!(count(Counter::FileBatchRecords) - records, SENT);
    let [queue, hold, write] = sections.map(timing);
    assert_eq!(queue.count - before[0].count, SENT, "every delivery queued");
    assert!(hold.count > before[1].count, "a batch waited");
    assert!(write.count > before[2].count, "a batch was written");
    // One hold and one write sample per batch.
    assert_eq!(
        hold.count - before[1].count,
        count(Counter::FileBatches) - batches
    );
}
