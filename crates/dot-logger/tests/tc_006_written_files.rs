//! What the logger writes and what a query reads fit each other. The
//! windows of a query were fine and so were the files, and yet files of several
//! writers took two to three times as long to read: the layout had
//! changed. Counts where a query reads, not how long it takes, so it holds on any
//! machine; `scripts/check-slowdown.py` takes the times.
#![allow(clippy::unwrap_used)]
#![cfg(any(unix, windows))]

use dot_logger::logger::{
    Budget, ChannelOptions, LogError, Logger, Retention, Shutdown, WritePath, WriterQuota,
};
use dot_logger::{capture::*, config::*, platform::*, query::*, storage::*};
use std::cell::Cell;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const WRITERS: usize = 8;
const EACH: usize = 12_000;
const BYTES: usize = 256;

/// Removed on drop, after a failed assertion too.
struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let name = format!("dot-logger-tc006-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy, Default)]
struct Counts {
    reads: usize,
    bytes: usize,
    /// Reads that do not go on where the last one ended: the operating system
    /// reads ahead for the others.
    jumps: usize,
    end: u64,
}
struct Counted(File, Rc<Cell<Counts>>);
impl Read for Counted {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut counts = self.1.get();
        let from = self.0.stream_position()?;
        let n = self.0.read(out)?;
        counts.reads += 1;
        counts.bytes += n;
        // Up to the framing between two records is no jump.
        counts.jumps += usize::from(from.wrapping_sub(counts.end) > 200);
        counts.end = from + n as u64;
        self.1.set(counts);
        Ok(n)
    }
}
impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

/// Records of eight writers, one after the other in time, in the first file output.
fn write(path: WritePath, dir: &Path) {
    let ring = Retention::ring(256 << 20);
    let mut builder = Logger::builder()
        .budget(
            Budget::new()
                .memory_bytes(256 << 20)
                .sync_every(Duration::from_millis(100))
                .drop_deadline(Duration::from_secs(5))
                .io_threads(1 + usize::from(path == WritePath::Dispatched))
                .writer_quota(WriterQuota::small(1024, BYTES)),
        )
        .file_output(dir.join("0"), ring)
        .channel_with::<[u8]>("x", ChannelOptions::new().outputs(&[0]));
    std::fs::create_dir(dir.join("0")).unwrap();
    if path == WritePath::Dispatched {
        std::fs::create_dir(dir.join("1")).unwrap();
        builder = builder.file_output(dir.join("1"), ring);
    }
    for w in 0..WRITERS {
        builder = builder.writer(&format!("w{w}"));
    }
    let logger = builder.start().unwrap();
    assert_eq!(logger.health().write_path, path);
    let channel = logger.channel::<[u8]>("x").unwrap();
    let mut writers: Vec<_> = (0..WRITERS)
        .map(|w| logger.take_writer(&format!("w{w}")).unwrap())
        .collect();
    for n in 0..WRITERS * EACH {
        let writer = &mut writers[n % WRITERS];
        // A microsecond apart, however fast this machine is.
        let at = n as u64 * 1000;
        while let Err(e) = writer.try_log_at(channel, &[n as u8; BYTES][..], at, at as i64) {
            assert!(matches!(e, LogError::Capacity), "{e:?}");
            std::thread::yield_now();
        }
    }
    drop(writers);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(20)).unwrap() else {
        panic!("not closed");
    };
    assert!(report.is_success(), "{report:?}");
}

/// What a query for every record reads.
fn read(dir: &Path) -> Counts {
    let only = |dir: &Path| {
        let mut found = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
        let first = found.next().unwrap();
        assert!(found.next().is_none(), "{} holds one entry", dir.display());
        first
    };
    let session = only(&dir.join("0"));
    let id = u128::from_str_radix(session.file_name().unwrap().to_str().unwrap(), 16).unwrap();
    let name = |p: &Path| {
        p.file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
    };
    let mut segments: Vec<_> = std::fs::read_dir(only(&session))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    segments.sort_by_key(|p| name(p));
    let mib = 1 << 20;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 132 * mib,
            input_bytes: mib,
            raw_bytes: 0,
            output_bytes: mib,
            external_bytes: 128 * mib,
            control_bytes: mib,
            worker_bytes: mib,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 1,
                slot_bytes: 1,
                important_slots: 0,
            },
            raw: None,
        }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&PlatformCapabilities::default())
    .unwrap();
    let limits = QueryConfig {
        max_loss_reports: 0,
        max_segments: segments.len(),
        max_records: WRITERS * EACH,
        max_record_bytes: mib,
        max_source_bytes: 1 << 30,
        max_payload_bytes: 4096,
        max_metadata_bytes: 4096,
        producers: WRITERS,
        page_records: 1000,
        page_bytes: mib,
        inline_bytes: BYTES,
        blob_read_bytes: 4096,
        read_bytes: 1 << 30,
    };
    let channels = vec![StorageChannel {
        channel: ChannelConfig::new(1, 0, 1),
        topic: "x".into(),
        payload_encoding: "opaque".into(),
        schema: None,
    }];
    let counts: Vec<_> = segments.iter().map(|_| Rc::new(Cell::default())).collect();
    let (budget, cancel) = (QueryBudget::new(&plan), AtomicBool::new(false));
    let sources = segments
        .iter()
        .zip(&counts)
        .map(|(path, counts)| {
            let file = File::open(path).unwrap();
            let len = file.metadata().unwrap().len();
            QuerySource::active(Counted(file, counts.clone()), name(path), 1, len)
        })
        .collect();
    let mut all = Snapshot::new(&budget, id, channels, sources, limits, 0, 100, &cancel).unwrap();
    counts.iter().for_each(|c| c.set(Counts::default()));
    let query = Query {
        basis: TimeBasis::Mono,
        from: 0,
        to: i128::from(u64::MAX),
        channel: None,
        minimum_level: Level::Trace,
    };
    let (mut next, mut n) = (Some(all.start(query, 0, &cancel).unwrap()), 0);
    while let Some(at) = next {
        let page = all.page(&at, 0, &cancel).unwrap();
        for r in page.records {
            assert_eq!(r.record.metadata.mono_ns, n as u64 * 1000);
            assert_eq!(page.inline(r).unwrap(), [n as u8; BYTES]);
            n += 1;
        }
        next = page.next;
    }
    assert_eq!(n, WRITERS * EACH);
    counts.iter().fold(Counts::default(), |all, c| Counts {
        reads: all.reads + c.get().reads,
        bytes: all.bytes + c.get().bytes,
        jumps: all.jumps + c.get().jumps,
        end: 0,
    })
}

/// Of 96,000 records, a reader that did not follow the order of the file took at
/// least 2,900 jumps on the direct path and 4,200 over the dispatcher. One that does
/// takes about 100 and 900.
#[test]
fn a_query_reads_the_files_of_several_writers_in_their_order() {
    let records = WRITERS * EACH;
    for (name, path, most) in [
        ("direct", WritePath::Direct, records / 100),
        ("dispatched", WritePath::Dispatched, records / 30),
    ] {
        let temp = Temp::new(name);
        write(path, &temp.0);
        let Counts {
            reads,
            bytes,
            jumps,
            ..
        } = read(&temp.0);
        println!("{name}: {reads} reads, {jumps} jumps, {bytes} bytes");
        assert!(jumps < most, "{name}: {jumps} jumps in {reads} reads");
        // Many small reads in order are no jumps, and cost all the same.
        assert!(reads < records / 20, "{name}: {reads} reads");
        assert!(bytes < records * 3 * BYTES, "{name}: {bytes} bytes");
    }
}
