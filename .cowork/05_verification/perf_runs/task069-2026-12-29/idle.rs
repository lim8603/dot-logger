//! TASK-069: CPU of a logger with one file output while nothing is logged, per `idle_wait`.
//! usage: idle <dir> <seconds> <rounds> <count: 0|1> <idle_wait in us>...
//! With 1 it also counts cycles and instructions, which costs CPU time of its own.
use dot_logger::logger::{Budget, Logger, Retention, WritePath, WriterQuota};
use std::time::{Duration, Instant};
fn switches() -> i64 { let mut u: libc::rusage = unsafe { std::mem::zeroed() }; unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) }; u.ru_nvcsw }
/// Process-wide counter, threads started later included.
fn counter(config: u64) -> i32 {
    let mut a = [0u8; 128];
    a[4..8].copy_from_slice(&128u32.to_ne_bytes()); a[8..16].copy_from_slice(&config.to_ne_bytes());
    a[40..48].copy_from_slice(&(1u64 << 1).to_ne_bytes()); // inherit
    unsafe { libc::syscall(libc::SYS_perf_event_open, a.as_ptr(), 0, -1, -1, 0) as i32 }
}
fn read(fd: i32) -> u64 { let mut v = 0u64; unsafe { libc::read(fd, (&raw mut v).cast(), 8) }; v }
fn cpu() -> f64 {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    s(u.ru_utime) + s(u.ru_stime)
}
struct Clean(std::path::PathBuf);
impl Drop for Clean { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (secs, rounds): (f64, u32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    for round in 0..rounds {
        for us in a[5..].iter().map(|w| w.parse::<u64>().unwrap()) {
            let dir = std::path::Path::new(&a[1]).join(format!("idle-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let _clean = Clean(dir.clone());
            let count = a[4] == "1";
            let (cy, ins) = if count { (counter(0), counter(1)) } else { (-1, -1) };
            assert!(!count || (cy >= 0 && ins >= 0));
            let logger = Logger::builder()
                .budget(Budget::new().memory_bytes(64 << 20).sync_every(Duration::from_secs(1)).drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(256, 256)).idle_wait(Duration::from_micros(us)))
                .file_output(&dir, Retention::ring(1 << 30)).channel::<[u8]>("x").writer("w").start().unwrap();
            assert_eq!(logger.health().write_path, WritePath::Direct);
            std::thread::sleep(Duration::from_millis(200));
            let (c, t, w, y, i) = (cpu(), Instant::now(), switches(), read(cy), read(ins));
            std::thread::sleep(Duration::from_secs_f64(secs));
            let (c, e, w, y, i) = (cpu() - c, t.elapsed().as_secs_f64(), switches() - w, read(cy) - y, read(ins) - i);
            println!("round={round} idle_wait={us}us cpu={:.2}% wakes/s={:.0} Mcycles/s={:.1} Minstr/s={:.1} ghz={:.2} us/wake={:.1}", c / e * 100.0, w as f64 / e, y as f64 / e / 1e6, i as f64 / e / 1e6, y as f64 / c / 1e9, c * 1e6 / w as f64);
            unsafe { libc::close(cy); libc::close(ins); }
            logger.shutdown(Duration::from_secs(5)).unwrap();
        }
    }
}
