//! rawbench KIND SECONDS DIR: one file logger under a paced load, or KIND `max-*` as fast as it takes them.
//! Prints cycles of every thread but the caller's per record, refusals, call latency and what the files hold.
use dot_logger::capture::{CaptureError, Importance};
use dot_logger::logger::*;
use dot_logger::pool::RawRecordOutcome;
use std::time::{Duration, Instant};
fn counter(tid: i32) -> i32 { let mut attr = [0u32; 32]; attr[1] = 128; unsafe { libc::syscall(libc::SYS_perf_event_open, attr.as_ptr(), tid, -1, -1, 0) as i32 } }
fn read(fd: i32) -> u64 { let mut v = 0u64; if fd >= 0 && unsafe { libc::read(fd, (&raw mut v).cast(), 8) } == 8 { v } else { 0 } }
fn peak_mib() -> u64 { let s = std::fs::read_to_string("/proc/self/status").unwrap(); s.lines().find_map(|l| l.strip_prefix("VmHWM:")).unwrap().split_whitespace().next().unwrap().parse::<u64>().unwrap() / 1024 }
/// Per millisecond: small records and originals; the size of an original; slots of each.
struct Load { small: usize, raw_num: usize, raw_den: usize, size: usize, small_slots: usize, raw_slots: usize, events: bool }
fn load(kind: &str) -> Load {
    let l = |small, raw_num, raw_den, size, small_slots, raw_slots, events| Load { small, raw_num, raw_den, size, small_slots, raw_slots, events };
    match kind.trim_start_matches("max-") {
        "raw64k" => l(0, 1, 1, 65536, 64, 128, false),
        "raw4k" => l(0, 50, 1, 4096, 64, 8192, false),
        "mixed" => l(10, 1, 2, 65536, 1250, 64, false),
        "events" => l(100, 0, 1, 0, 16384, 0, true),
        "small" => l(100, 0, 1, 0, 16384, 0, false),
        "small5" => l(500, 0, 1, 0, 16384, 0, false),
        k => panic!("{k}"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (kind, seconds, dir) = (a[1].as_str(), a[2].parse::<f64>().unwrap(), &a[3]);
    let load = load(kind);
    let mut files = Retention::ring(4 << 30).reserve(256 << 20);
    if load.events { files = files.events(EventWindow::new(Duration::from_secs(1), Duration::from_secs(1)).hold(Duration::from_secs(2)).limits(8, 1 << 30)); }
    let quota = WriterQuota::small(load.small_slots, 256);
    let quota = if load.raw_slots > 0 { quota.with_raw(load.raw_slots, load.size) } else { quota };
    let logger = Logger::builder().budget(Budget::new().memory_bytes(1 << 30).sync_every(Duration::from_millis(100)).drop_deadline(Duration::from_secs(3)))
        .file_output(dir, files).channel::<[u8]>("m").writer_with("w", quota).start().unwrap();
    let path = format!("{:?}", logger.health().write_path);
    let ch = logger.channel::<[u8]>("m").unwrap();
    let mut w = logger.take_writer("w").unwrap();
    let (mut sent, mut refused_small, mut refused_raw) = (0u64, 0u64, 0u64);
    let (small, frame) = ([7u8; 256], vec![9u8; load.size]);
    let (mut first, mut second) = (Vec::with_capacity(100_000), Vec::with_capacity(100_000)); let mut lat_small = Vec::with_capacity(4_000_000); let mut lat_raw = Vec::with_capacity(1_000_000);
    let me = unsafe { libc::gettid() };
    let fds: Vec<i32> = std::fs::read_dir("/proc/self/task").unwrap().map(|e| e.unwrap().file_name().to_str().unwrap().parse().unwrap()).filter(|t| *t != me).map(counter).collect();
    let total = || fds.iter().map(|f| read(*f)).sum::<u64>();
    // The call's time leaves the copy into the original out: it is the application's.
    let raw = |w: &mut Writer, lat: Option<&mut Vec<u32>>| -> bool {
        let meta = ch.metadata(w.now_ns(), 1_800_000_000_000_000_000);
        let mut p = w.producer(); let t = Instant::now();
        let mut loan = match p.try_acquire(frame.len(), Importance::Normal) { Ok(l) => l, Err(CaptureError::Capacity) => return false, Err(e) => panic!("{e:?}") };
        let first = t.elapsed(); loan.payload_mut().copy_from_slice(&frame); let t = Instant::now();
        assert!(matches!(p.try_record_raw(meta, loan), Ok(RawRecordOutcome::Accepted(_)))); let e = first + t.elapsed();
        if let Some(lat) = lat { if lat.len() < lat.capacity() { lat.push(e.as_nanos() as u32) } } true
    };
    // Only the calling thread: the logger's threads exist already and keep their class.
    if std::env::var("RT").is_ok() { let p = libc::sched_param { sched_priority: 50 }; assert_eq!(unsafe { libc::sched_setscheduler(0, libc::SCHED_FIFO, &p) }, 0); }
    let begun = Instant::now(); let (mut c0, mut n0, mut c1, mut n1) = (0, 0, 0, 0);
    if kind.starts_with("max-") {
        while begun.elapsed().as_secs_f64() < seconds { for _ in 0..64 {
            let ok = if load.size > 0 { raw(&mut w, None) } else { w.try_log(ch, &small[..]).is_ok() };
            if ok { sent += 1 } else { std::hint::spin_loop() }
        } }
    } else {
        let spin = std::env::var("SPIN").is_ok(); let ticks = (seconds * 1000.0) as u64; let mut marked = false;
        for k in 0..ticks {
            let due = begun + Duration::from_millis(k); if spin { while Instant::now() < due { std::hint::spin_loop() } } else if let Some(d) = due.checked_duration_since(Instant::now()) { std::thread::sleep(d); }
            if k == ticks / 5 { (c0, n0) = (total(), sent); } if k == ticks - 100 { (c1, n1) = (total(), sent); }
            if load.events && !marked && k == ticks / 10 { marked = true; logger.mark_event().unwrap(); }
            for j in 0..load.small { let t = Instant::now(); let ok = w.try_log(ch, &small[..]).is_ok(); let e = t.elapsed(); if j == 0 && ok { first.push(e.as_nanos() as u32) } if j == 1 && ok { second.push(e.as_nanos() as u32) } if ok { sent += 1; if lat_small.len() < lat_small.capacity() { lat_small.push(e.as_nanos() as u32) } } else { refused_small += 1 } }
            for _ in 0..(k as usize + 1) * load.raw_num / load.raw_den - k as usize * load.raw_num / load.raw_den { if raw(&mut w, Some(&mut lat_raw)) { sent += 1 } else { refused_raw += 1 } }
        }
    }
    let logged = begun.elapsed(); drop(w);
    let Shutdown::Closed(r) = logger.shutdown(Duration::from_secs(30)).unwrap() else { panic!("not closed") };
    let done = begun.elapsed(); assert!(r.is_success(), "{r:?}"); assert_eq!(r.core.totals.complete, sent);
    let mut q = |v: &mut Vec<u32>| { v.sort_unstable(); if v.is_empty() { "null".into() } else { format!("[{},{},{},{},{}]", v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1], v[v.len() * 9999 / 10000], v.iter().filter(|x| **x > 10_000).count()) } };
    println!("{{\"kind\":\"{kind}\",\"path\":\"{path}\",\"sent\":{sent},\"cycles\":{},\"refused_small\":{refused_small},\"refused_raw\":{refused_raw},\"small\":{},\"raw\":{},\"first\":{},\"second\":{},\"logged_s\":{:.3},\"done_s\":{:.3},\"peak_mib\":{}}}",
        if n1 > n0 { (c1 - c0) / (n1 - n0) } else { 0 }, q(&mut lat_small), q(&mut lat_raw), q(&mut first), q(&mut second), logged.as_secs_f64(), done.as_secs_f64(), peak_mib());
}
