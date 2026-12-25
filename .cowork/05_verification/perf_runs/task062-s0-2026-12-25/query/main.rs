// q FILE... : open the files of one session as a snapshot, then page a full and a narrow time range
use dot_logger::{capture::*, config::*, platform::*, query::*, replay::*, storage::*};
use dot_logger_client::Cancellation;
use std::{fs::File, io::{Read, Seek, SeekFrom}, os::unix::fs::FileExt};
/// CACHE=0: the plain file, as `open_snapshot` uses it. CACHE=n: keep the last n-byte window, seek without a system call.
struct Win { f: File, len: u64, pos: u64, at: u64, buf: Vec<u8>, cap: usize }
impl Seek for Win {
    fn seek(&mut self, s: SeekFrom) -> std::io::Result<u64> {
        if self.cap == 0 { return self.f.seek(s) }
        self.pos = match s { SeekFrom::Start(n) => n, SeekFrom::End(d) => self.len.checked_add_signed(d).unwrap(), SeekFrom::Current(d) => self.pos.checked_add_signed(d).unwrap() };
        Ok(self.pos)
    }
}
impl Read for Win {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.cap == 0 { return self.f.read(out) }
        if out.len() >= self.cap { let n = self.f.read_at(out, self.pos)?; self.pos += n as u64; return Ok(n) }
        if self.pos < self.at || self.pos >= self.at + self.buf.len() as u64 {
            self.buf.resize(self.cap, 0);
            let n = self.f.read_at(&mut self.buf, self.pos)?;
            self.buf.truncate(n); self.at = self.pos;
        }
        let have = &self.buf[(self.pos - self.at) as usize..];
        let n = have.len().min(out.len());
        out[..n].copy_from_slice(&have[..n]); self.pos += n as u64; Ok(n)
    }
}
use std::time::Instant;
fn main() {
    let paths: Vec<_> = std::env::args().skip(1).collect();
    let head = std::fs::read(&paths[0]).unwrap();
    let at = head.windows(10).position(|w| w == b"session_id").unwrap() + 14;
    let session = u128::from_str_radix(std::str::from_utf8(&head[at..at + 32]).unwrap(), 16).unwrap();
    let bytes: u64 = paths.iter().map(|p| std::fs::metadata(p).unwrap().len()).sum();
    drop(head);
    // EVICT=1: drop the files from the page cache before each phase (the first file was just read).
    let evicting = std::env::var_os("EVICT").is_some();
    let evict = || if evicting { for p in &paths { let s = std::process::Command::new("dd").args([&format!("if={p}"), "iflag=nocache", "count=0", "status=none"]).status().unwrap(); assert!(s.success()); } };
    evict();
    let ext = 3usize << 30;
    let mib = 1 << 20;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget { total_bytes: ext + 4 * mib, input_bytes: mib, raw_bytes: 0, output_bytes: mib, external_bytes: ext, control_bytes: mib, worker_bytes: mib },
        producers: vec![ProducerQuota { small: PoolQuota { slots: 1, slot_bytes: 1, important_slots: 0 }, raw: None }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig { count: 1, stack_bytes: 4096, cpu_ids: vec![], affinity: Requirement::Optional },
        capabilities: vec![],
    }).validate(&PlatformCapabilities::default()).unwrap();
    let limits = QueryConfig { max_loss_reports: 0, max_segments: 1024, max_records: 5_000_000, max_record_bytes: 1 << 20, max_source_bytes: 1 << 30, max_payload_bytes: 65536, max_metadata_bytes: 65536, producers: 1,
        page_records: 1000, page_bytes: 1 << 20, inline_bytes: 4096, blob_read_bytes: 65536, read_bytes: 64 << 30 };
    let cap: usize = std::env::var("CACHE").map_or(0, |v| v.parse().unwrap());
    let sources = paths.iter().map(|p| { let s = std::path::Path::new(p).file_stem().unwrap().to_str().unwrap().parse().unwrap(); let f = File::open(p).unwrap(); let len = f.metadata().unwrap().len(); QuerySource::active(Win { f, len, pos: 0, at: 0, buf: vec![], cap }, s, 1, len) }).collect();
    let channels = vec![StorageChannel { channel: ChannelConfig::new(1, 0x54485200000000000000000000000001, 1), topic: "tp/rec".into(), payload_encoding: "thr-small".into(), schema: None }];
    let cancel = Cancellation::new();
    let budget = QueryBudget::new(&plan);
    let t = Instant::now();
    let mut s = Snapshot::new(&budget, session, channels, sources, limits, 0, u64::MAX, cancel.as_atomic()).unwrap();
    let open = t.elapsed().as_secs_f64();
    let summing = std::env::var_os("SUM").is_some(); let mut sum = 0xcbf29ce484222325u64; // SUM=1: also hash every payload
    let mut run = |from: i128, to: i128| {
        evict();
        let t = Instant::now();
        let q = Query { basis: TimeBasis::Mono, from, to, channel: None, minimum_level: Level::Trace };
        let mut c = Some(s.start(q, 0, cancel.as_atomic()).unwrap());
        let (mut n, mut lo, mut hi) = (0u64, u64::MAX, 0u64);
        while let Some(cur) = c { let p = s.page(&cur, 0, cancel.as_atomic()).unwrap(); n += p.records.len() as u64; if summing { for r in p.records { for b in p.inline(r).unwrap() { sum = (sum ^ u64::from(*b)).wrapping_mul(0x100000001b3); } } } for r in p.records { lo = lo.min(r.record.metadata.mono_ns); hi = hi.max(r.record.metadata.mono_ns); } c = p.next; }
        (t.elapsed().as_secs_f64(), n, lo, hi)
    };
    let (all, n, lo, hi) = run(0, i128::from(u64::MAX));
    let mid = i128::from(lo + (hi - lo) / 2);
    let (narrow, k, ..) = run(mid, mid + 1_000_000);
    if summing { println!("  payload hash {sum:016x}"); }
    // Replay as fast as it goes: the clock is always past the next record.
    let q = Query { basis: TimeBasis::Mono, from: i128::from(lo), to: i128::from(hi) + 1, channel: None, minimum_level: Level::Trace };
    let mut r = Replay::new(s, q, Speed::new(u32::MAX, 1).unwrap(), 0, cancel.as_atomic()).unwrap();
    evict();
    let t = Instant::now();
    let (mut now, mut played) = (0u64, 0u64);
    loop {
        now += 1_000_000_000;
        match r.poll(now, true, cancel.as_atomic()).unwrap() { ReplayPoll::Ready(_) => played += 1, ReplayPoll::End => break, _ => {} }
    }
    let replay = t.elapsed().as_secs_f64();
    // The same replay again with every poll timed: how long one call can hold its caller.
    evict();
    r.seek(lo, now, cancel.as_atomic()).unwrap();
    let mut ns = Vec::with_capacity(played as usize + 1);
    loop {
        now += 1_000_000_000;
        let t = Instant::now();
        let end = matches!(r.poll(now, true, cancel.as_atomic()).unwrap(), ReplayPoll::End);
        ns.push(t.elapsed().as_nanos() as u64);
        if end { break }
    }
    ns.sort_unstable();
    let at = |q: f64| ns[((ns.len() - 1) as f64 * q) as usize] as f64 / 1e3;
    println!("  poll us: p50 {:.2} p99 {:.2} p99.9 {:.1} max {:.1} | over 100 us: {}", at(0.5), at(0.99), at(0.999), at(1.0), ns.iter().filter(|&&n| n > 100_000).count());
    println!("  replay {played} records {replay:.3} s ({:.0} ns/rec)", replay * 1e9 / played as f64);
    println!("{} files {:.0} MB {n} records | open {open:.3} s ({:.0} ns/rec, {:.0} MB/s) | all pages {all:.3} s ({:.0} ns/rec) | 1 ms range: {k} records {narrow:.4} s", paths.len(), bytes as f64 / 1e6, open * 1e9 / n as f64, bytes as f64 / 1e6 / open, all * 1e9 / n as f64);
}
