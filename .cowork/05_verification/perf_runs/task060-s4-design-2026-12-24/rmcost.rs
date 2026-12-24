// Cost of deleting one 256 MiB ring file, alone and next to a paced writer.
// usage: rmcost <dir> <alone|inline|thread> [files]
use std::{fs::{self, File, OpenOptions}, io::Write, os::fd::AsRawFd, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
extern "C" { fn posix_fadvise(fd: i32, off: i64, len: i64, advice: i32) -> i32; }
const MIB: usize = 1 << 20;
const FILE: usize = 256 * MIB;
const BLOCK: usize = 64 * 1024;
fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1e3 }
fn sync_dir(d: &Path) { File::open(d).unwrap().sync_all().unwrap() }
fn block() -> Vec<u8> { let mut x = 0x9e3779b97f4a7c15u64; (0..BLOCK).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect() }
fn fill(p: &Path, b: &[u8]) { let mut f = File::create(p).unwrap(); for _ in 0..FILE / BLOCK { f.write_all(b).unwrap() } f.sync_all().unwrap() }
fn alone(d: &Path) {
    let b = block();
    for round in 0..3 {
        let p = d.join("a"); fill(&p, &b); sync_dir(d);
        let t = Instant::now(); fs::remove_file(&p).unwrap(); println!("round {round} cached      unlink={:.2}", ms(t)); sync_dir(d);
        fill(&p, &b); sync_dir(d);
        let f = File::open(&p).unwrap();
        let t = Instant::now(); fs::remove_file(&p).unwrap(); let u = ms(t);
        let t = Instant::now(); sync_dir(d); let s = ms(t);
        let t = Instant::now(); drop(f); println!("round {round} open handle unlink={u:.2} dirsync={s:.2} close={:.2}", ms(t)); sync_dir(d);
        fill(&p, &b); sync_dir(d);
        let f = File::open(&p).unwrap();
        let t = Instant::now(); unsafe { posix_fadvise(f.as_raw_fd(), 0, 0, 4) }; let a = ms(t); drop(f);
        let t = Instant::now(); fs::remove_file(&p).unwrap(); println!("round {round} uncached    dontneed={a:.2} unlink={:.2}", ms(t)); sync_dir(d);
    }
}
// 1,525 blocks/s like the measured run; ring of 3 closed files; sync every 1 s.
fn ring(d: &Path, threaded: bool, files: usize) {
    let b = block();
    let (tx, rx) = mpsc::channel::<File>();
    let closer = std::thread::spawn(move || { let mut v = vec![]; for f in rx { let t = Instant::now(); drop(f); v.push(ms(t)); } v });
    let gap = Duration::from_secs_f64(1.0 / 1525.0);
    let (start, mut n) = (Instant::now(), 0u32);
    let name = |i: usize| -> PathBuf { d.join(format!("{i}.mcap")) };
    let mut busy_until: Option<Instant> = None;
    let (mut w_del, mut w_rest, mut s_all, mut rot_del, mut lag_max) = (vec![], vec![], vec![], vec![], vec![]);
    let mut last_sync = Instant::now();
    for i in 0..files {
        let t = Instant::now();
        let mut unlink = 0.0;
        let deleting = i >= 4;
        if deleting {
            let old = name(i - 4);
            let u = Instant::now();
            if threaded { let f = File::open(&old).unwrap(); fs::remove_file(&old).unwrap(); unlink = ms(u); sync_dir(d); tx.send(f).unwrap(); }
            else { fs::remove_file(&old).unwrap(); unlink = ms(u); sync_dir(d); }
        }
        let mut f = OpenOptions::new().read(true).write(true).create_new(true).open(d.join(format!("{i}.active"))).unwrap();
        if deleting { rot_del.push((ms(t), unlink)); busy_until = Some(Instant::now() + Duration::from_millis(60)); }
        let mut lag: f64 = 0.0;
        for _ in 0..FILE / BLOCK {
            let due = start + gap * n; n += 1;
            let now = Instant::now();
            if now < due { std::thread::sleep(due - now) } else { lag = lag.max((now - due).as_secs_f64() * 1e3) }
            let t = Instant::now(); f.write_all(&b).unwrap(); let v = ms(t);
            if busy_until.is_some_and(|u| t < u) { w_del.push(v) } else { w_rest.push(v) }
            if last_sync.elapsed() >= Duration::from_secs(1) { let t = Instant::now(); f.sync_all().unwrap(); s_all.push(ms(t)); last_sync = Instant::now(); }
        }
        if deleting { lag_max.push(lag); }
        f.sync_all().unwrap(); drop(f);
        fs::rename(d.join(format!("{i}.active")), name(i)).unwrap(); sync_dir(d);
    }
    drop(tx); let closes = closer.join().unwrap();
    let top = |v: &mut Vec<f64>| { v.sort_by(|a, b| b.total_cmp(a)); format!("n={} p50={:.3} max={:?}", v.len(), v.get(v.len() / 2).copied().unwrap_or(0.0), v.iter().take(3).map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>()) };
    println!("mode={} rotations with delete: total/unlink ms {:?}", if threaded { "thread" } else { "inline" }, rot_del.iter().map(|(a, b)| format!("{a:.1}/{b:.2}")).collect::<Vec<_>>());
    println!("  close ms {:?}", closes.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>());
    println!("  write in 60 ms after delete {}", top(&mut w_del));
    println!("  write otherwise             {}", top(&mut w_rest));
    println!("  periodic sync               {}", top(&mut s_all));
    println!("  worst lag per file ms       {}", top(&mut lag_max));
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = Path::new(&a[1]).join(format!("rmcost-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    struct Clean(PathBuf); impl Drop for Clean { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    let _c = Clean(d.clone());
    match a[2].as_str() { "alone" => alone(&d), m => ring(&d, m == "thread", a.get(3).map_or(10, |s| s.parse().unwrap())) }
}
