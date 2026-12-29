//! TASK-070: a `continuous` output with and without `Budget::sync_ahead`.
//! usage: p070 <dir> raw  <on|off> <sync ms> <slots> <seconds>   64 KiB at 1,525/s (100 MB/s)
//!        p070 <dir> pace <on|off> <sync ms> <slots> <seconds>   256 B at 100,000/s
//!        p070 <dir> full <on|off> <sync ms> <slots> <seconds>   256 B, one writer, as fast as accepted
//! CPU is that of the process (caller included) without kernel threads.
use dot_logger::capture::{CaptureError, Importance};
use dot_logger::logger::{Budget, LogError, Logger, Record, EncodeError, Schema, Retention, Shutdown, WriterQuota};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const MIB: usize = 1 << 20;
struct Clean(std::path::PathBuf);
impl Drop for Clean { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
struct Rec([u8; 256]);
impl Record for Rec {
    const SCHEMA: Schema = Schema::new(7, 1, "bytes");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> { out.get_mut(..256).ok_or(EncodeError)?.copy_from_slice(&self.0); Ok(256) }
}
fn cpu() -> f64 {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    s(u.ru_utime) + s(u.ru_stime)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let on = a[3] == "on";
    let (sync, slots, secs): (u64, usize, u64) = (a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap());
    let dir = std::path::Path::new(&a[1]).join(format!("p070-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let _clean = Clean(dir.clone());
    let raw = a[2] == "raw";
    let quota = if raw { WriterQuota::small(64, 64).with_raw(slots, 65536) } else { WriterQuota::small(slots, 256) };
    let logger = Logger::builder()
        .budget(Budget::new().memory_bytes(512 * MIB).sync_every(Duration::from_millis(sync)).sync_ahead(on)
            .drop_deadline(Duration::from_secs(10)).writer_quota(quota))
        .file_output(&dir, Retention::continuous(16384 * MIB as u64))
        .channel::<[u8]>("raw").channel::<Rec>("rec").writer("w").start().unwrap();
    assert_eq!(logger.health().sync_ahead, on.then_some(true));
    let mut w = logger.take_writer("w").unwrap();
    let (begin, start) = (cpu(), Instant::now());
    let (mut sent, mut refused) = (0u64, 0u64);
    if raw {
        let ch = logger.channel::<[u8]>("raw").unwrap();
        for i in 0..1525 * secs {
            if let Some(d) = (start + Duration::from_nanos(i * 1_000_000_000 / 1525)).checked_duration_since(Instant::now()) { std::thread::sleep(d) }
            let wall = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as i64;
            let md = ch.metadata(w.now_ns(), wall as _);
            let mut p = w.producer();
            sent += 1;
            match p.try_acquire(65536, Importance::Normal) {
                Ok(mut loan) => { loan.payload_mut().fill(i as u8); if p.try_record_raw(md, loan).is_err() { refused += 1 } }
                Err(CaptureError::Capacity) => refused += 1,
                Err(e) => panic!("{e:?}"),
            }
        }
    } else {
        let ch = logger.channel::<Rec>("rec").unwrap();
        let rec = Rec([7; 256]);
        let end = Duration::from_secs(secs);
        // Paced: 100 records every ms.
        let mut turn = 0u64;
        while start.elapsed() < end {
            if a[2] == "pace" {
                if let Some(d) = (start + Duration::from_millis(turn)).checked_duration_since(Instant::now()) { std::thread::sleep(d) }
                turn += 1;
            }
            for _ in 0..100 {
                sent += 1;
                match w.try_log(ch, &rec) {
                    Ok(_) => (),
                    Err(LogError::Capacity) => { refused += 1; if a[2] == "full" { std::hint::spin_loop() } }
                    Err(e) => panic!("{e:?}"),
                }
            }
        }
    }
    let ran = start.elapsed().as_secs_f64();
    drop(w);
    let ok = matches!(logger.shutdown(Duration::from_secs(30)), Ok(Shutdown::Closed(r)) if r.is_success());
    let (cpu, all, kept) = (cpu() - begin, start.elapsed().as_secs_f64(), sent - refused);
    println!("{} {} sync={sync} slots={slots} kept={kept} refused={refused} ({:.2}%) ok={ok} rate={:.0}/s cpu={cpu:.3}s cores={:.3} ns_per_rec={:.0} close={:.2}s",
        a[2], a[3], refused as f64 * 100.0 / sent as f64, kept as f64 / all, cpu / ran, cpu * 1e9 / kept as f64, all - ran);
}
