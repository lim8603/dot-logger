//! TASK-026: the first dot-probe configuration on the released v0.3.0.
//! p026 plan | run <dir> <seconds> | many <dir> <seconds> <loggers> <ring MiB>
use dot_logger::logger::{EventWindow, Logger, LoggerBuilder, Preset, Retention, Shutdown, Writer, WriterQuota};
use std::path::Path;
use std::time::{Duration, Instant};
const MIB: u64 = 1 << 20;
struct Clean(std::path::PathBuf);
impl Drop for Clean { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn temp(base: &str) -> Clean { let d = Path::new(base).join(format!("p026-{}", std::process::id())); std::fs::create_dir(&d).unwrap(); Clean(d) }
fn window() -> EventWindow { EventWindow::new(Duration::from_secs(30), Duration::from_secs(10)).hold(Duration::from_secs(24 * 3600)).limits(64, 1024 * MIB) }
fn build(dir: &Path, ring: Retention) -> LoggerBuilder {
    Logger::builder().preset(Preset::black_box(100).sync_every(Duration::from_millis(std::env::var("SYNC_MS").map_or(250, |v| v.parse().unwrap())))).file_output(dir, ring)
        .channel::<[u8]>("control/tick").channel::<[u8]>("safety/tick").channel::<[u8]>("robot/power").channel::<[u8]>("robot/event").channel::<[u8]>("robot/log")
        .writer("safety").writer("control").writer_with("general", WriterQuota::small(256, 1024))
}
fn threads() -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir("/proc/self/task").unwrap().map(|e| std::fs::read_to_string(e.unwrap().path().join("comm")).unwrap().trim().into()).collect(); v.sort(); v }
fn status(key: &str) -> u64 { std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with(key)).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap() }
fn cpu() -> f64 { let mut u: libc::rusage = unsafe { std::mem::zeroed() }; unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) }; let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6; s(u.ru_utime) + s(u.ru_stime) }
fn written() -> u64 { std::fs::read_to_string("/sys/block/nvme2n1/stat").unwrap().split_whitespace().nth(6).unwrap().parse::<u64>().unwrap() * 512 }
struct Load { safety: Writer, control: Writer, general: Writer, ch: Vec<dot_logger::logger::Channel<[u8]>>, sent: u64, refused: u64 }
impl Load {
    fn new(l: &Logger) -> Self { Self { safety: l.take_writer("safety").unwrap(), control: l.take_writer("control").unwrap(), general: l.take_writer("general").unwrap(),
        ch: ["control/tick", "safety/tick", "robot/power", "robot/event", "robot/log"].iter().map(|t| l.channel::<[u8]>(t).unwrap()).collect(), sent: 0, refused: 0 } }
    /// One 10 ms tick: safety 100/s of 64 B, control 50/s of 128 B, power 1/s of 64 B, a 200 B log line every 2 s.
    fn tick(&mut self, n: u64) {
        let mut r = vec![self.safety.try_log(self.ch[1], &[1; 64][..]).is_ok()];
        if n % 2 == 0 { r.push(self.control.try_log(self.ch[0], &[2; 128][..]).is_ok()) }
        if n % 100 == 0 { r.push(self.general.try_log(self.ch[2], &[3; 64][..]).is_ok()) }
        if n % 200 == 0 { r.push(self.general.try_log(self.ch[4], &[4; 200][..]).is_ok()) }
        self.sent += r.len() as u64; self.refused += r.iter().filter(|ok| !**ok).count() as u64;
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "plan" => for (name, r) in [("ring 4 GiB", Retention::ring(4096 * MIB)), ("ring 4 GiB + events", Retention::ring(4096 * MIB).events(window())), ("ring 8 GiB + events", Retention::ring(8192 * MIB).events(window())), ("ring 12 GiB + events", Retention::ring(12288 * MIB).events(window())), ("ring 1 GiB + events 1 GiB", Retention::ring(1024 * MIB).events(window()))] {
            match build(Path::new("/"), r).plan() { Ok(p) => println!("{name}: path={:?} required={} total={} quota={:?} sync={:?} warnings={:?}", p.write_path, p.required_bytes, p.memory.total_bytes, p.writer_quota, p.sync_every, p.warnings), Err(e) => println!("{name}: {e:?}") }
        },
        "run" => {
            let dir = temp(&a[2]); let secs: u64 = a[3].parse().unwrap();
            let logger = build(&dir.0, Retention::ring(4096 * MIB).events(window())).start().unwrap();
            println!("threads={:?} path={:?}", threads(), logger.health().write_path);
            let mut load = Load::new(&logger); std::thread::sleep(Duration::from_millis(1500));
            let (start, c, w) = (Instant::now(), cpu(), written()); let (mut worst, mut all) = (Duration::ZERO, vec![]);
            for n in 0..secs * 100 {
                load.tick(n);
                if n == secs * 50 { let t = Instant::now(); let m = logger.mark_event(); println!("mark_event ok={} after {:?}", m.is_ok(), t.elapsed()); }
                while start.elapsed() < Duration::from_millis(10 * (n + 1)) { let s = logger.health().outputs[0].since_sync.unwrap(); worst = worst.max(s); all.push(s); std::thread::sleep(Duration::from_millis(1)); }
            }
            let e = start.elapsed().as_secs_f64(); let (c, w) = (cpu() - c, written() - w); all.sort();
            println!("since the last good sync: median={:?} p99={:?} max={worst:?} ({} looks)", all[all.len() / 2], all[all.len() * 99 / 100], all.len());
            println!("sent={} refused={} cpu={:.2}% of a core (this loop included) device wrote {:.1} KB/s = {:.1} GB/day", load.sent, load.refused, c / e * 100.0, w as f64 / e / 1e3, w as f64 / e * 86400.0 / 1e9);
            let d = logger.directories()[0].clone(); drop(load); let t = Instant::now(); let r = logger.shutdown(Duration::from_secs(3)).unwrap();
            println!("shutdown ok={} in {:?}", matches!(&r, Shutdown::Closed(x) if x.is_success()), t.elapsed());
            let bytes: u64 = std::fs::read_dir(d).unwrap().map(|f| f.unwrap().metadata().unwrap().len()).sum(); println!("files {bytes} bytes = {:.2} GB/day", bytes as f64 / e * 86400.0 / 1e9);
        }
        "many" => {
            let dir = temp(&a[2]); let secs: u64 = a[3].parse().unwrap(); let n: usize = a[4].parse().unwrap(); let ring: u64 = a[5].parse().unwrap();
            let rss0 = status("VmRSS"); let t = Instant::now();
            let loggers: Vec<Logger> = (0..n).map(|i| { let d = dir.0.join(i.to_string()); std::fs::create_dir(&d).unwrap(); build(&d, Retention::ring(ring * MIB)).start().unwrap() }).collect();
            let started = t.elapsed(); let mut loads: Vec<Load> = loggers.iter().map(Load::new).collect();
            let (start, c, w) = (Instant::now(), cpu(), written()); let (mut worst, mut late) = (Duration::ZERO, Duration::ZERO);
            for k in 0..secs * 100 {
                for l in &mut loads { l.tick(k) }
                if k % 10 == 0 { for l in &loggers { if let Some(s) = l.health().outputs[0].since_sync { worst = worst.max(s) } } }
                let due = Duration::from_millis(10 * (k + 1)); match due.checked_sub(start.elapsed()) { Some(d) => std::thread::sleep(d), None => late = late.max(start.elapsed() - due) }
            }
            let e = start.elapsed().as_secs_f64(); let (c, w) = (cpu() - c, written() - w);
            let (sent, refused) = loads.iter().fold((0, 0), |s, l| (s.0 + l.sent, s.1 + l.refused));
            println!("loggers={n} start={started:?} threads={} fds={} rss_added={} MiB cpu={:.1}% of a core sent={sent} refused={refused} worst since sync={worst:?} loop late by {late:?} device wrote {:.2} MB/s", threads().len(), std::fs::read_dir("/proc/self/fd").unwrap().count(), (status("VmRSS") - rss0) / 1024, c / e * 100.0, w as f64 / e / 1e6);
            drop(loads); let t = Instant::now(); let ok = loggers.into_iter().map(|l| l.shutdown(Duration::from_secs(10))).filter(|r| matches!(r, Ok(Shutdown::Closed(x)) if x.is_success())).count(); println!("  shutdown ok {ok}/{n} in {:?}", t.elapsed());
        }
        _ => panic!(),
    }
}
