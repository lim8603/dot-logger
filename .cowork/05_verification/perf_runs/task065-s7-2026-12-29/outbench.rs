//! outbench KIND PER_MS SECONDS DIR [CLIENT]: cycles per record by thread for one logger with several outputs (f*, b2,
//! tap0, n0, n1, fn1), or for N loggers of one file each fed in turn (p*). 256 B records in 1 ms bursts.
use dot_logger::adapters::remote::ServerConfig;
use dot_logger::logger::*;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};
fn counter(tid: i32) -> i32 { let mut a = [0u32; 32]; a[1] = 128; let fd = unsafe { libc::syscall(libc::SYS_perf_event_open, a.as_ptr(), tid, -1, -1, 0) as i32 }; assert!(fd >= 0, "perf_event_open"); fd }
fn read(fd: i32) -> u64 { let mut v = 0u64; assert_eq!(unsafe { libc::read(fd, (&raw mut v).cast(), 8) }, 8); v }
fn peak_mib() -> u64 { let s = std::fs::read_to_string("/proc/self/status").unwrap(); s.lines().find_map(|l| l.strip_prefix("VmHWM:")).unwrap().split_whitespace().next().unwrap().parse::<u64>().unwrap() / 1024 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (kind, per_ms, seconds, dir) = (a[1].as_str(), a[2].parse::<usize>().unwrap(), a[3].parse::<f64>().unwrap(), &a[4]);
    let n: usize = match kind { "f2" | "p2" | "b2" => 2, "f4" | "p4" => 4, _ => 1 };
    let ring = || Retention::ring(4 << 30).reserve(256 << 20);
    let budget = || Budget::new().memory_bytes(1 << 30).sync_every(Duration::from_millis(100)).drop_deadline(Duration::from_secs(3));
    let server = || ServerConfig { enabled: true, ..ServerConfig::default() };
    let quota = |k: usize| WriterQuota::small(16384 / k, 256);
    for i in 0..n { std::fs::create_dir_all(format!("{dir}/{i}")).unwrap(); }
    let mut loggers = Vec::new();
    if kind.starts_with('p') {
        for i in 0..n { loggers.push(Logger::builder().budget(budget()).file_output(format!("{dir}/{i}"), ring()).channel::<[u8]>("m0").writer_with("w", quota(n)).start().unwrap()); }
    } else {
        let mut b = Logger::builder().budget(budget());
        let names: Vec<String> = (0..n).map(|i| format!("o{i}")).collect();
        let net = || NetworkOutput::new(server()).window(512, 8 << 20);
        b = match kind {
            "n0" | "n1" | "n3" => b.network_output("net", net()).channel::<[u8]>("m0"),
            "fn1" => b.file_output_named("o0", format!("{dir}/0"), ring()).network_output("net", net()).channel_with::<[u8]>("m0", ChannelOptions::new().outputs_named(&["o0", "net"])),
            "tap0" => b.file_output(format!("{dir}/0"), ring()).remote(server()).channel::<[u8]>("m0"),
            _ => {
                for (i, name) in names.iter().enumerate() { b = b.file_output_named(name, format!("{dir}/{i}"), ring()); }
                if kind == "b2" { b = b.channel_with::<[u8]>("m0", ChannelOptions::new().outputs_named(&["o0", "o1"])); }
                else { for (i, name) in names.iter().enumerate() { b = b.channel_with::<[u8]>(&format!("m{i}"), ChannelOptions::new().outputs_named(&[name])); } }
                b
            }
        };
        loggers.push(b.writer_with("w", quota(1)).start().unwrap());
    }
    let path = format!("{:?}", loggers[0].health().write_path);
    let subs = match kind { "n1" | "fn1" => 1, "n3" => 3, _ => 0 };
    let mut clients: Vec<_> = (0..subs).map(|_| {
        let addr = loggers[0].remote_addr().unwrap().to_string();
        let mut c = std::process::Command::new(&a[5]).args(["__client", "--address", &addr, "--window", "512", "--record-bytes", "256", "--id", "0", "--markers", "0", "--threads", "1"])
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut out = BufReader::new(c.stdout.take().unwrap()); let mut l = String::new(); out.read_line(&mut l).unwrap(); assert!(l.contains("ready"), "{l}"); (c, out)
    }).collect();
    // Lanes: a channel of the one logger, or the channel and writer of each logger.
    let mut writers: Vec<Writer> = loggers.iter().map(|l| l.take_writer("w").unwrap()).collect();
    let lanes: Vec<(usize, Channel<[u8]>)> = if kind.starts_with('p') { loggers.iter().enumerate().map(|(i, l)| (i, l.channel::<[u8]>("m0").unwrap())).collect() }
        else if kind == "f2" || kind == "f4" { (0..n).map(|i| (0, loggers[0].channel::<[u8]>(&format!("m{i}")).unwrap())).collect() }
        else { vec![(0, loggers[0].channel::<[u8]>("m0").unwrap())] };
    let me = unsafe { libc::gettid() }; let own = counter(me);
    let threads: Vec<(String, i32)> = std::fs::read_dir("/proc/self/task").unwrap().map(|e| e.unwrap().file_name().to_str().unwrap().parse::<i32>().unwrap()).filter(|t| *t != me)
        .map(|t| (std::fs::read_to_string(format!("/proc/self/task/{t}/comm")).unwrap().trim().to_owned(), counter(t))).collect();
    let snap = || threads.iter().map(|(_, f)| read(*f)).collect::<Vec<_>>();
    let ticks = (seconds * 1000.0) as u64; let (from, to) = (ticks / 5, ticks - 100);
    let (mut sent, mut refused, mut caller) = (0u64, 0u64, 0u64); let mut lat: Vec<u32> = Vec::with_capacity(4_000_000);
    let (mut c0, mut n0, mut c1, mut n1) = (vec![], 0, vec![], 0); let mut body = [7u8; 256]; body[8] = 0;
    let begun = Instant::now();
    for k in 0..ticks {
        if let Some(d) = (begun + Duration::from_millis(k)).checked_duration_since(Instant::now()) { std::thread::sleep(d); }
        if k == from { (c0, n0, caller) = (snap(), sent, 0); } if k == to { (c1, n1) = (snap(), sent); }
        let r = read(own);
        for j in 0..per_ms {
            body[..8].copy_from_slice(&sent.to_le_bytes()); let (w, ch) = lanes[j % lanes.len()];
            // One call in eight is timed, the same in every kind, so the clock reads weigh little.
            let ok = if j % 8 == 0 { let t = Instant::now(); let ok = writers[w].try_log(ch, &body[..]).is_ok(); let e = t.elapsed(); if lat.len() < lat.capacity() { lat.push(e.as_nanos() as u32) } ok } else { writers[w].try_log(ch, &body[..]).is_ok() };
            if ok { sent += 1 } else { refused += 1 }
        }
        if k < to { caller += read(own) - r; }
    }
    drop(writers);
    let ok = loggers.into_iter().map(|l| match l.shutdown(Duration::from_secs(20)).unwrap() { Shutdown::Closed(r) => r.is_success(), _ => false }).fold(true, |x, y| x & y);
    let got: Vec<String> = clients.iter_mut().map(|(c, out)| { let mut l = String::new(); let _ = writeln!(c.stdin.as_mut().unwrap(), "stop"); let _ = out.read_line(&mut l); let _ = c.wait(); l.trim().to_owned() }).collect();
    let per = (n1 - n0) as f64; let mut by: BTreeMap<String, f64> = BTreeMap::new();
    for (i, (name, _)) in threads.iter().enumerate() { *by.entry(name.trim_start_matches("dot-logger-").to_owned()).or_default() += (c1[i] - c0[i]) as f64 / per; }
    lat.sort_unstable(); let total: f64 = by.values().sum();
    let parts: Vec<String> = by.iter().map(|(k, v)| format!("\"{k}\":{v:.0}")).collect();
    println!("{{\"kind\":\"{kind}\",\"per_ms\":{per_ms},\"path\":\"{path}\",\"ok\":{ok},\"sent\":{sent},\"refused\":{refused},\"caller\":{:.0},\"others\":{total:.0},\"threads\":{{{}}},\"p50\":{},\"p99\":{},\"p9999\":{},\"peak_mib\":{},\"client\":{}}}",
        caller as f64 / per, parts.join(","), lat[lat.len() / 2], lat[lat.len() * 99 / 100], lat[lat.len() * 9999 / 10000], peak_mib(), if got.is_empty() { "null".into() } else { format!("[{}]", got.join(",")) });
}
