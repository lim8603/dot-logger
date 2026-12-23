//! Loopback TCP without dot-logger, Tokio or HTTP/2 (Windows only, scratch).
//! rustc -O tcp_stall.rs ; tcp_stall.exe <records/s> <seconds> <reply every n records, 0 = never>
//!
//! One thread writes 4,203-byte blocks at the given rate in 0.5 ms batches on a
//! non-blocking socket and waits in WSAPoll for room or for a reply; the other
//! blocks in read and answers 98 bytes every n blocks. Prints the waits for
//! room over 2 ms and whether the reader had already taken everything.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::io::AsRawSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

const BLOCK: usize = 4203;

#[repr(C)]
struct PollFd {
    fd: usize,
    events: i16,
    revents: i16,
}
#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAPoll(fds: *mut PollFd, n: u32, timeout: i32) -> i32;
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (rate, secs, every) = (a[0], a[1], a[2]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut s, _) = listener.accept().unwrap();
    s.set_nodelay(true).unwrap();
    peer.set_nodelay(true).unwrap();
    s.set_nonblocking(true).unwrap();
    let taken = Arc::new(AtomicU64::new(0));
    let reader = {
        let taken = taken.clone();
        std::thread::spawn(move || {
            let (mut buf, mut total, mut answered) = (vec![0; 16 * 1024], 0u64, 0u64);
            while let Ok(n) = peer.read(&mut buf) {
                if n == 0 {
                    break;
                }
                total += n as u64;
                taken.store(total, SeqCst);
                if every > 0 && total / (BLOCK as u64 * every) > answered {
                    answered = total / (BLOCK as u64 * every);
                    if peer.write_all(&[7; 98]).is_err() {
                        break;
                    }
                }
            }
        })
    };
    let (block, mut reply) = (vec![1u8; BLOCK], [0u8; 4096]);
    let (mut sent, mut waits, mut empty_waits) = (0u64, Vec::new(), 0);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        let due = (start.elapsed().as_secs_f64() * rate as f64) as u64 * BLOCK as u64;
        while sent < due {
            let at = (sent % BLOCK as u64) as usize;
            match s.write(&block[at..]) {
                Ok(n) => sent += n as u64,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    let t = Instant::now();
                    let mut reader_done_ms = None;
                    loop {
                        let mut p = PollFd { fd: s.as_raw_socket() as usize, events: 0x0110, revents: 0 };
                        // SAFETY: one valid entry for the whole call.
                        unsafe { WSAPoll(&mut p, 1, 1) };
                        if reader_done_ms.is_none() && taken.load(SeqCst) == sent {
                            reader_done_ms = Some(t.elapsed().as_secs_f64() * 1e3);
                        }
                        if p.revents & 0x0100 != 0 {
                            while s.read(&mut reply).is_ok_and(|n| n > 0) {}
                        }
                        if p.revents & 0x0010 != 0 || t.elapsed() > Duration::from_secs(1) {
                            break;
                        }
                    }
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    if ms > 2.0 {
                        empty_waits += u32::from(reader_done_ms.is_some_and(|d| ms - d > 1.0));
                        waits.push(ms);
                    }
                }
                Err(e) => panic!("{e}"),
            }
        }
        while s.read(&mut reply).is_ok_and(|n| n > 0) {}
        std::thread::sleep(Duration::from_micros(500));
    }
    waits.sort_by(f64::total_cmp);
    let q = |p: f64| waits.get(((waits.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0);
    println!(
        "rate {rate} reply every {every}: sent {} MiB, waits for room > 2 ms: {} (reader had everything > 1 ms before the end: {empty_waits}), p50 {:.1} p90 {:.1} max {:.1} ms",
        sent >> 20, waits.len(), q(0.5), q(0.9), q(1.0)
    );
    drop(s);
    let _ = reader.join();
}
