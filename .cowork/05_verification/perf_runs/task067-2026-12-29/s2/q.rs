// q DIR PRODUCERS CHANNELS [FILES_PER_OUTPUT]: open, full pages, 1 ms range, one channel, replay, over every file `gen` wrote
// SUM=1 prints an order-sensitive hash of all records instead of times. EVICT=1 drops the page cache before each phase.
use dot_logger::{capture::*, config::*, platform::*, query::*, replay::*, storage::*};
use std::{cell::Cell, fs::File, io::{Read, Seek, SeekFrom}, path::PathBuf, rc::Rc, sync::atomic::AtomicBool, time::Instant};
struct Count(File, Rc<Cell<(u64, u64)>>);
impl Read for Count { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.0.read(b)?; let c = self.1.get(); self.1.set((c.0 + 1, c.1 + n as u64)); Ok(n) } }
impl Seek for Count { fn seek(&mut self, s: SeekFrom) -> std::io::Result<u64> { self.0.seek(s) } }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (producers, nch): (usize, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let limit: u64 = a.get(3).map_or(u64::MAX, |v| v.parse().unwrap());
    let mut files: Vec<(u64, u32, PathBuf)> = vec![]; let mut session = 0;
    for o in std::fs::read_dir(&a[0]).unwrap() { for s in std::fs::read_dir(o.unwrap().path()).unwrap() { let s = s.unwrap(); session = u128::from_str_radix(s.file_name().to_str().unwrap(), 16).unwrap();
        for t in std::fs::read_dir(s.path()).unwrap() { let t = t.unwrap(); let target = t.file_name().to_str().unwrap().parse().unwrap();
            for f in std::fs::read_dir(t.path()).unwrap() { let p = f.unwrap().path(); let seq: u64 = p.file_stem().unwrap().to_str().unwrap().parse().unwrap(); if seq < limit { files.push((seq, target, p)) } } } } }
    files.sort();
    let bytes: u64 = files.iter().map(|f| f.2.metadata().unwrap().len()).sum();
    let evict = || if std::env::var_os("EVICT").is_some() { for f in &files { assert!(std::process::Command::new("dd").args([&format!("if={}", f.2.display()), "iflag=nocache", "count=0", "status=none"]).status().unwrap().success()); } };
    let (ext, mib) = (3usize << 30, 1 << 20);
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget { total_bytes: ext + 4 * mib, input_bytes: mib, raw_bytes: 0, output_bytes: mib, external_bytes: ext, control_bytes: mib, worker_bytes: mib },
        producers: vec![ProducerQuota { small: PoolQuota { slots: 1, slot_bytes: 1, important_slots: 0 }, raw: None }],
        importance: ImportancePolicy::TreatEqually, workers: WorkerThreadingConfig { count: 1, stack_bytes: 4096, cpu_ids: vec![], affinity: Requirement::Optional }, capabilities: vec![],
    }).validate(&PlatformCapabilities::default()).unwrap();
    let limits = QueryConfig { max_loss_reports: 0, max_segments: 1024, max_records: 4_000_000, max_record_bytes: 1 << 20, max_source_bytes: 1 << 30, max_payload_bytes: 65536, max_metadata_bytes: 65536, producers,
        page_records: 1000, page_bytes: 1 << 20, inline_bytes: std::env::var("INLINE").map_or(4096, |v| v.parse().unwrap()), blob_read_bytes: 65536, read_bytes: 64 << 30 };
    let channels: Vec<_> = (0..nch).map(|c| StorageChannel { channel: ChannelConfig::new(c + 1, 0x4142, 1), topic: format!("t{c}"), payload_encoding: "ab".into(), schema: None }).collect();
    let real = std::env::var_os("REAL").is_some(); let basis = if real { TimeBasis::Real } else { TimeBasis::Mono };
    let io = Rc::new(Cell::new((0, 0)));
    let cancel = AtomicBool::new(false); let budget = QueryBudget::new(&plan);
    evict();
    let sources = files.iter().map(|f| QuerySource::active(Count(File::open(&f.2).unwrap(), io.clone()), f.0, 1, f.2.metadata().unwrap().len()).expect_target(f.1)).collect();
    let t = Instant::now();
    let mut s = Snapshot::new(&budget, session, channels, sources, limits, 0, u64::MAX, &cancel).unwrap();
    let open = t.elapsed().as_secs_f64();
    let sum = std::env::var_os("SUM").is_some(); let mut hash = 0xcbf29ce484222325u64;
    let mut run = |name: &str, from: i128, to: i128, channel: Option<u32>| {
        evict(); io.set((0, 0)); let t = Instant::now();
        let mut c = Some(s.start(Query { basis: basis, from, to, channel, minimum_level: Level::Trace }, 0, &cancel).unwrap());
        let (mut n, mut lo, mut hi) = (0u64, u64::MAX, 0u64);
        while let Some(cur) = c { let p = s.page(&cur, 0, &cancel).unwrap(); n += p.records.len() as u64;
            for r in p.records { let m = if real { r.record.metadata.real_ns as u64 } else { r.record.metadata.mono_ns }; lo = lo.min(m); hi = hi.max(m);
                if sum { let mut add = |v: u64| hash = (hash ^ v).wrapping_mul(0x100000001b3); add(m); add(r.record.receipt.accepted_seq); if let Some(b) = p.inline(r) { for b in b { add(*b as u64) } } } }
            c = p.next; }
        let t = t.elapsed().as_secs_f64(); let (r, b) = io.get();
        if !sum { println!("{name:8} {n:8} rec {t:8.4} s {:6.0} ns/rec  reads/rec {:.3} bytes/rec {:.0}", t * 1e9 / n as f64, r as f64 / n as f64, b as f64 / n as f64); }
        (n, lo, hi)
    };
    let (n, lo, hi) = run("all", 0, i128::from(i64::MAX), None);
    let mid = i128::from(lo + (hi - lo) / 2);
    run("1ms", mid, mid + 1_000_000, None);
    if nch > 1 { run("channel", 0, i128::from(i64::MAX), Some(1)); }
    if real { if sum { println!("records {n} hash {hash:016x}"); } return }
    let q = Query { basis: basis, from: i128::from(lo), to: i128::from(hi) + 1, channel: None, minimum_level: Level::Trace };
    let mut r = Replay::new(s, q, Speed::new(u32::MAX, 1).unwrap(), 0, &cancel).unwrap();
    evict(); io.set((0, 0)); let mut ns = Vec::with_capacity(n as usize + 1); let mut now = 0u64; let t = Instant::now();
    loop { now += 1_000_000_000; let t = Instant::now(); let end = match r.poll(now, true, &cancel).unwrap() {
            ReplayPoll::Ready(f) => { if sum { if let ReplayPayload::Inline(b) = f.payload { for b in b { hash = (hash ^ *b as u64).wrapping_mul(0x100000001b3) } } } false } ReplayPoll::End => true, _ => false };
        ns.push(t.elapsed().as_nanos() as u64); if end { break } }
    let t = t.elapsed().as_secs_f64();
    if sum { println!("records {n} hash {hash:016x}"); return }
    ns.sort_unstable(); let at = |q: f64| ns[((ns.len() - 1) as f64 * q) as usize] as f64 / 1e3;
    println!("replay   {n:8} rec {t:8.4} s {:6.0} ns/rec  reads/rec {:.3}  poll us p50 {:.2} p99 {:.2} p99.9 {:.1} max {:.0}", t * 1e9 / n as f64, io.get().0 as f64 / n as f64, at(0.5), at(0.99), at(0.999), at(1.0));
    println!("open     {n:8} rec {open:8.4} s {:6.0} ns/rec  {} files {:.0} MB", open * 1e9 / n as f64, files.len(), bytes as f64 / 1e6);
}
