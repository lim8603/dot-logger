//! RT refusals of a 64 KiB raw stream per sync period, before the ring fills
//! (no deletion). usage: syncprobe <dir> <sync ms> <raw slots> <seconds>
use dot_logger::capture::{CaptureError, Importance};
use dot_logger::logger::{Budget, Logger, Retention, WriterQuota};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const MIB: usize = 1 << 20;
struct Clean(std::path::PathBuf);
impl Drop for Clean { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (sync, slots, secs): (u64, usize, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let dir = std::path::Path::new(&a[1]).join(format!("syncprobe-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let _clean = Clean(dir.clone());
    let logger = Logger::builder()
        .budget(Budget::new().memory_bytes(64 * MIB + slots * 2 * 65536 + 64 * MIB).sync_every(Duration::from_millis(sync))
            .drop_deadline(Duration::from_secs(10)).writer_quota(WriterQuota::small(64, 64).with_raw(slots, 65536)))
        .file_output(&dir, if std::env::var_os("CONTINUOUS").is_some() { Retention::continuous(4096 * MIB as u64) } else { Retention::ring(2048 * MIB as u64) })
        .channel::<[u8]>("rec").writer("w").start().unwrap();
    let ch = logger.channel::<[u8]>("rec").unwrap();
    let mut w = logger.take_writer("w").unwrap();
    let n = 1525 * secs;
    let gap = Duration::from_secs(1) / 1525;
    let start = Instant::now();
    let (mut refused, mut bursts, mut last) = (0u64, vec![], 0u64);
    for i in 0..n {
        let due = start + gap * i as u32;
        if let Some(d) = due.checked_duration_since(Instant::now()) { std::thread::sleep(d) }
        let wall = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as i64;
        let md = ch.metadata(w.now_ns(), wall as _);
        let mut p = w.producer();
        match p.try_acquire(65536, Importance::Normal) {
            Ok(mut loan) => { loan.payload_mut().fill(i as u8); if p.try_record_raw(md, loan).is_err() { refused += 1 } }
            Err(CaptureError::Capacity) => { refused += 1; if bursts.is_empty() || i > last + 200 { bursts.push(format!("{:.2}s", start.elapsed().as_secs_f64())) } last = i; }
            Err(e) => panic!("{e:?}"),
        }
    }
    drop(w);
    let closed = matches!(logger.shutdown(Duration::from_secs(20)), Ok(dot_logger::logger::Shutdown::Closed(_)));
    println!("sync={sync}ms slots={slots} sent={n} refused={refused} ({:.2}%) closed={closed} bursts={bursts:?}", refused as f64 * 100.0 / n as f64);
}
