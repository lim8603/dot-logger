// q FILE... : open the files of one session as a snapshot, then page a full and a narrow time range
use dot_logger::{capture::*, config::*, platform::*, query::*, storage::*};
use dot_logger_client::{Cancellation, OfflineConfig, OfflineSource, open_snapshot};
use std::time::Instant;
fn main() {
    let paths: Vec<_> = std::env::args().skip(1).collect();
    let head = std::fs::read(&paths[0]).unwrap();
    let at = head.windows(10).position(|w| w == b"session_id").unwrap() + 14;
    let session = u128::from_str_radix(std::str::from_utf8(&head[at..at + 32]).unwrap(), 16).unwrap();
    let bytes: u64 = paths.iter().map(|p| std::fs::metadata(p).unwrap().len()).sum();
    drop(head);
    let ext = 3usize << 30;
    let mib = 1 << 20;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget { total_bytes: ext + 4 * mib, input_bytes: mib, raw_bytes: 0, output_bytes: mib, external_bytes: ext, control_bytes: mib, worker_bytes: mib },
        producers: vec![ProducerQuota { small: PoolQuota { slots: 1, slot_bytes: 1, important_slots: 0 }, raw: None }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig { count: 1, stack_bytes: 4096, cpu_ids: vec![], affinity: Requirement::Optional },
        capabilities: vec![],
    }).validate(&PlatformCapabilities::default()).unwrap();
    let limits = QueryConfig { max_loss_reports: 0, max_segments: 1024, max_records: 5_000_000, max_record_bytes: 1 << 20, max_source_bytes: 1 << 30, max_payload_bytes: 65536, max_metadata_bytes: 65536, producers: 1,
        page_records: 1000, page_bytes: 1 << 20, inline_bytes: 4096, blob_read_bytes: 65536, read_bytes: 64 << 30 };
    let sources = paths.iter().map(|p| { let s = std::path::Path::new(p).file_stem().unwrap().to_str().unwrap().parse().unwrap(); OfflineSource { target: None, revision: 1, path: p.into(), sequence: s, safe_offset: None } }).collect();
    let channels = vec![StorageChannel { channel: ChannelConfig::new(1, 0x54485200000000000000000000000001, 1), topic: "tp/rec".into(), payload_encoding: "thr-small".into(), schema: None }];
    let cancel = Cancellation::new();
    let budget = QueryBudget::new(&plan);
    let t = Instant::now();
    let mut s = open_snapshot(&budget, OfflineConfig { session, channels, limits, deadline_ns: u64::MAX }, sources, 0, &cancel).unwrap();
    let open = t.elapsed().as_secs_f64();
    let mut run = |from: i128, to: i128| {
        let t = Instant::now();
        let q = Query { basis: TimeBasis::Mono, from, to, channel: None, minimum_level: Level::Trace };
        let mut c = Some(s.start(q, 0, cancel.as_atomic()).unwrap());
        let (mut n, mut lo, mut hi) = (0u64, u64::MAX, 0u64);
        while let Some(cur) = c { let p = s.page(&cur, 0, cancel.as_atomic()).unwrap(); n += p.records.len() as u64; for r in p.records { lo = lo.min(r.record.metadata.mono_ns); hi = hi.max(r.record.metadata.mono_ns); } c = p.next; }
        (t.elapsed().as_secs_f64(), n, lo, hi)
    };
    let (all, n, lo, hi) = run(0, i128::from(u64::MAX));
    let mid = i128::from(lo + (hi - lo) / 2);
    let (narrow, k, ..) = run(mid, mid + 1_000_000);
    println!("{} files {:.0} MB {n} records | open {open:.3} s ({:.0} ns/rec, {:.0} MB/s) | all pages {all:.3} s ({:.0} ns/rec) | 1 ms range: {k} records {narrow:.4} s", paths.len(), bytes as f64 / 1e6, open * 1e9 / n as f64, bytes as f64 / 1e6 / open, all * 1e9 / n as f64);
}
