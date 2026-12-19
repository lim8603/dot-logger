//! Periodic `Health` samples, queue slopes, per-thread CPU time and the
//! small statistics helpers the report needs.

use dot_logger::logger::Health;
use dot_logger::telemetry::Observation;

/// Network accounting at one instant (MS-013 section 5.11 observation points).
#[derive(Clone, Copy, Debug, Default)]
pub struct NetSample {
    /// Seconds since the measured window began.
    pub t_s: f64,
    /// L1 `observed` (records).
    pub observed: u64,
    /// L1 `copied`.
    pub copied: u64,
    /// L3 `offered`.
    pub offered: u64,
    /// L2 ring length (records) and payload bytes.
    pub ring_pending: u64,
    pub ring_pending_bytes: u64,
    /// L3 queued or partly sent now, and sent but not yet ACKed.
    pub in_queue: u64,
    pub ack_pending: u64,
    pub ring_full: u64,
    pub copy_budget_dropped: u64,
    pub no_subscriber: u64,
    pub gap: u64,
    pub cut: u64,
    pub unacked: u64,
    pub abandoned: u64,
    /// A stage was the previous consistent snapshot.
    pub stale: bool,
}

/// The one-second capture and completion counters at one instant.
#[derive(Clone, Copy, Debug, Default)]
pub struct TelSample {
    /// The logger's own sample time, nanoseconds since logger start.
    pub at_ns: u64,
    pub t_s: f64,
    pub accepted: u64,
    pub accepted_bytes: u64,
    pub rejected_capacity: u64,
    pub assigned: u64,
    pub complete: u64,
    pub stale: bool,
}

pub fn net_sample(health: &Health, t_s: f64) -> Option<NetSample> {
    let n = health.network.as_ref()?;
    Some(NetSample {
        t_s,
        observed: n.observed.observed.records,
        copied: n.observed.copied.records,
        offered: n.subscriptions.offered.records,
        ring_pending: n.ring.ring_pending.records,
        ring_pending_bytes: n.ring.ring_pending.bytes,
        in_queue: n.subscriptions.in_queue.records,
        ack_pending: n.subscriptions.ack_pending.records,
        ring_full: n.observed.ring_full.records,
        copy_budget_dropped: n.observed.copy_budget_dropped.records,
        no_subscriber: n.ring.no_subscriber.records,
        gap: n.subscriptions.gap.records,
        cut: n.subscriptions.cut.records,
        unacked: n.subscriptions.unacked.records,
        abandoned: n.ring.abandoned.records,
        stale: n.stale,
    })
}

pub fn tel_sample(health: &Health, t_s: f64) -> Option<TelSample> {
    let (sample, stale) = match health.telemetry? {
        Observation::Observed(s) => (s, false),
        Observation::Stale(s) => (s, true),
        Observation::Unavailable(_) => return None,
    };
    let capture = match sample.capture {
        Observation::Observed(c) | Observation::Stale(c) => c,
        Observation::Unavailable(_) => return None,
    };
    let outputs = match sample.outputs {
        Observation::Observed(o) | Observation::Stale(o) => o,
        Observation::Unavailable(_) => return None,
    };
    Some(TelSample {
        at_ns: sample.at_ns,
        t_s,
        accepted: capture.accepted,
        accepted_bytes: capture.accepted_bytes,
        rejected_capacity: capture.rejected_capacity,
        assigned: outputs.assigned,
        complete: outputs.complete,
        stale,
    })
}

/// Least-squares slope of `points` (value per second) and its standard
/// error; `None` below three points or without time spread.
pub fn slope_fit(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f64;
    let (st, sv) = points
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    let (mt, mv) = (st / n, sv / n);
    let (num, den) = points.iter().fold((0.0, 0.0), |a, p| {
        (a.0 + (p.0 - mt) * (p.1 - mv), a.1 + (p.0 - mt) * (p.0 - mt))
    });
    if den <= 1e-9 {
        return None;
    }
    let slope = num / den;
    let residual: f64 = points
        .iter()
        .map(|p| {
            let fitted = mv + slope * (p.0 - mt);
            (p.1 - fitted) * (p.1 - fitted)
        })
        .sum();
    Some((slope, (residual / (n - 2.0) / den).sqrt()))
}

/// The slope alone.
pub fn slope(points: &[(f64, f64)]) -> Option<f64> {
    slope_fit(points).map(|(s, _)| s)
}

/// Distinct sample instants only: the logger publishes one sample a second
/// and a faster reader sees the same one again.
pub fn distinct_tel(samples: &[TelSample]) -> Vec<TelSample> {
    let mut out: Vec<TelSample> = Vec::new();
    for s in samples {
        if out.last().is_none_or(|l| l.at_ns != s.at_ns) {
            out.push(*s);
        }
    }
    out
}

/// Fixed log2 histogram of nanoseconds; no allocation on the sampling path.
#[derive(Clone, Debug)]
pub struct Hist {
    pub buckets: [u64; 40],
    pub max_ns: u64,
    pub sum_ns: u128,
    pub count: u64,
}

impl Default for Hist {
    fn default() -> Self {
        Self {
            buckets: [0; 40],
            max_ns: 0,
            sum_ns: 0,
            count: 0,
        }
    }
}

impl Hist {
    pub fn add(&mut self, ns: u64) {
        let bucket = (64 - ns.max(1).leading_zeros()) as usize;
        self.buckets[bucket.min(39)] += 1;
        self.max_ns = self.max_ns.max(ns);
        self.sum_ns += u128::from(ns);
        self.count += 1;
    }
    /// Upper bound (ns) of the bucket holding quantile `q`.
    pub fn quantile_ns(&self, q: f64) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let target = (self.count as f64 * q).ceil() as u64;
        let mut seen = 0;
        for (i, n) in self.buckets.iter().enumerate() {
            seen += n;
            if seen >= target {
                return 1u64 << i;
            }
        }
        self.max_ns
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "sampled": self.count,
            "mean_ns": if self.count == 0 { 0 } else { (self.sum_ns / u128::from(self.count)) as u64 },
            "p50_ns_upper": self.quantile_ns(0.5),
            "p99_ns_upper": self.quantile_ns(0.99),
            "max_ns": self.max_ns,
        })
    }
}

/// User and system CPU ticks of every thread of this process.
pub fn thread_cpu() -> Vec<(u64, String, u64)> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return out;
    };
    for entry in dir.flatten() {
        let Ok(tid) = entry.file_name().to_string_lossy().parse::<u64>() else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        if let Some((comm, ticks)) = parse_stat(&stat) {
            out.push((tid, comm, ticks));
        }
    }
    out
}

/// CPU milliseconds the calling thread has used so far (100 Hz ticks).
pub fn own_cpu_ms() -> u64 {
    std::fs::read_to_string("/proc/thread-self/stat")
        .ok()
        .and_then(|s| parse_stat(&s))
        .map_or(0, |(_, ticks)| ticks * 10)
}

/// `(comm, utime + stime)` of one `/proc/<pid>/task/<tid>/stat` line. The
/// name sits in parentheses and may itself contain spaces and parentheses.
fn parse_stat(stat: &str) -> Option<(String, u64)> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let comm = stat.get(open + 1..close)?.to_owned();
    let rest: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
    // After the name: state is field 3, utime 14, stime 15 (1-based).
    let utime = rest.get(11)?.parse::<u64>().ok()?;
    let stime = rest.get(12)?.parse::<u64>().ok()?;
    Some((comm, utime + stime))
}

/// CPU milliseconds per thread name between two snapshots (ticks assumed at
/// 100 Hz, the Linux default).
pub fn cpu_delta_ms(
    before: &[(u64, String, u64)],
    after: &[(u64, String, u64)],
) -> serde_json::Value {
    let mut rows: Vec<(String, u64)> = Vec::new();
    for (tid, comm, ticks) in after {
        let base = before
            .iter()
            .find(|(t, _, _)| t == tid)
            .map_or(0, |(_, _, b)| *b);
        let ms = ticks.saturating_sub(base) * 10;
        match rows.iter_mut().find(|(c, _)| c == comm) {
            Some((_, total)) => *total += ms,
            None => rows.push((comm.clone(), ms)),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.1));
    serde_json::Value::Array(
        rows.into_iter()
            .map(|(name, ms)| serde_json::json!({"thread": name, "cpu_ms": ms}))
            .collect(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn slope_of_a_line_and_of_a_flat_series() {
        let up: Vec<(f64, f64)> = (0..10)
            .map(|i| (f64::from(i), 3.0 * f64::from(i) + 1.0))
            .collect();
        assert!((slope(&up).unwrap() - 3.0).abs() < 1e-9);
        let flat: Vec<(f64, f64)> = (0..10).map(|i| (f64::from(i), 5.0)).collect();
        assert!(slope(&flat).unwrap().abs() < 1e-9);
        assert!(slope(&up[..2]).is_none());
        // A noisy flat series has a slope inside its own noise band.
        let noisy = [
            (0.0, 0.0),
            (1.0, 1.0),
            (2.0, 0.0),
            (3.0, 1.0),
            (4.0, 0.0),
            (5.0, 2.0),
        ];
        let (s, se) = slope_fit(&noisy).unwrap();
        assert!(s > 0.0 && s < 3.0 * se, "{s} {se}");
        let (s, se) = slope_fit(&up).unwrap();
        assert!(se < 1e-9 && s > 2.9);
    }

    #[test]
    fn stat_line_with_awkward_name_parses() {
        let line = "123 (dot (net) 1) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 1 0 100 0";
        let (comm, ticks) = parse_stat(line).unwrap();
        assert_eq!(comm, "dot (net) 1");
        assert_eq!(ticks, 300);
    }

    #[test]
    fn histogram_quantiles_bound_the_samples() {
        let mut h = Hist::default();
        for ns in [100, 200, 400, 800, 1_000_000] {
            h.add(ns);
        }
        assert_eq!(h.count, 5);
        assert!(h.quantile_ns(0.5) >= 400);
        assert!(h.quantile_ns(0.99) >= 1_000_000);
    }
}
