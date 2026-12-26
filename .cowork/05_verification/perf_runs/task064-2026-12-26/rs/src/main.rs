use dot_logger::logger::*;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
struct Payload(Msg);
impl Payload {
    fn new() -> Self { let mut b = [0; 256]; for (i, x) in b.iter_mut().enumerate() { *x = b'a' + (i % 26) as u8; } Self(Msg(b)) }
    fn next(&mut self, mut i: u64) -> &Msg { for k in (0..8).rev() { self.0.0[k] = b'0' + (i % 10) as u8; i /= 10; } &self.0 }
}
/// CPU time in seconds (100 Hz ticks) and peak memory in MiB of this process.
fn used() -> (f64, u64) {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let ticks: u64 = stat.rsplit(')').next().unwrap().split_whitespace().skip(11).take(2).map(|t| t.parse::<u64>().unwrap()).sum();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).unwrap();
    (ticks as f64 / 100.0, peak.split_whitespace().next().unwrap().parse::<u64>().unwrap() / 1024)
}
/// Counts the cycles of this thread, kernel included, or nothing where perf is not allowed (perf_event_attr: type, size, config).
fn cycles() -> impl FnMut() -> u64 {
    let mut attr = [0u32; 32]; attr[1] = 128;
    let f = unsafe { libc::syscall(libc::SYS_perf_event_open, attr.as_ptr(), 0, -1, -1, 0) } as i32;
    move || { let mut v = 0u64; if f >= 0 && unsafe { libc::read(f, (&raw mut v).cast(), 8) } == 8 { v } else { 0 } }
}
/// fsync the log (a file, or a folder's files) and the folder that names it.
fn durable(path: &std::path::Path) {
    if path.is_dir() { for e in std::fs::read_dir(path).unwrap() { durable(&e.unwrap().path()); } }
    std::fs::File::open(path).unwrap().sync_all().unwrap();
}
fn bench(name: &str, a: &[String], mut log: impl FnMut(&Msg) -> u64, done: impl FnOnce(u64)) {
    let mut p = Payload::new();
    let mut retries = 0;
    for i in 0..2000 { retries += log(p.next(i)); }
    let arg: u64 = a[2].parse().unwrap();
    if a[1] == "pace" {
        let cpu = |c| unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(c, &mut t); t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64 };
        let ticks = std::env::var("DUR_S").map_or(3000, |v| 1000 * v.parse::<usize>().unwrap()); let (burst, mut burst_cpu, mut burst_cycles, mut burst_n, mut cyc) = (arg / 1000, 0, 0, 0, cycles()); let mut v = Vec::with_capacity(ticks); let mut i = 0; retries = 0;
        std::thread::sleep(Duration::from_millis(50));
        static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let path = a[3].clone();
        let syncer = (name != "dot-logger").then(|| std::thread::Builder::new().name("syncer".into()).spawn(move || { let f = std::fs::File::open(path).unwrap(); let mut n = 0; while !STOP.load(Ordering::Relaxed) { f.sync_data().unwrap(); n += 1; std::thread::sleep(Duration::from_millis(100)); } n }).unwrap());
        let (p0, c0) = (cpu(libc::CLOCK_PROCESS_CPUTIME_ID), cpu(libc::CLOCK_THREAD_CPUTIME_ID));
        let mut due: libc::timespec = unsafe { std::mem::zeroed() }; unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut due) };
        for k in 0..ticks {
            due.tv_nsec += 1_000_000; if due.tv_nsec >= 1_000_000_000 { due.tv_nsec -= 1_000_000_000; due.tv_sec += 1; }
            unsafe { libc::clock_nanosleep(libc::CLOCK_MONOTONIC, libc::TIMER_ABSTIME, &due, std::ptr::null_mut()) };
            // the cycles are read innermost, and summed over the time cost.py watches the other threads
            let c = cpu(libc::CLOCK_THREAD_CPUTIME_ID); let y = cyc(); let t = Instant::now(); for _ in 0..burst { retries += log(p.next(i)); i += 1; } let e = t.elapsed(); let y = cyc() - y; let c = cpu(libc::CLOCK_THREAD_CPUTIME_ID) - c;
            v.push(e.as_nanos() as u64); if k >= 550 && k < ticks - 450 { burst_cpu += c; burst_cycles += y; burst_n += burst; }
        }
        let c1 = cpu(libc::CLOCK_THREAD_CPUTIME_ID); drop(log); done(i + 2000); STOP.store(true, Ordering::Relaxed); let syncs = syncer.map_or(-1, |s| s.join().unwrap()); let p1 = cpu(libc::CLOCK_PROCESS_CPUTIME_ID); v.sort();
        println!("{{\"logger\":\"{name}\",\"mode\":\"pace\",\"rate\":{arg},\"n\":{i},\"cpu_ns\":{},\"caller_ns\":{},\"burst_cpu_ns\":{burst_cpu},\"burst_cycles\":{burst_cycles},\"burst_n\":{burst_n},\"burst_p50\":{},\"burst_p99\":{},\"burst_max\":{},\"syncs\":{syncs},\"peak_mib\":{},\"records\":{},\"retries\":{retries}}}", p1 - p0, c1 - c0, v[ticks / 2], v[ticks * 99 / 100], v[ticks - 1], used().1, i + 2000);
    } else if a[1] == "lat" {
        let n = if arg >= 1000 { 3000 } else { 200_000 };
        let mut v = Vec::with_capacity(n);
        let mut due = Instant::now() + Duration::from_millis(50);
        for i in 0..n { due += Duration::from_micros(arg); while Instant::now() < due {} let m = p.next(i as u64); let t = Instant::now(); retries += log(m); v.push(t.elapsed().as_nanos() as u64); }
        drop(log); done(n as u64 + 2000); v.sort();
        println!("{{\"logger\":\"{name}\",\"mode\":\"lat\",\"period_us\":{arg},\"n\":{n},\"p50\":{},\"p99\":{},\"p999\":{},\"max\":{},\"records\":{},\"retries\":{retries}}}", v[n / 2], v[n * 99 / 100], v[n * 999 / 1000], v[n - 1], n + 2000);
    } else {
        let t = Instant::now();
        for i in 0..arg { retries += log(p.next(i)); }
        let c = t.elapsed(); drop(log); done(arg + 2000); let f = t.elapsed(); let (cpu, peak) = used(); let p = std::path::Path::new(&a[3]); durable(p); durable_dir(p.parent().unwrap()); let s = t.elapsed();
        println!("{{\"logger\":\"{name}\",\"mode\":\"thr\",\"n\":{arg},\"calls_s\":{:.4},\"file_s\":{:.4},\"durable_s\":{:.4},\"cpu_s\":{cpu:.2},\"peak_mib\":{peak},\"records\":{},\"retries\":{retries}}}", c.as_secs_f64(), f.as_secs_f64(), s.as_secs_f64(), arg + 2000);
    }
}
fn durable_dir(p: &std::path::Path) { std::fs::File::open(p).unwrap().sync_all().unwrap(); }
struct Msg([u8; 256]);
impl Record for Msg {
    const SCHEMA: Schema = Schema::new(77, 1, "msg");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> { out.get_mut(..256).ok_or(EncodeError)?.copy_from_slice(&self.0); Ok(256) }
}
static LINES: AtomicU64 = AtomicU64::new(0);
struct Count(std::fs::File);
impl Write for Count {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.write(b) }
    fn write_all(&mut self, b: &[u8]) -> std::io::Result<()> { self.0.write_all(b)?; LINES.fetch_add(1, Ordering::Release); Ok(()) }
    fn flush(&mut self) -> std::io::Result<()> { self.0.flush() }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[4] == "tracing" {
        let (w, _guard) = tracing_appender::non_blocking::NonBlockingBuilder::default().lossy(false).finish(Count(std::fs::File::create(&a[3]).unwrap()));
        tracing_subscriber::fmt().with_writer(w).with_ansi(false).init();
        bench("tracing", &a, |m| { tracing::info!("{}", std::str::from_utf8(&m.0).unwrap()); 0 }, |n| while LINES.load(Ordering::Acquire) < n { std::thread::sleep(Duration::from_micros(50)); });
        return;
    }
    // The harness settings of the published figures: 16,384 slots, synchronized every 100 ms.
    // TASK-064 changes one of these at a time; unset means the product default.
    let env = |k: &str| std::env::var(k).ok().map(|v| Duration::from_micros(v.parse().unwrap()));
    let mut budget = Budget::new().memory_bytes(512 << 20).sync_every(env("SYNC_US").unwrap_or(Duration::from_millis(100)));
    if let Some(idle) = env("IDLE_US") { budget = budget.idle_wait(idle); }
    if let Some(wait) = env("BATCH_US") { budget = budget.batching(256, wait); }
    let l = Logger::builder().budget(budget.drop_deadline(Duration::from_secs(3)))
        .file_output(&a[3], Retention::ring(4 << 30).reserve(256 << 20)).channel::<Msg>("m").writer_with("w", WriterQuota::small(16384, 256)).start().unwrap();
    let ch = l.channel::<Msg>("m").unwrap();
    let mut w = l.take_writer("w").unwrap();
    bench("dot-logger", &a, move |m| { let mut r = 0; while w.try_log(ch, m).is_err() { r += 1; std::hint::spin_loop(); } r }, |n| {
        match l.shutdown(Duration::from_secs(20)).unwrap() { Shutdown::Closed(r) => { assert!(r.is_success()); assert_eq!(r.core.totals.complete, n); } _ => panic!("not closed") }
    });
}
