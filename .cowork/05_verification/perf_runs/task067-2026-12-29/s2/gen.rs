// gen DIR PRODUCERS OUTPUTS BYTES RATE_PER_PRODUCER COUNT_PER_PRODUCER [CHANNELS=OUTPUTS]: paced writers; producer p uses channel p % CHANNELS, which goes to output channel % OUTPUTS
use dot_logger::logger::*;
use std::time::{Duration, Instant};
struct R { p: u64, n: u64, len: usize }
impl Record for R {
    const SCHEMA: Schema = Schema::new(0x4142, 1, "ab");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let out = out.get_mut(..self.len).ok_or(EncodeError)?;
        for (i, w) in out.chunks_mut(8).enumerate() { let v = (self.p << 48 ^ self.n.wrapping_mul(0x9e3779b97f4a7c15) ^ i as u64).to_le_bytes(); let k = w.len(); w.copy_from_slice(&v[..k]); }
        Ok(self.len)
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let (producers, outputs, bytes, rate, count) = (n(1), n(2), n(3), n(4), n(5));
    let channels = if a.len() > 6 { n(6) } else { outputs };
    let slots = (2048 / producers).max(256) * if bytes > 1024 { 1 } else { 4 };
    let mut b = Logger::builder().budget(Budget::new().memory_bytes(1 << 30).sync_every(Duration::from_millis(100)).drop_deadline(Duration::from_secs(5)).writer_quota(WriterQuota::small(slots, bytes)));
    for o in 0..outputs { let d = format!("{}/o{o}", a[0]); std::fs::create_dir_all(&d).unwrap(); b = b.file_output_named(&format!("o{o}"), d, Retention::ring(4 << 30)); }
    for c in 0..channels { b = b.channel_with::<R>(&format!("t{c}"), ChannelOptions::new().outputs_named(&[&format!("o{}", c % outputs)])); }
    for p in 0..producers { b = b.writer(&format!("w{p}")); }
    let logger = b.start().unwrap();
    let t0 = Instant::now() + Duration::from_millis(20);
    let lost: usize = std::thread::scope(|s| (0..producers).map(|p| {
        let ch = logger.channel::<R>(&format!("t{}", p % channels)).unwrap();
        let mut w = logger.take_writer(&format!("w{p}")).unwrap();
        s.spawn(move || { let mut lost = 0; for i in 0..count {
            let due = t0 + Duration::from_nanos((i as u64 * 1_000_000_000 + p as u64 * 1_000_000_000 / producers as u64) / rate as u64);
            while Instant::now() < due { std::hint::spin_loop() }
            let real = if std::env::var_os("SHUFFLE").is_some() { ((i as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15) >> 8) as i64 } else { i as i64 }; let mono = w.now_ns(); if w.try_log_at(ch, &R { p: p as u64, n: i as u64, len: bytes }, mono, real).is_err() { lost += 1 } } lost })
    }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).sum());
    println!("lost {lost} of {} shutdown ok {}", producers * count, logger.shutdown(Duration::from_secs(20)).unwrap().is_success());
}
