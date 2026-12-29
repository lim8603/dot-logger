//! What a record costs to write and to read back, as one JSON line of numbers.
//! `scripts/check-slowdown.py` builds this against two versions of dot-logger, so
//! it may use only API that both have.
//!
//! `write DIR WRITERS FILES IO_THREADS BYTES RATE SECONDS`: every writer logs RATE
//! records a second, a burst each millisecond.
//! `calls DIR WRITERS FILES IO_THREADS BYTES COUNT`: how long one call takes, one
//! each 11 us.
//! `read DIR WRITERS FILES cold|warm`: a full query and a replay of what `write` left.
use dot_logger::{capture::*, config::*, logger::*, platform::*, query::*, replay::*, storage::*};
use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

const SCHEMA: u128 = 0x4142;
/// The part of a run that is not counted: buffers are touched, files opened.
const WARM_UP: Duration = Duration::from_millis(250);

struct Bytes(Vec<u8>);
impl Record for Bytes {
    const SCHEMA: Schema = Schema::new(SCHEMA, 1, "ab");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        out.get_mut(..self.0.len())
            .ok_or(EncodeError)?
            .copy_from_slice(&self.0);
        Ok(self.0.len())
    }
}

#[derive(Clone, Copy)]
enum Event {
    Cycles = 0,
    Instructions = 1,
}
#[derive(Clone, Copy, PartialEq)]
enum Of {
    ThisThread,
    /// This thread and every thread started after the counter.
    Process,
}
/// A hardware counter, kernel included.
struct Counter(i32);
impl Counter {
    fn new(event: Event, of: Of) -> Self {
        // perf_event_attr: type (0, hardware) and size, config, ..., flags (bit 1: inherit).
        let mut attr = [0u64; 16];
        attr[0] = if cfg!(target_endian = "little") {
            128 << 32
        } else {
            128
        };
        attr[1] = event as u64;
        attr[5] = u64::from(of == Of::Process) << 1;
        // SAFETY: `attr` is a perf_event_attr of the size it names.
        let fd = unsafe { libc::syscall(libc::SYS_perf_event_open, attr.as_ptr(), 0, -1, -1, 0) };
        assert!(
            fd >= 0,
            "no hardware counters: {}",
            std::io::Error::last_os_error()
        );
        Self(fd as i32)
    }
    fn read(&self) -> u64 {
        let mut value = 0u64;
        loop {
            // SAFETY: eight bytes are read into `value`.
            if unsafe { libc::read(self.0, (&raw mut value).cast(), 8) } == 8 {
                return value;
            }
            let error = std::io::Error::last_os_error();
            assert!(
                error.kind() == std::io::ErrorKind::Interrupted,
                "counter: {error}"
            );
        }
    }
}
impl Drop for Counter {
    fn drop(&mut self) {
        // SAFETY: the descriptor is this counter's own and used no more.
        unsafe { libc::close(self.0) };
    }
}

struct Shape {
    writers: usize,
    files: usize,
    io_threads: usize,
    bytes: usize,
}
fn topic(file: usize) -> String {
    format!("t{file}")
}
fn start(dir: &str, shape: &Shape) -> Logger {
    let slots = if shape.bytes > 1024 { 1024 } else { 16384 } / shape.writers;
    let mut b = Logger::builder().budget(
        Budget::new()
            .memory_bytes(512 << 20)
            .sync_every(Duration::from_millis(100))
            .drop_deadline(Duration::from_secs(5))
            .io_threads(shape.io_threads)
            .writer_quota(WriterQuota::small(slots, shape.bytes)),
    );
    for f in 0..shape.files {
        let dir = format!("{dir}/o{f}");
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("o{f}");
        b = b
            .file_output_named(&name, dir, Retention::ring(4 << 30))
            .channel_with::<Bytes>(&topic(f), ChannelOptions::new().outputs_named(&[&name]));
    }
    for w in 0..shape.writers {
        b = b.writer(&format!("w{w}"));
    }
    b.start().unwrap()
}
fn stop(logger: Logger) {
    assert!(
        logger
            .shutdown(Duration::from_secs(20))
            .unwrap()
            .is_success()
    );
}
fn payload(bytes: usize) -> Bytes {
    Bytes((0..bytes).map(|i| (i * 7) as u8).collect())
}
fn sleep_until(due: Instant) {
    std::thread::sleep(due.saturating_duration_since(Instant::now()));
}

fn write(dir: &str, shape: &Shape, rate: u64, length: Duration) {
    let process = [Event::Cycles, Event::Instructions].map(|e| Counter::new(e, Of::Process));
    let logger = start(dir, shape);
    // Fewer than one a millisecond: single records, further apart.
    let burst = (rate / 1000).max(1);
    let tick = Duration::from_nanos(1_000_000_000 * burst / rate);
    let bursts = length.as_nanos() as u64 / tick.as_nanos() as u64;
    let (sent, refused) = (AtomicU64::new(0), AtomicU64::new(0));
    let begin = Instant::now() + Duration::from_millis(20);
    let mut total = (0, 0, 0);
    let mut own = (0, 0, 0);
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..shape.writers)
            .map(|w| {
                let channel = logger.channel::<Bytes>(&topic(w % shape.files)).unwrap();
                let mut writer = logger.take_writer(&format!("w{w}")).unwrap();
                let (sent, refused) = (&sent, &refused);
                s.spawn(move || {
                    let counters = [Event::Cycles, Event::Instructions]
                        .map(|e| Counter::new(e, Of::ThisThread));
                    let mut record = payload(shape.bytes);
                    let mut spent = (0, 0, 0);
                    for k in 0..bursts {
                        sleep_until(begin + tick * k as u32);
                        let before = (counters[0].read(), counters[1].read());
                        for i in 0..burst {
                            record.0[..8].copy_from_slice(&(k * burst + i).to_le_bytes());
                            if writer.try_log(channel, &record).is_err() {
                                refused.fetch_add(1, Relaxed);
                            }
                        }
                        if tick * k as u32 >= WARM_UP {
                            spent.0 += counters[0].read() - before.0;
                            spent.1 += counters[1].read() - before.1;
                            spent.2 += burst;
                        }
                        sent.fetch_add(burst, Relaxed);
                    }
                    spent
                })
            })
            .collect();
        let now = || (process[0].read(), process[1].read(), sent.load(Relaxed));
        sleep_until(begin + WARM_UP);
        let from = now();
        sleep_until(begin + length - Duration::from_millis(50));
        let to = now();
        total = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
        for t in threads {
            let spent = t.join().unwrap();
            own = (own.0 + spent.0, own.1 + spent.1, own.2 + spent.2);
        }
    });
    stop(logger);
    assert!(total.2 > 0 && own.2 > 0, "nothing was counted");
    let per = |v: u64, n: u64| v as f64 / n as f64;
    println!(
        "{{\"records\":{},\"refused\":{},\"instructions\":{:.1},\"cycles\":{:.1},\"caller_cycles\":{:.1},\"caller_instructions\":{:.1}}}",
        sent.into_inner(),
        refused.into_inner(),
        per(total.1, total.2),
        per(total.0, total.2),
        per(own.0, own.2),
        per(own.1, own.2)
    );
}

fn calls(dir: &str, shape: &Shape, count: usize) {
    let logger = start(dir, shape);
    let channel = logger.channel::<Bytes>(&topic(0)).unwrap();
    let mut writer = logger.take_writer("w0").unwrap();
    let (record, mut ns, mut refused) = (payload(shape.bytes), Vec::with_capacity(count), 0);
    let warm = WARM_UP.as_micros() as usize / 11;
    let mut due = Instant::now();
    for i in 0..warm + count {
        due += Duration::from_micros(11);
        // The core stays awake: a call from sleep measures the machine.
        while Instant::now() < due {
            std::hint::spin_loop();
        }
        let from = Instant::now();
        let refusal = writer.try_log(channel, &record).is_err();
        let took = from.elapsed().as_nanos() as u64;
        refused += u64::from(refusal);
        if i >= warm {
            ns.push(took);
        }
    }
    drop(writer);
    stop(logger);
    let at = quantiles(ns);
    println!(
        "{{\"records\":{},\"refused\":{refused},\"p50\":{},\"p99\":{},\"p999\":{}}}",
        warm + count,
        at(0.5),
        at(0.99),
        at(0.999)
    );
}
fn quantiles(mut ns: Vec<u64>) -> impl Fn(f64) -> u64 {
    ns.sort_unstable();
    move |q| ns[((ns.len() - 1) as f64 * q) as usize]
}

/// Counts the reads of a file and their bytes.
struct Counted(File, Rc<Cell<(u64, u64)>>);
impl Read for Counted {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(out)?;
        let (reads, bytes) = self.1.get();
        self.1.set((reads + 1, bytes + n as u64));
        Ok(n)
    }
}
impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.0.seek(to)
    }
}
struct Segment {
    seq: u64,
    target: u32,
    path: PathBuf,
}
fn children(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path())
}
fn name(path: &Path) -> &str {
    path.file_stem().unwrap().to_str().unwrap()
}
/// `DIR/output/session/target/seq.mcap`
fn segments(dir: &str) -> (u128, Vec<Segment>) {
    let (mut session, mut found) = (0, vec![]);
    for s in children(Path::new(dir)).flat_map(|o| children(&o).collect::<Vec<_>>()) {
        session = u128::from_str_radix(name(&s), 16).unwrap();
        for t in children(&s) {
            let target = name(&t).parse().unwrap();
            found.extend(children(&t).map(|path| Segment {
                seq: name(&path).parse().unwrap(),
                target,
                path,
            }));
        }
    }
    found.sort_by_key(|f| (f.seq, f.target));
    (session, found)
}
fn forget(files: &[Segment]) {
    for f in files {
        let file = File::open(&f.path).unwrap();
        file.sync_all().unwrap();
        // SAFETY: only the page cache of an open file is concerned.
        let done =
            unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        assert_eq!(done, 0);
    }
}
fn read(dir: &str, writers: usize, outputs: usize, cold: bool) {
    let (session, files) = segments(dir);
    let (large, mib) = (3usize << 30, 1 << 20);
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: large + 4 * mib,
            input_bytes: mib,
            raw_bytes: 0,
            output_bytes: mib,
            external_bytes: large,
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
        max_segments: 1024,
        max_records: 4_000_000,
        max_record_bytes: 1 << 20,
        max_source_bytes: 1 << 30,
        max_payload_bytes: 65536,
        max_metadata_bytes: 65536,
        producers: writers,
        page_records: 1000,
        page_bytes: 1 << 20,
        inline_bytes: 4096,
        blob_read_bytes: 65536,
        read_bytes: 64 << 30,
    };
    let channels = (0..outputs)
        .map(|c| StorageChannel {
            channel: ChannelConfig::new(c as u32 + 1, SCHEMA, 1),
            topic: topic(c),
            payload_encoding: "ab".into(),
            schema: None,
        })
        .collect();
    let io = Rc::new(Cell::new((0, 0)));
    let begin = || {
        if cold {
            forget(&files);
        }
        io.set((0, 0));
        Instant::now()
    };
    let (cancel, budget) = (AtomicBool::new(false), QueryBudget::new(&plan));
    let from = begin();
    let sources = files
        .iter()
        .map(|f| {
            let file = File::open(&f.path).unwrap();
            let len = file.metadata().unwrap().len();
            QuerySource::active(Counted(file, io.clone()), f.seq, 1, len).expect_target(f.target)
        })
        .collect();
    let mut snapshot = Snapshot::new(
        &budget,
        session,
        channels,
        sources,
        limits,
        0,
        u64::MAX,
        &cancel,
    )
    .unwrap();
    let open = from.elapsed();

    let query = Query {
        basis: TimeBasis::Mono,
        from: 0,
        to: i128::from(i64::MAX),
        channel: None,
        minimum_level: Level::Trace,
    };
    let from = begin();
    let (mut records, mut first, mut last) = (0u64, u64::MAX, 0);
    let mut cursor = Some(snapshot.start(query, 0, &cancel).unwrap());
    while let Some(at) = cursor {
        let page = snapshot.page(&at, 0, &cancel).unwrap();
        records += page.records.len() as u64;
        for r in page.records {
            first = first.min(r.record.metadata.mono_ns);
            last = last.max(r.record.metadata.mono_ns);
        }
        cursor = page.next;
    }
    let (all, (reads, bytes)) = (from.elapsed(), io.get());

    let query = Query {
        from: first.into(),
        to: i128::from(last) + 1,
        ..query
    };
    let speed = Speed::new(u32::MAX, 1).unwrap();
    let mut replay = Replay::new(snapshot, query, speed, 0, &cancel).unwrap();
    let mut polls = Vec::with_capacity(records as usize + 1);
    let (mut now, mut replayed) = (0, 0);
    let from = begin();
    loop {
        now += 1_000_000_000;
        let call = Instant::now();
        let end = match replay.poll(now, true, &cancel).unwrap() {
            ReplayPoll::Ready(_) => {
                replayed += 1;
                false
            }
            ReplayPoll::End => true,
            _ => false,
        };
        polls.push(call.elapsed().as_nanos() as u64);
        if end {
            break;
        }
    }
    let replay = from.elapsed();
    assert!(
        records > 0 && records == replayed,
        "{records} read, {replayed} replayed"
    );
    let per = |v: f64| v / records as f64;
    println!(
        "{{\"records\":{records},\"open_ns\":{:.1},\"query_ns\":{:.1},\"reads\":{:.5},\"bytes\":{:.1},\"replay_ns\":{:.1},\"poll_p99\":{}}}",
        per(open.as_nanos() as f64),
        per(all.as_nanos() as f64),
        per(reads as f64),
        per(bytes as f64),
        per(replay.as_nanos() as f64),
        quantiles(polls)(0.99)
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let shape = || Shape {
        writers: n(2),
        files: n(3),
        io_threads: n(4),
        bytes: n(5),
    };
    match a[0].as_str() {
        "write" => write(
            &a[1],
            &shape(),
            n(6) as u64,
            Duration::from_secs_f64(a[7].parse().unwrap()),
        ),
        "calls" => calls(&a[1], &shape(), n(6)),
        "read" => read(&a[1], n(2), n(3), a[4] == "cold"),
        other => panic!("unknown mode {other}"),
    }
}
