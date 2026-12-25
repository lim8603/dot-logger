//! The subscriber. `child_main` is the hidden `__client` subcommand: one
//! subscription in its own process, counting unique record IDs from the
//! payload header (observation point 3) and printing one JSON result line.
//! `Child` is the parent's handle on such a process.

use crate::load::HEADER;
use dot_logger::adapters::remote::{OverflowPolicy, RemoteError, SubscriptionFilter};
use dot_logger::capture::Level;
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::profiling::{Counter, Section};
use dot_logger::query::QueryBudget;
use dot_logger_client::{
    Cancellation, ClientError, EpochMarkers, ReceiverConfig, RemoteClient, RemoteConfig,
    RemoteEvent,
};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child as Process, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MIB: usize = 1 << 20;
/// Largest sequence number the bitset accepts (a corrupt header must not
/// make it allocate without bound).
const MAX_SEQ: u64 = 1 << 32;

pub fn unix_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// Receive budget sized for one subscription (as `LiveBudget`, which does not
/// expose its `QueryBudget`).
fn budget(receiver: &ReceiverConfig) -> Result<QueryBudget, String> {
    let external = receiver
        .reservation_bytes()
        .map_err(|e| format!("reservation: {e:?}"))?
        + MIB;
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: external + 4 * MIB,
            input_bytes: MIB,
            raw_bytes: 0,
            output_bytes: MIB,
            external_bytes: external,
            control_bytes: MIB,
            worker_bytes: MIB,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 8,
                slot_bytes: 256,
                important_slots: 0,
            },
            raw: None,
        }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&PlatformCapabilities::default())
    .map_err(|e| format!("budget: {e:?}"))?;
    Ok(QueryBudget::new(&plan))
}

/// Bit per sequence number.
#[derive(Default)]
pub struct Seen(Vec<u64>);

impl Seen {
    /// `true` when `n` was not seen before.
    pub fn insert(&mut self, n: u64) -> bool {
        let (word, bit) = ((n / 64) as usize, n % 64);
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        let fresh = self.0[word] & (1 << bit) == 0;
        self.0[word] |= 1 << bit;
        fresh
    }

    /// The highest sequence number seen and the unseen ranges below it (at
    /// most `limit` ranges listed, every hole counted): a hole in the middle
    /// is a record lost while the stream ran, records missing above the
    /// highest one were cut at the end.
    pub fn holes(&self, limit: usize) -> (Option<u64>, u64, Vec<(u64, u64)>) {
        let max = self
            .0
            .iter()
            .enumerate()
            .rev()
            .find(|(_, w)| **w != 0)
            .map(|(i, w)| i as u64 * 64 + 63 - u64::from(w.leading_zeros()));
        let (mut count, mut ranges, mut open) = (0, Vec::new(), None::<u64>);
        for n in 0..max.map_or(0, |m| m + 1) {
            let seen = self.0[(n / 64) as usize] & (1 << (n % 64)) != 0;
            match (seen, open) {
                (false, None) => open = Some(n),
                (true, Some(first)) => {
                    count += n - first;
                    if ranges.len() < limit {
                        ranges.push((first, n - 1));
                    }
                    open = None;
                }
                _ => {}
            }
        }
        (max, count, ranges)
    }
}

/// Counts of one subscriber.
#[derive(Default)]
struct Tally {
    seen: [Seen; 2],
    unique: [u64; 2],
    unique_bytes: u64,
    duplicates: u64,
    bad_header: u64,
    gap_events: u64,
    gap_records: u64,
    first_rx_unix_ns: u64,
    last_rx_unix_ns: u64,
    /// Handoffs whose ACK the client reported unknown.
    handoff_ack_unknown: u64,
    /// The server's End event (marker subscriptions only).
    end_event: Option<serde_json::Value>,
}

impl Tally {
    fn take(&mut self, payload: &[u8]) {
        let now = unix_ns();
        if self.first_rx_unix_ns == 0 {
            self.first_rx_unix_ns = now;
        }
        self.last_rx_unix_ns = now;
        let header = payload.get(..HEADER).and_then(|h| {
            let seq = u64::from_le_bytes(h.get(..8)?.try_into().ok()?);
            Some((seq, usize::from(*h.get(8)?)))
        });
        match header {
            Some((seq, tag)) if tag < 2 && seq < MAX_SEQ => {
                if self.seen[tag].insert(seq) {
                    self.unique[tag] += 1;
                    self.unique_bytes += payload.len() as u64;
                } else {
                    self.duplicates += 1;
                }
            }
            _ => self.bad_header += 1,
        }
    }
}

fn arg<'a>(args: &'a [String], name: &str) -> Result<&'a str, String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
        .ok_or_else(|| format!("{name} missing"))
}

/// The `__client` subcommand: `--address a --window n --record-bytes b --id i`.
pub fn child_main(args: &[String]) -> Result<(), String> {
    let address = arg(args, "--address")?.to_owned();
    let window: usize = arg(args, "--window")?.parse().map_err(|_| "bad --window")?;
    let record_bytes: usize = arg(args, "--record-bytes")?
        .parse()
        .map_err(|_| "bad --record-bytes")?;
    let id: usize = arg(args, "--id")?.parse().map_err(|_| "bad --id")?;
    let want_markers = arg(args, "--markers")? == "1";
    dot_logger::profiling::reset();
    let receiver = ReceiverConfig {
        records: window,
        record_bytes,
        ttl: Duration::from_secs(10),
    };
    let budget = budget(&receiver)?;
    // The parent says "stop" on stdin when it gives up waiting for the end.
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = Cancellation::new();
    {
        let stop = Arc::clone(&stop);
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                if line.is_ok_and(|l| l.trim() == "stop") {
                    break;
                }
            }
            // EOF (the parent died) also ends the wait.
            stop.store(true, Ordering::Release);
            // Wakes a `next` or `flush` that is waiting, so the stop does not
            // depend on a short per-call timeout.
            cancel.cancel();
        });
    }
    let threads: usize = arg(args, "--threads")?
        .parse()
        .map_err(|_| "bad --threads")?;
    let rt = if threads <= 1 {
        tokio::runtime::Builder::new_current_thread()
    } else {
        let mut builder = tokio::runtime::Builder::new_multi_thread();
        builder.worker_threads(threads);
        builder
    }
    .enable_all()
    .build()
    .map_err(|e| format!("runtime: {e}"))?;
    let mut tally = Tally::default();
    let (end, flush, markers) = rt.block_on(async {
        let mut config = RemoteConfig::new(format!("http://{address}"));
        // One deadline for connect, subscribe, every ACK RPC, `next` and
        // `flush`: generous, so a slow ACK under load is not a false failure.
        // A stop does not wait for it (the stop thread cancels).
        config.timeout = Duration::from_secs(5);
        let mut client = RemoteClient::connect(config, &cancel)
            .await
            .map_err(|e| format!("connect: {e:?}"))?;
        client.epoch_markers(if want_markers {
            EpochMarkers::Required
        } else {
            EpochMarkers::Off
        });
        let mut stream = client
            .subscribe(
                &budget,
                SubscriptionFilter {
                    channel: None,
                    minimum_level: Level::Trace,
                    originals: true,
                    overflow: OverflowPolicy::Gap,
                },
                receiver,
                &cancel,
            )
            .await
            .map_err(|e| format!("subscribe: {e:?}"))?;
        let markers = stream.has_epoch_markers();
        println!("{{\"ready\":true,\"id\":{id},\"markers\":{markers}}}");
        let _ = std::io::stdout().flush();
        let end = loop {
            match stream.next(&cancel).await {
                Ok(Some(RemoteEvent::Record(record))) => {
                    let handed = stream
                        .handoff(
                            record,
                            |_, payload| {
                                tally.take(payload);
                                true
                            },
                            &cancel,
                        )
                        .await;
                    match handed {
                        Ok(()) => {}
                        // The record was delivered; only its ACK is unknown
                        // (marker stream after a Gone refusal). Keep reading
                        // so the rest and the End event are still observed.
                        Err(ClientError::AcknowledgementUnknown) => tally.handoff_ack_unknown += 1,
                        Err(error) => break format!("handoff: {error:?}"),
                    }
                }
                Ok(Some(RemoteEvent::Gap { first, last })) => {
                    tally.gap_events += 1;
                    tally.gap_records += last.saturating_sub(first) + 1;
                }
                Ok(Some(RemoteEvent::End {
                    reason,
                    server_cut,
                    server_unacked,
                    ack_unknown,
                    ..
                })) => {
                    tally.end_event = Some(serde_json::json!({
                        "reason": format!("{reason:?}"),
                        "server_cut": server_cut,
                        "server_unacked": server_unacked,
                        "ack_unknown": ack_unknown,
                    }));
                }
                Ok(Some(_)) => {}
                Ok(None) => break "end".to_owned(),
                // A plain stream the server closed ends this way (no End event).
                Err(ClientError::Remote(RemoteError::Gone)) => break "gone".to_owned(),
                Err(ClientError::Remote(RemoteError::TimedOut)) => {
                    if stop.load(Ordering::Acquire) {
                        break "stopped".to_owned();
                    }
                }
                Err(ClientError::Cancelled) => break "stopped".to_owned(),
                Err(error) => break format!("error: {error:?}"),
            }
        };
        let flush = match stream.flush(&cancel).await {
            Ok(()) => "ok".to_owned(),
            Err(error) => format!("{error:?}"),
        };
        Ok::<_, String>((end, flush, markers))
    })?;
    let result = serde_json::json!({
        "result": true,
        "id": id,
        "end": end,
        "markers": markers,
        "end_event": tally.end_event,
        "handoff_ack_unknown": tally.handoff_ack_unknown,
        "flush": flush,
        "unique": tally.unique,
        "unique_total": tally.unique[0] + tally.unique[1],
        "unique_bytes": tally.unique_bytes,
        "duplicates": tally.duplicates,
        "bad_header": tally.bad_header,
        "gap_events": tally.gap_events,
        "gap_records": tally.gap_records,
        "seq": tally.seen.iter().map(|s| {
            let (max, holes, ranges) = s.holes(16);
            serde_json::json!({"max": max, "holes": holes, "hole_ranges": ranges})
        }).collect::<Vec<_>>(),
        "first_rx_unix_ns": tally.first_rx_unix_ns,
        "last_rx_unix_ns": tally.last_rx_unix_ns,
        "end_unix_ns": unix_ns(),
        "profiling": {
            "sections": Section::ALL
                .iter()
                .filter(|s| format!("{s:?}").starts_with("Client"))
                .map(|s| section_json(*s))
                .collect::<Vec<_>>(),
            "client_frames": dot_logger::profiling::count(Counter::ClientFrames),
            "client_ack_requests": dot_logger::profiling::count(Counter::ClientAckRequests),
            "client_acks": dot_logger::profiling::count(Counter::ClientAcks),
        },
    });
    println!("{result}");
    Ok(())
}

/// One profiling section as JSON: count, total, mean, quantile upper bounds
/// (power-of-two buckets, so at most 2x above the true value) and the maximum.
pub fn section_json(s: Section) -> serde_json::Value {
    let t = dot_logger::profiling::timing(s);
    serde_json::json!({
        "section": format!("{s:?}"),
        "count": t.count,
        "total_ns": t.total_ns,
        "mean_ns": t.total_ns.checked_div(t.count),
        "p50_ns": t.quantile_ns(0.5),
        "p90_ns": t.quantile_ns(0.9),
        "p99_ns": t.quantile_ns(0.99),
        "max_ns": t.max_ns,
    })
}

/// The parent's handle on one subscriber process.
pub struct Child {
    pub id: usize,
    process: Process,
    lines: mpsc::Receiver<String>,
}

impl Child {
    pub fn spawn(
        address: &str,
        window: usize,
        record_bytes: usize,
        id: usize,
        markers: bool,
        threads: usize,
    ) -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let mut process = Command::new(exe)
            .args([
                "__client",
                "--address",
                address,
                "--window",
                &window.to_string(),
                "--record-bytes",
                &record_bytes.to_string(),
                "--id",
                &id.to_string(),
                "--markers",
                if markers { "1" } else { "0" },
                "--threads",
                &threads.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn client: {e}"))?;
        let stdout = process.stdout.take().ok_or("client stdout missing")?;
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { id, process, lines })
    }

    /// Wait for the subscription to be open.
    pub fn wait_ready(&mut self, timeout: Duration) -> Result<(), String> {
        let until = Instant::now() + timeout;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains("\"ready\"") => return Ok(()),
                Ok(_) => {}
                Err(_) => return Err(format!("subscriber {} did not become ready", self.id)),
            }
        }
    }

    /// Wait up to `grace` for the client's own end, then tell it to stop and
    /// wait `10 s` more; returns its result line (or what is known).
    pub fn finish(mut self, grace: Duration) -> serde_json::Value {
        let mut result = self.read_result(grace);
        if result.is_none() {
            if let Some(stdin) = self.process.stdin.as_mut() {
                let _ = writeln!(stdin, "stop");
            }
            result = self.read_result(Duration::from_secs(10));
        }
        let status = match self.process.try_wait() {
            Ok(Some(status)) => status.to_string(),
            _ => {
                let _ = self.process.kill();
                let _ = self.process.wait();
                "killed".to_owned()
            }
        };
        result.unwrap_or_else(|| {
            serde_json::json!({"result": false, "id": self.id, "end": format!("no result ({status})")})
        })
    }

    fn read_result(&self, wait: Duration) -> Option<serde_json::Value> {
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).ok()?;
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
                if value.get("result").is_some() {
                    return Some(value);
                }
            }
        }
    }
}

impl Drop for Child {
    /// A subscriber process never outlives the run, also on an early error.
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn bitset_reports_duplicates() {
        let mut seen = Seen::default();
        assert!(seen.insert(0));
        assert!(seen.insert(64));
        assert!(seen.insert(1_000_000));
        assert!(!seen.insert(64));
    }

    #[test]
    fn holes_list_the_unseen_ranges_below_the_highest() {
        let mut s = Seen::default();
        for n in [0, 1, 4, 5, 9, 70] {
            s.insert(n);
        }
        let (max, count, ranges) = s.holes(2);
        assert_eq!(max, Some(70));
        assert_eq!(count, 2 + 3 + 60);
        assert_eq!(ranges, vec![(2, 3), (6, 8)]);
        assert_eq!(Seen::default().holes(4), (None, 0, vec![]));
    }

    #[test]
    fn tally_counts_unique_per_tag_and_bad_headers() {
        let mut t = Tally::default();
        let mut p = [0u8; 16];
        p[8] = 1;
        t.take(&p);
        t.take(&p);
        p[8] = 0;
        t.take(&p);
        t.take(&p[..4]);
        assert_eq!(t.unique, [1, 1]);
        assert_eq!(t.duplicates, 1);
        assert_eq!(t.bad_header, 1);
    }
}
