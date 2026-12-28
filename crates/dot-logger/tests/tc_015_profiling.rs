//! Feature `profiling`: the file path's measuring points count a real run.
//!
//! The network-only K14 test of the client crate never reaches the file
//! thread; this one writes through a file output and checks that the
//! target-queue and batch measurements counted every record.
#![cfg(all(feature = "profiling", any(unix, windows)))]
#![allow(clippy::unwrap_used)]

use dot_logger::logger::{
    Budget, ChannelOptions, Logger, LoggerBuilder, Retention, Shutdown, WritePath, WriterQuota,
};
use dot_logger::profiling::{Counter, Section, count, timing};
use std::time::Duration;

#[test]
fn a_file_output_counts_the_target_queue_and_every_batch() {
    // One after the other: the counters are the process's.
    file_output(WritePath::Direct);
    file_output(WritePath::Dispatched);
    batches_of_two_writers_keep_the_limit();
}

/// Add channel `x` of the only file, or of the first of two: the second gets no
/// record, but with it the logger dispatches.
/// Two file threads keep a second file from the direct path.
fn threads(path: WritePath) -> usize {
    1 + usize::from(path == WritePath::Dispatched)
}

fn on(path: WritePath, builder: LoggerBuilder, dir: &std::path::Path) -> LoggerBuilder {
    let first = ChannelOptions::new().outputs(&[0]);
    let builder = builder.channel_with::<[u8]>("x", first);
    if path == WritePath::Direct {
        return builder;
    }
    builder.file_output(dir, Retention::ring(64 << 20))
}

fn file_output(path: WritePath) {
    let dir = std::env::temp_dir().join(format!("dot-logger-prof-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let ring = Retention::ring(64 << 20);
    let builder = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(64 << 20)
                .sync_every(Duration::from_millis(20))
                .drop_deadline(Duration::from_secs(3))
                .writer_quota(WriterQuota::small(64, 64))
                .io_threads(threads(path)),
        )
        .file_output(&dir, ring)
        .writer("w");
    let logger = on(path, builder, &dir).start().unwrap();
    assert_eq!(logger.health().write_path, path);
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
    let queued = if path == WritePath::Direct { 0 } else { SENT };
    assert_eq!(
        queue.count - before[0].count,
        queued,
        "every delivery queued"
    );
    assert!(hold.count > before[1].count, "a batch waited");
    assert!(write.count > before[2].count, "a batch was written");
    // One hold and one write sample per batch.
    assert_eq!(
        hold.count - before[1].count,
        count(Counter::FileBatches) - batches
    );
}

/// REV-136 RV-591: a batch holds at most `Plan::batch_records` records of all
/// writers together, whether it is written because it is full, for a
/// synchronization or at the end.
fn batches_of_two_writers_keep_the_limit() {
    const LIMIT: usize = 2;
    const LONG: Duration = Duration::from_secs(60);
    // Two files of the direct path have the limit each.
    for (path, files) in [
        (WritePath::Direct, 1),
        (WritePath::Direct, 2),
        (WritePath::Dispatched, 2),
    ] {
        for sync in [Duration::from_millis(20), LONG] {
            let dir = std::env::temp_dir().join(format!("dot-logger-limit-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let builder = Logger::builder()
                .budget(
                    Budget::new()
                        .memory_bytes(64 << 20)
                        .sync_every(sync)
                        .drop_deadline(Duration::from_secs(3))
                        .writer_quota(WriterQuota::small(64, 64))
                        .io_threads(threads(path))
                        .batching(LIMIT, LONG),
                )
                .file_output(&dir, Retention::ring(64 << 20))
                .writer("a")
                .writer("b");
            let mut builder = on(path, builder, &dir);
            let split = path == WritePath::Direct && files == 2;
            if split {
                let second = ChannelOptions::new().outputs(&[1]);
                builder = builder
                    .file_output(&dir, Retention::ring(64 << 20))
                    .channel_with::<[u8]>("y", second);
            }
            let logger = builder.start().unwrap();
            assert_eq!(logger.health().write_path, path);
            let channels = ["x", if split { "y" } else { "x" }];
            let channels = channels.map(|name| logger.channel::<[u8]>(name).unwrap());
            let before = [Counter::FileBatches, Counter::FileBatchRecords].map(count);
            let mut sent = 0;
            for name in ["a", "b"] {
                let mut writer = logger.take_writer(name).unwrap();
                for n in 0..33 {
                    // Most go to the first file.
                    let channel = channels[usize::from(n % 4 == 3)];
                    writer.try_log(channel, &[7; 8][..]).unwrap();
                    sent += 1;
                }
            }
            if sync != LONG {
                std::thread::sleep(sync * 3);
            }
            match logger.shutdown(Duration::from_secs(10)).unwrap() {
                Shutdown::Closed(report) => assert!(report.is_success(), "{report:?}"),
                other => panic!("{other:?}"),
            }
            std::fs::remove_dir_all(&dir).unwrap();
            let batches = count(Counter::FileBatches) - before[0];
            assert_eq!(count(Counter::FileBatchRecords) - before[1], sent);
            assert!(
                batches * LIMIT as u64 >= sent,
                "{path:?}, {files} files, sync {sync:?}: {sent} records in {batches} batches"
            );
        }
    }
}
