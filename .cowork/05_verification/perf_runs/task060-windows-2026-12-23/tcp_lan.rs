//! Reply latency of plain TCP between two hosts, or on one (scratch, std only).
//! rustc -O --edition 2024 tcp_lan.rs
//!   tcp_lan send-listen  <bind>  <blocks/s> <seconds>    tcp_lan reply-connect <address>
//!   tcp_lan reply-listen <bind>                          tcp_lan send-connect  <address> <blocks/s> <seconds>
//!
//! The sender writes 4,203-byte blocks in about 0.5 ms batches (blocking writes);
//! the other side answers 98 bytes every 14 blocks, like the dot-logger subscriber.
//! The sender prints one JSON line: how long after writing a block its answer came.
//! The replier prints the pauses between reads. Every listener serves one connection.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

const BLOCK: usize = 4203;
const EVERY: u64 = 14;

fn stats(name: &str, mut ms: Vec<f64>) -> String {
    ms.sort_by(f64::total_cmp);
    let q = |p: f64| ms.get(((ms.len() as f64 - 1.0).max(0.0) * p) as usize).copied().unwrap_or(0.0);
    let over = |x: f64| ms.iter().filter(|m| **m > x).count();
    format!(
        "\"{name}\": {{\"n\": {}, \"p50\": {:.3}, \"p99\": {:.3}, \"p999\": {:.3}, \"max\": {:.2}, \"over_2ms\": {}, \"over_5ms\": {}, \"over_10ms\": {}}}",
        ms.len(), q(0.5), q(0.99), q(0.999), q(1.0), over(2.0), over(5.0), over(10.0)
    )
}

/// Pauses are counted once: answers late in one pause arrive together.
fn episodes(late: &[(f64, f64)], limit: f64) -> Vec<u64> {
    let (mut n, mut last) = (Vec::new(), f64::MIN);
    for (at, ms) in late {
        if *ms > limit {
            if at - last > 5.0 {
                n.push(*at as u64);
            }
            last = *at;
        }
    }
    n
}

fn send(mut s: TcpStream, rate: u64, secs: u64) {
    s.set_nodelay(true).unwrap();
    let start = Instant::now();
    let marks = (rate * secs / EVERY + 2) as usize;
    let sent_at: Arc<Vec<AtomicU64>> = Arc::new((0..marks).map(|_| AtomicU64::new(0)).collect());
    let answers = {
        let (mut r, sent_at) = (s.try_clone().unwrap(), sent_at.clone());
        std::thread::spawn(move || {
            let (mut reply, mut late) = ([0u8; 98], Vec::new());
            while r.read_exact(&mut reply).is_ok() {
                let mark = u64::from_le_bytes(reply[..8].try_into().unwrap()) as usize;
                let now = start.elapsed().as_nanos() as u64;
                late.push((now as f64 / 1e6, (now - sent_at[mark].load(SeqCst)) as f64 / 1e6));
            }
            late
        })
    };
    let (block, total, mut n, mut blocked) = (vec![1u8; BLOCK], rate * secs, 0u64, Vec::new());
    let mut behind = 0.0f64;
    while n < total {
        let due = ((start.elapsed().as_secs_f64() * rate as f64) as u64).min(total);
        behind = behind.max((due - n) as f64 / rate as f64 * 1e3);
        while n < due {
            n += 1;
            if n % EVERY == 0 {
                sent_at[(n / EVERY) as usize].store(start.elapsed().as_nanos() as u64, SeqCst);
            }
            let t = Instant::now();
            s.write_all(&block).unwrap();
            blocked.push(t.elapsed().as_secs_f64() * 1e3);
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    let took = start.elapsed().as_secs_f64();
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let late = answers.join().unwrap();
    let pauses = episodes(&late, 5.0);
    println!(
        "{{\"role\": \"send\", \"rate\": {rate}, \"seconds\": {took:.2}, \"answers_expected\": {}, \"sender_behind_max_ms\": {behind:.2}, \"pauses_over_5ms\": {}, \"pause_end_ms\": {:?}, {}, {}}}",
        total / EVERY, pauses.len(), pauses,
        stats("answer_ms", late.iter().map(|x| x.1).collect()), stats("write_ms", blocked)
    );
}

fn reply(mut s: TcpStream) {
    s.set_nodelay(true).unwrap();
    let (mut buf, mut total, mut answered) = (vec![0; 64 * 1024], 0u64, 0u64);
    let (mut gaps, mut last) = (Vec::new(), None::<Instant>);
    loop {
        let n = match s.read(&mut buf) {
            Ok(n) if n > 0 => n,
            _ => break,
        };
        if let Some(t) = last.replace(Instant::now()) {
            gaps.push(t.elapsed().as_secs_f64() * 1e3);
        }
        total += n as u64;
        while total / (BLOCK as u64 * EVERY) > answered {
            answered += 1;
            let mut r = [7u8; 98];
            r[..8].copy_from_slice(&answered.to_le_bytes());
            if s.write_all(&r).is_err() {
                return;
            }
        }
    }
    println!("{{\"role\": \"reply\", \"bytes\": {total}, {}}}", stats("read_gap_ms", gaps));
}

fn accept(bind: &str) -> TcpStream {
    let l = TcpListener::bind(bind).unwrap();
    eprintln!("listening");
    l.accept().unwrap().0
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| a[i].parse::<u64>().unwrap();
    match a[1].as_str() {
        "send-listen" => send(accept(&a[2]), num(3), num(4)),
        "send-connect" => send(TcpStream::connect(&a[2]).unwrap(), num(3), num(4)),
        "reply-listen" => reply(accept(&a[2])),
        "reply-connect" => reply(TcpStream::connect(&a[2]).unwrap()),
        other => panic!("unknown role {other}"),
    }
}
