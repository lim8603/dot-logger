//! One measurement run: build the logger for the mode, start the
//! subscriber processes, drive the load, sample `Health`, shut down, collect
//! the subscribers' own counts and print the JSON line with its verdict.

use crate::args::{self, Config, Mode, Profile};
use crate::client::{Child, unix_ns};
use crate::load::{self, ClassResult, Handle, Job, Raw, Small};
use crate::observe::{self, NetSample, TelSample};
use crate::safety::{DirFacts, RunDir};
use crate::schedule::{Class, Schedule};
use crate::verdict::{self, ClientFacts, Facts, FileFacts};
use dot_logger::adapters::remote::{RemoteLimits, ServerConfig};
use dot_logger::logger::{
    Budget, ChannelOptions, FacadeReport, Logger, NetworkOutput, Retention, Shutdown, WriterQuota,
};
use dot_logger::platform::Requirement;
use dot_logger::profiling::{Counter, Section};
use serde_json::{Value, json};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const MEMORY: usize = 512 << 20;
/// Raw slots of the raw writer: 64, or `--raw-slots` (one run per process).
static RAW_SLOTS: AtomicUsize = AtomicUsize::new(64);
/// Record queue depth of the raw writer: 4, or `--raw-queue`.
static RAW_QUEUE: AtomicUsize = AtomicUsize::new(4);
const SMALL_SLOTS: usize = 16_384;
const SYNC_EVERY: Duration = Duration::from_millis(100);
const START_DELAY: Duration = Duration::from_millis(300);
/// Largest subscription window the default limits allow (8 MiB since
/// TASK-058; the S2 run of TASK-053 had 4 MiB).
const WINDOW_BYTES: usize = 8 << 20;
/// Most records the subscriber asks by default (128 since TASK-058; S2 had 64).
const RECEIVE_RECORDS: usize = 128;

/// The writer quota of one class (the builder and `limits` share it).
fn quota(class: &Class) -> WriterQuota {
    if class.raw {
        WriterQuota::small(RAW_QUEUE.load(Ordering::Relaxed), 256)
            .with_raw(RAW_SLOTS.load(Ordering::Relaxed), class.bytes)
    } else {
        WriterQuota::small(SMALL_SLOTS, class.bytes)
    }
}

/// The limits the builder derives from these quotas (`default_limits`,
/// API §18.11: four connections, subscriptions and commands, 32 KiB messages,
/// one record = the largest slot, every slot's records per subscription) with
/// only the subscription byte window replaced (`--window-mib`). The derivation
/// is crate-private, so this copies it; the JSON records the values used.
fn limits(schedule: &Schedule, subscription_bytes: Option<usize>) -> RemoteLimits {
    let quotas: Vec<WriterQuota> = schedule.classes.iter().map(quota).collect();
    let record = quotas
        .iter()
        .map(|q| q.small_slot_bytes.max(q.raw_slot_bytes))
        .max()
        .unwrap_or(1)
        .max(1);
    let records: usize = quotas.iter().map(|q| q.small_slots + q.raw_slots).sum();
    let slot_bytes: usize = quotas
        .iter()
        .map(|q| q.small_slots * q.small_slot_bytes + q.raw_slots * q.raw_slot_bytes)
        .sum();
    // `None`: the derived default (every slot's bytes and at least 128
    // records of the largest slot, at most 8 MiB).
    let subscription_bytes = subscription_bytes.unwrap_or(
        slot_bytes
            .max(RECEIVE_RECORDS.saturating_mul(record))
            .min(WINDOW_BYTES),
    );
    RemoteLimits {
        connections: 4,
        subscriptions: 4,
        commands: 4,
        message_bytes: 32 * 1024,
        record_bytes: record,
        subscription_records: records.max(RECEIVE_RECORDS),
        subscription_bytes: subscription_bytes.max(record),
        max_age: Duration::from_secs(10),
        request_timeout: Duration::from_secs(5),
    }
}

pub fn main(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", args::USAGE);
        return ExitCode::SUCCESS;
    }
    let cfg = match args::parse(args) {
        Ok(cfg) => cfg,
        Err(error) => return fail(&error),
    };
    RAW_SLOTS.store(cfg.raw_slots, Ordering::Relaxed);
    RAW_QUEUE.store(cfg.raw_queue, Ordering::Relaxed);
    match measure(&cfg) {
        Ok(result) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error),
    }
}

fn fail(error: &str) -> ExitCode {
    eprintln!("dot-logger-throughput: {error}");
    println!(
        "{}",
        json!({"harness": "dot-logger-throughput", "error": error, "lossless": false})
    );
    ExitCode::from(2)
}

/// The subscriber's receive window in records (`--ack-window`, else as many
/// of the largest record as the server's subscription byte window holds, at
/// most [`RECEIVE_RECORDS`]), checked against that window. The window is the one the server
/// really uses: `--window-mib`, else the derived default (`limits(.., None)`):
/// the slots' bytes and at least 128 of the largest record, at most 8 MiB
/// (never below one record).
fn receive_window(
    cfg: &Config,
    schedule: &Schedule,
    explicit: Option<&RemoteLimits>,
) -> Result<usize, String> {
    let max_bytes = schedule.classes.iter().map(|c| c.bytes).max().unwrap_or(1);
    let window_bytes = explicit.map_or_else(
        || limits(schedule, None).subscription_bytes,
        |l| l.subscription_bytes,
    );
    let ack_window = cfg
        .ack_window
        .unwrap_or_else(|| (window_bytes / max_bytes).clamp(1, RECEIVE_RECORDS));
    if cfg.mode.has_subscriber() && ack_window.saturating_mul(max_bytes) > window_bytes {
        return Err(format!(
            "--ack-window {ack_window} x {max_bytes} B exceeds the server's {window_bytes} B subscription window (--window-mib)"
        ));
    }
    Ok(ack_window)
}

fn measure(cfg: &Config) -> Result<Value, String> {
    let schedule = Schedule::new(cfg);
    let window = Duration::from_secs(cfg.seconds);
    let planned_write = (schedule.bytes_per_s() * cfg.seconds as f64) as u64;
    let ring_bytes = cfg.ring_mib << 20;

    // Safety first: nothing is created before the directory passed.
    let dir = match (&cfg.dir, cfg.mode.has_file()) {
        (Some(parent), true) => Some(RunDir::create(parent, planned_write.min(ring_bytes))?),
        _ => None,
    };

    let max_bytes = schedule.classes.iter().map(|c| c.bytes).max().unwrap_or(1);
    // `--window-mib` replaces the derived subscription byte window; the
    // network output's copy ring follows it as it does for any explicit
    // limits (product default), and the JSON records both.
    let explicit_limits = cfg.window_mib.map(|m| {
        limits(
            &schedule,
            Some(usize::try_from(m << 20).unwrap_or(usize::MAX)),
        )
    });
    let ack_window = receive_window(cfg, &schedule, explicit_limits.as_ref())?;
    let server = || ServerConfig {
        enabled: true,
        ..Default::default()
    };

    let mut budget = Budget::new()
        .memory_bytes(MEMORY)
        .drop_deadline(Duration::from_secs(3));
    if cfg.mode.has_file() {
        budget = budget.sync_every(SYNC_EVERY).io_threads(1);
    }
    if let Some(us) = cfg.idle_wait_us {
        budget = budget.idle_wait(Duration::from_micros(us));
    }
    if let Some(ms) = cfg.batch_wait_ms {
        budget = budget.batching(256, Duration::from_millis(ms));
    }
    if !cfg.worker_cpus.is_empty() {
        budget = budget.worker_cpus(&cfg.worker_cpus, Requirement::Optional);
    }
    let mut builder = Logger::builder().budget(budget).telemetry();
    let retention = Retention::ring(ring_bytes).reserve(256 << 20);
    let run_path = dir.as_ref().map(|(run, _)| run.path().to_path_buf());
    let route = |names: &[&str]| ChannelOptions::new().outputs_named(names);
    let network = || match &explicit_limits {
        Some(l) => NetworkOutput::new(server()).limits(l.clone()),
        None => NetworkOutput::new(server()),
    };
    builder = match (cfg.mode, &run_path) {
        (Mode::File, Some(p)) => builder.file_output(p, retention),
        (Mode::Tap, Some(p)) => {
            let builder = builder.file_output(p, retention);
            match &explicit_limits {
                Some(l) => builder.remote_with(server(), l.clone()),
                None => builder.remote(server()),
            }
        }
        (Mode::FileNet, Some(p)) => builder
            .file_output_named("file", p, retention)
            .network_output("net", network()),
        (Mode::Net, _) => builder.network_output("net", network()),
        _ => return Err("internal: file mode without a run directory".into()),
    };
    for class in &schedule.classes {
        let topic = format!("tp/{}", class.name);
        let options = if cfg.mode == Mode::FileNet {
            route(&["file", "net"])
        } else {
            ChannelOptions::new()
        };
        builder = if class.raw {
            builder
                .channel_with::<Raw>(&topic, options)
                .writer_with(class.name, quota(class))
        } else {
            builder
                .channel_with::<Small>(&topic, options)
                .writer_with(class.name, quota(class))
        };
    }
    let plan = builder.plan().map_err(|e| format!("plan: {e:?}"))?;
    let required_bytes = plan.required_bytes;
    let logger = builder.start().map_err(|e| format!("start: {e:?}"))?;

    let mut handles = Vec::new();
    let mut writers = Vec::new();
    for class in &schedule.classes {
        let topic = format!("tp/{}", class.name);
        handles.push(if class.raw {
            Handle::Raw(
                logger
                    .channel::<Raw>(&topic)
                    .map_err(|e| format!("{e:?}"))?,
            )
        } else {
            Handle::Small(
                logger
                    .channel::<Small>(&topic)
                    .map_err(|e| format!("{e:?}"))?,
            )
        });
        writers.push(
            logger
                .take_writer(class.name)
                .map_err(|e| format!("{e:?}"))?,
        );
    }

    // Subscribers first: the window must not start before they are open.
    let mut children = Vec::new();
    if cfg.mode.has_subscriber() {
        let address = logger
            .remote_addr()
            .ok_or("the logger has no listener address")?
            .to_string();
        // The legacy tap has no End event or markers: a plain subscription.
        let markers = cfg.markers && cfg.mode.has_network_output();
        for id in 0..cfg.subscribers {
            children.push(Child::spawn(
                &address,
                ack_window,
                max_bytes,
                id,
                markers,
                cfg.client_threads,
            )?);
        }
        for child in &mut children {
            child.wait_ready(Duration::from_secs(30))?;
        }
    }

    dot_logger::profiling::reset();
    let cpu_before = observe::thread_cpu();
    let start_unix_ns = unix_ns() + START_DELAY.as_nanos() as u64;
    let start = Instant::now() + START_DELAY;
    let done = AtomicUsize::new(0);
    let mut nets: Vec<NetSample> = Vec::new();
    let mut tels: Vec<TelSample> = Vec::new();
    let results: Vec<ClassResult> =
        std::thread::scope(|scope| -> Result<Vec<ClassResult>, String> {
            let joins: Vec<_> = writers
                .drain(..)
                .enumerate()
                .map(|(i, writer)| {
                    let job = Job {
                        schedule: &schedule,
                        class_index: i,
                        class: &schedule.classes[i],
                        handle: handles[i],
                        start,
                        window,
                        done: &done,
                    };
                    std::thread::Builder::new()
                        .name(format!("thr-writer-{}", job.class.name))
                        .spawn_scoped(scope, move || load::run_class(&job, writer))
                        .map_err(|e| format!("spawn writer: {e}"))
                })
                .collect::<Result<_, String>>()?;
            let joins: Vec<_> = joins;
            sleep_until(start);
            let mut tick = 0u64;
            loop {
                let t = start.elapsed().as_secs_f64();
                let health = logger.health();
                nets.extend(observe::net_sample(&health, t));
                tels.extend(observe::tel_sample(&health, t));
                if done.load(Ordering::Acquire) == joins.len() {
                    break;
                }
                tick += 1;
                let next = start + Duration::from_secs(tick);
                while Instant::now() < next && done.load(Ordering::Acquire) < joins.len() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            joins
                .into_iter()
                .map(|j| j.join().map_err(|_| "a writer thread panicked".to_owned()))
                .collect()
        })?;
    let writers_stop_unix_ns = results
        .iter()
        .map(|r| r.finished_unix_ns)
        .max()
        .unwrap_or(0);
    let cpu_after = observe::thread_cpu();
    let last = logger.health();
    // No extra sample here: the loop above took its last one after the
    // writers finished, and a second one a few ms later only duplicates it.
    let health_state = format!("{:?}", last.state);
    let affinity = last.affinity;

    // Shutdown with the subscribers still attached: observation stays open
    // through the drain, the logger's report and the clients' end.
    let shut = Instant::now();
    let mut shutdown_note = String::new();
    let mut closed = false;
    let report: Option<FacadeReport> = match logger.shutdown(Duration::from_secs(cfg.shutdown_s)) {
        Ok(Shutdown::Closed(report)) => {
            closed = true;
            Some(report)
        }
        Ok(Shutdown::Incomplete { report, pending }) => {
            shutdown_note = "deadline passed; waited up to 10 s more".into();
            match pending.wait(Duration::from_secs(10)) {
                Ok(Shutdown::Closed(final_report)) => Some(final_report),
                _ => Some(report),
            }
        }
        Err(error) => {
            shutdown_note = format!("shutdown error: {error}");
            None
        }
    };
    let shutdown_ms = shut.elapsed().as_millis() as u64;
    let client_json: Vec<Value> = children
        .into_iter()
        .map(|c| c.finish(Duration::from_secs(15)))
        .collect();
    let profiling = profiling_json();

    // ---------------------------------------------------------- derived
    let generated: u64 = results.iter().map(|r| r.generated).sum();
    let accepted: u64 = results.iter().map(|r| r.accepted).sum();
    let window_s = cfg.seconds as f64;
    let in_window = |t: f64| (0.0..=window_s + 0.5).contains(&t);
    let series = |f: fn(&NetSample) -> f64| -> Option<(f64, f64)> {
        let points: Vec<(f64, f64)> = nets
            .iter()
            .filter(|s| in_window(s.t_s) && !s.stale)
            .map(|s| (s.t_s, f(s)))
            .collect();
        observe::slope_fit(&points)
    };
    let slopes: Vec<(&'static str, Option<(f64, f64)>)> = if cfg.mode.has_network_output() {
        vec![
            ("ring_pending", series(|s| s.ring_pending as f64)),
            ("in_queue", series(|s| s.in_queue as f64)),
            ("ack_pending", series(|s| s.ack_pending as f64)),
            (
                "subscription_queue",
                series(|s| (s.in_queue + s.ack_pending) as f64),
            ),
        ]
    } else {
        Vec::new()
    };
    let network = report.as_ref().and_then(|r| r.network.as_ref());
    let losses = network.map(|n| {
        let c = &n.counts;
        vec![
            ("ring_full", c.observed.ring_full.records),
            (
                "copy_budget_dropped",
                c.observed.copy_budget_dropped.records,
            ),
            ("output_failed", c.observed.output_failed.records),
            ("no_subscriber", c.ring.no_subscriber.records),
            ("abandoned", c.ring.abandoned.records),
            ("gap", c.subscriptions.gap.records),
            ("too_large", c.subscriptions.too_large.records),
            ("adapter_failed", c.subscriptions.adapter_failed.records),
            ("not_offered", c.subscriptions.not_offered.records),
            ("cut", c.subscriptions.cut.records),
            ("unacked", c.subscriptions.unacked.records),
        ]
    });
    let file = report.as_ref().filter(|_| cfg.mode.has_file()).map(|r| {
        let t = &r.core.totals;
        FileFacts {
            is_success: r.is_success(),
            totals_complete: t.complete == t.assigned
                && t.failed == 0
                && t.dropped == 0
                && t.unknown == 0
                && t.pending == 0,
        }
    });
    let net_report_missing = cfg.mode.has_network_output() && network.is_none();
    let core_success = report.as_ref().map(FacadeReport::is_success);
    let clients: Vec<ClientFacts> = client_json.iter().map(client_facts).collect();
    let mut facts = Facts {
        generated,
        accepted,
        clients,
        losses: losses.clone(),
        net_finalized: network.map(|n| n.finalized),
        slopes: slopes.clone(),
        slope_tolerance: cfg.slope_tolerance,
        slope_sigma: cfg.slope_sigma,
        file,
        shutdown_closed: closed,
        net_report_missing,
        core_success,
    };
    if cfg.mode.has_file() && file.is_none() {
        facts.file = Some(FileFacts::default());
    }
    let verdict = verdict::judge(&facts);
    // Both published: the approved 3-sigma rule above (or the flag's value)
    // and the strict "slope <= tolerance" rule.
    let strict = verdict::judge(&Facts {
        slope_sigma: 0.0,
        ..facts.clone()
    });
    let tap = report.as_ref().and_then(|r| r.tap);
    let tap_json = tap.map(|t| {
        let valid = t.offered.records > 0 && t.finalized;
        let ratio = (t.offered.records > 0).then(|| share(t.gap.records, t.offered.records));
        json!({
            "valid": valid,
            "offered": t.offered.records, "acked": t.acked.records, "gap": t.gap.records,
            "cut": t.cut.records, "unacked": t.unacked.records, "finalized": t.finalized,
            "gap_ratio": ratio,
            "judged_by": "gap ratio over repeats, not lossless",
            "verdict_text": format!(
                "tap: gap {} of {} offered = {} (cut {}, unacked {}, finalized {}, valid {valid})",
                t.gap.records, t.offered.records,
                ratio.map_or("n/a (nothing offered)".to_owned(), |r| format!("{r:.6}")),
                t.cut.records, t.unacked.records, t.finalized
            ),
        })
    });

    let ns_to_ms = |ns: u64| ns as f64 / 1e6;
    let drains: Vec<Value> = client_json
        .iter()
        .map(|c| {
            let at = |key: &str| c.get(key).and_then(Value::as_u64).unwrap_or(0);
            json!({
                "id": c.get("id"),
                // Signed: a client can finish before the writers' last record is accepted.
                "last_rx_after_stop_ms": signed_ms(at("last_rx_unix_ns"), writers_stop_unix_ns),
                "end_after_stop_ms": signed_ms(at("end_unix_ns"), writers_stop_unix_ns),
                "first_rx_after_start_ms": signed_ms(at("first_rx_unix_ns"), start_unix_ns),
            })
        })
        .collect();

    // Samples taken before the first accepted record belong to the setup, not
    // to the window; the counters are cumulative, so later ones still give
    // the window's rate as a difference.
    let tel_in_window: Vec<TelSample> = observe::distinct_tel(&tels)
        .into_iter()
        .filter(|s| in_window(s.t_s) && s.accepted > 0 && !s.stale)
        .collect();
    let file_json = file_json(cfg, report.as_ref(), &tel_in_window, window_s, &results);

    let uname = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let now_s = start_unix_ns / 1_000_000_000;
    let result = json!({
        "harness": "dot-logger-throughput",
        "schema": 1,
        "lossless": verdict.lossless,
        "verdict_state": verdict.state,
        "lossless_strict_state": strict.state,
        "failed": verdict.failed,
        "unchecked": verdict.unchecked,
        "lossless_strict": strict.lossless,
        "failed_strict": strict.failed,
        "slope_rule": format!("tolerance {} + {} sigma (strict: sigma 0)", cfg.slope_tolerance, cfg.slope_sigma),
        "tap": tap_json,
        "conditions": {
            "mode": cfg.mode.name(),
            "profile": match cfg.profile { Profile::H6 => "h6".to_owned(), Profile::Size(b) => format!("size:{b}") },
            "k": (cfg.profile == Profile::H6).then_some(cfg.k),
            "rate_per_s": schedule.rate,
            "classes": schedule.classes.iter().map(|c| json!({
                "name": c.name, "bytes": c.bytes, "raw_original": c.raw, "nominal_per_s": c.per_s,
            })).collect::<Vec<_>>(),
            "seconds": cfg.seconds,
            "seed": cfg.seed,
            "schedule": if schedule.classes.len() > 1 {
                "one stateless generator of (seed, index); 10 frames per 5,010 records, one per 501-record sub-block"
            } else { "one class, evenly spaced" },
            "subscribers": cfg.subscribers,
            "ack_window_records": cfg.mode.has_subscriber().then_some(ack_window),
            "server_limits": cfg.mode.has_subscriber().then(|| {
                let (source, l) = match &explicit_limits {
                    Some(l) => ("--window-mib: the derived limits with subscription_bytes replaced", l.clone()),
                    None => ("derived from the writer quotas (default; values from the harness copy)", limits(&schedule, None)),
                };
                json!({
                    "source": source,
                    "window_mib": cfg.window_mib,
                    "connections": l.connections,
                    "subscriptions": l.subscriptions,
                    "commands": l.commands,
                    "message_bytes": l.message_bytes,
                    "record_bytes": l.record_bytes,
                    "subscription_records": l.subscription_records,
                    "subscription_bytes": l.subscription_bytes,
                    "max_age_s": l.max_age.as_secs(),
                    "request_timeout_s": l.request_timeout.as_secs(),
                    "network_ring": (cfg.mode != Mode::Tap).then(|| json!({
                        "records": l.subscription_records,
                        "bytes": l.subscription_bytes,
                        "source": "NetworkOutput default: one subscription window",
                    })),
                })
            }),
            "payload": "9-byte header (u64 LE sequence + class tag) then filler; raw originals written in place",
            "link": "loopback",
            "tls": false,
            "cpus": std::thread::available_parallelism().map_or(0, std::num::NonZero::get),
            "worker_cpus": cfg.worker_cpus,
            "worker_affinity_applied": affinity,
            "writer_affinity": "none (scheduler decides)",
            "kernel": uname,
            "profiling": true,
            "telemetry": true,
            "start_unix_s": now_s,
            "start_utc": utc(now_s),
            "memory_mib": MEMORY >> 20,
            "required_bytes": required_bytes,
            "small_slots": SMALL_SLOTS,
            "raw_slots": cfg.raw_slots,
            "raw_queue": cfg.raw_queue,
            "client_threads": cfg.client_threads,
            "idle_wait_us": cfg.idle_wait_us,
            "batch_wait_ms": cfg.batch_wait_ms,
            "sync_every_ms": cfg.mode.has_file().then(|| SYNC_EVERY.as_millis() as u64),
            "io_threads": cfg.mode.has_file().then_some(1),
            "ring_mib": cfg.mode.has_file().then_some(cfg.ring_mib),
            "dir": dir.as_ref().map(|(_, f)| dir_json(f)),
            "planned_write_bytes": cfg.mode.has_file().then_some(planned_write),
            "legacy_tap": (cfg.mode == Mode::Tap).then(|| json!({
                "receive_window": "ReceiverConfig.records = ack_window_records",
                "handoff": "every record handed off, ACK per handoff (client default batching)",
            })),
        },
        "input": {
            "generated": generated,
            "by_class": schedule.classes.iter().zip(&results).map(|(c, r)| json!({
                "name": c.name, "generated": r.generated, "accepted": r.accepted,
                "generated_bytes": r.generated * c.bytes as u64,
                "accepted_bytes": r.accepted * c.bytes as u64,
                "share_of_records": share(r.generated, generated),
            })).collect::<Vec<_>>(),
        },
        "rt": {
            "generated": generated,
            "accepted": accepted,
            "refused": results.iter().map(ClassResult::refused_total).sum::<u64>(),
            "skipped": results.iter().map(|r| r.skipped).sum::<u64>(),
            "by_class": schedule.classes.iter().zip(&results).map(|(c, r)| json!({
                "name": c.name,
                "refused": reasons_json(r),
                "late_max_ms": ns_to_ms(r.late_max_ns),
                "writer_cpu_ms": r.cpu_ms,
                "admission_call": r.call.json(),
            })).collect::<Vec<_>>(),
        },
        "clients": client_json,
        "drain": {
            "writers_stop_unix_ns": writers_stop_unix_ns,
            "per_subscriber": drains,
            "shutdown_ms": shutdown_ms,
            "shutdown_closed": closed,
            "shutdown_note": shutdown_note,
        },
        "file": file_json,
        "network": network.map(|n| json!({
            "finalized": n.finalized,
            "reclaimed": n.reclaimed,
            "final": {
                "observed": n.counts.observed.observed.records,
                "copied": n.counts.observed.copied.records,
                "offered": n.counts.subscriptions.offered.records,
                "enqueued": n.counts.subscriptions.enqueued.records,
                "sent": n.counts.subscriptions.sent.records,
                "acked": n.counts.subscriptions.acked.records,
                "switched_off": n.counts.observed.switched_off.records,
                "filtered": n.counts.subscriptions.filtered.records,
                "stale": n.counts.stale,
                "observer_conserved": n.counts.observed.is_conserved(),
                "ring_conserved": n.counts.ring.is_conserved(),
                "subscriptions_conserved": n.counts.subscriptions.is_conserved(),
            },
            "losses": losses.as_ref().map(|l| l.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()),
        })),
        "queues": cfg.mode.has_network_output().then(|| json!({
            "slope_window_s": window_s,
            "slope_tolerance": cfg.slope_tolerance,
            "slope_sigma": cfg.slope_sigma,
            "slopes_per_s": slopes.iter().map(|(k, v)| (k.to_string(), json!(v.map(|x| x.0)))).collect::<serde_json::Map<_, _>>(),
            "slope_stderr": slopes.iter().map(|(k, v)| (k.to_string(), json!(v.map(|x| x.1)))).collect::<serde_json::Map<_, _>>(),
            "samples": nets.iter().map(|s| json!({
                "t": s.t_s, "observed": s.observed, "copied": s.copied, "offered": s.offered,
                "ring_pending": s.ring_pending, "ring_pending_bytes": s.ring_pending_bytes,
                "in_queue": s.in_queue, "ack_pending": s.ack_pending,
                "ring_full": s.ring_full, "copy_budget_dropped": s.copy_budget_dropped,
                "no_subscriber": s.no_subscriber, "gap": s.gap, "cut": s.cut,
                "unacked": s.unacked, "abandoned": s.abandoned, "stale": s.stale,
            })).collect::<Vec<_>>(),
        })),
        "profiling": profiling,
        "threads_cpu": observe::cpu_delta_ms(&cpu_before, &cpu_after),
        "health_state_before_shutdown": health_state,
    });
    // `dir` (and with it everything the run wrote) is removed here, after the
    // result is built, also when an earlier step returned an error.
    drop(dir);
    Ok(result)
}

fn sleep_until(at: Instant) {
    let now = Instant::now();
    if at > now {
        std::thread::sleep(at - now);
    }
}

fn signed_ms(later_ns: u64, earlier_ns: u64) -> f64 {
    if later_ns == 0 {
        return f64::NAN;
    }
    // Subtract as integers: Unix nanoseconds exceed an f64 mantissa.
    (i128::from(later_ns) - i128::from(earlier_ns)) as f64 / 1e6
}

fn share(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn reasons_json(r: &ClassResult) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("total".into(), json!(r.refused_total()));
    for (name, n) in load::REASONS.iter().zip(r.refused) {
        if n > 0 {
            map.insert((*name).to_owned(), json!(n));
        }
    }
    Value::Object(map)
}

fn dir_json(f: &DirFacts) -> Value {
    json!({
        "path": f.canonical,
        "kind": f.kind,
        "free_bytes": f.free_bytes,
        "needed_bytes": f.needed_bytes,
    })
}

fn client_facts(c: &Value) -> ClientFacts {
    let n = |key: &str| c.get(key).and_then(Value::as_u64).unwrap_or(0);
    let end = c.get("end").and_then(Value::as_str).unwrap_or("no result");
    let markers = c.get("markers").and_then(Value::as_bool).unwrap_or(false);
    let event = c.get("end_event").filter(|e| !e.is_null());
    let reason = event.and_then(|e| e.get("reason")).and_then(Value::as_str);
    // A marker stream must show End with reason Shutdown; a plain stream has
    // no End event and the server closing it reads as `gone`.
    let (ended, end_note) = match (markers, end, reason) {
        (true, "end", Some("Shutdown")) => (true, String::new()),
        (true, "end", other) => (
            false,
            format!("End event reason {other:?}, expected Shutdown"),
        ),
        (false, "end" | "gone", _) => (true, String::new()),
        _ => (
            false,
            format!("ended by {end:?}, not by the stream's own end"),
        ),
    };
    // The End event's count is the client's whole view (`flush` fails exactly
    // when it is above 0), so it is not added to the flush result again.
    let ack_unknown = match event {
        Some(e) => e.get("ack_unknown").and_then(Value::as_u64).unwrap_or(0),
        None => n("handoff_ack_unknown").max(u64::from(
            c.get("flush")
                .and_then(Value::as_str)
                .is_some_and(|f| f != "ok"),
        )),
    };
    ClientFacts {
        id: n("id") as usize,
        unique: n("unique_total"),
        duplicates: n("duplicates"),
        bad_header: n("bad_header"),
        gap_events: n("gap_events"),
        ended,
        end_note,
        ack_unknown,
        reported: c.get("result").and_then(Value::as_bool) != Some(false),
    }
}

/// File-side completion, measured directly from the logger's own one-second
/// completion counters, plus the end-of-run totals.
fn file_json(
    cfg: &Config,
    report: Option<&FacadeReport>,
    tel: &[TelSample],
    window_s: f64,
    results: &[ClassResult],
) -> Value {
    if !cfg.mode.has_file() {
        return Value::Null;
    }
    let points = |f: fn(&TelSample) -> f64| -> Vec<(f64, f64)> {
        tel.iter().map(|s| (s.at_ns as f64 / 1e9, f(s))).collect()
    };
    let rate_ls = observe::slope(&points(|s| s.complete as f64));
    let rate_ends = match (tel.first(), tel.last()) {
        (Some(a), Some(b)) if b.at_ns > a.at_ns => {
            Some((b.complete - a.complete) as f64 / ((b.at_ns - a.at_ns) as f64 / 1e9))
        }
        _ => None,
    };
    // Bytes per completed record over the same samples (the mix is two sizes
    // in H6, so the mean of the window's accepted records stands in).
    let mean_bytes = match (tel.first(), tel.last()) {
        (Some(a), Some(b)) if b.accepted > a.accepted => {
            Some((b.accepted_bytes - a.accepted_bytes) as f64 / (b.accepted - a.accepted) as f64)
        }
        _ => None,
    };
    let accepted: u64 = results.iter().map(|r| r.accepted).sum();
    let totals = report.map(|r| {
        let t = &r.core.totals;
        json!({
            "assigned": t.assigned, "complete": t.complete, "failed": t.failed,
            "dropped": t.dropped, "unknown": t.unknown, "pending": t.pending,
        })
    });
    json!({
        "definition": "rate = completed assignments per second over the in-window one-second samples of the logger's completion counters",
        "complete_rate_per_s_slope": rate_ls,
        "complete_rate_per_s_ends": rate_ends,
        "complete_bytes_per_s_derived": rate_ls.zip(mean_bytes).map(|(r, b)| r * b),
        "mean_record_bytes_window": mean_bytes,
        "samples_in_window": tel.len(),
        "complete_per_s_overall": report.map(|r| r.core.totals.complete as f64 / window_s),
        "accepted_per_s_overall": accepted as f64 / window_s,
        "totals": totals,
        "is_success": report.map(FacadeReport::is_success),
        "files_late": report.map(|r| r.files_late),
        "io_failed": report.map(|r| r.io_failed),
        "worker_failed": report.map(|r| r.worker_failed),
        "samples": tel.iter().map(|s| json!({
            "t": s.t_s, "at_ns": s.at_ns, "accepted": s.accepted, "accepted_bytes": s.accepted_bytes,
            "rejected_capacity": s.rejected_capacity, "assigned": s.assigned,
            "complete": s.complete, "stale": s.stale,
        })).collect::<Vec<_>>(),
    })
}

/// Logger-process `profiling` totals. The client runs in its own process, so
/// the `Client*` entries here stay 0 by design.
fn profiling_json() -> Value {
    use dot_logger::profiling::{count, timing};
    let oc = timing(Section::ObserveCopy);
    let sections: Vec<Value> = Section::ALL
        .iter()
        .map(|s| crate::client::section_json(*s))
        .collect();
    let counters: serde_json::Map<String, Value> = Counter::ALL
        .iter()
        .map(|c| (format!("{c:?}"), json!(count(*c))))
        .collect();
    json!({
        "scope": "logger process only; the subscriber's Client* sections are in clients[].profiling",
        "on": true,
        "not_covered": "not timed per record: the writers' admission (sampled in rt.admission_call), the dispatcher's other work, file IO and the server's runtime (threads_cpu has their CPU only); the L1 copy is Section ObserveCopy",
        "sections": sections,
        "counters": counters,
        "observe_copy": json!({
            "section": "ObserveCopy",
            "copies": oc.count,
            "total_ns": oc.total_ns,
            "ns_per_copied_record": oc.total_ns.checked_div(oc.count),
            "max_ns": oc.max_ns,
            "note": "one record's payload write and entry publish in the copy ring; clock reads (~tens of ns) are inside",
        }),
    })
}

/// `YYYY-MM-DDTHH:MM:SSZ` of a Unix time (proleptic Gregorian, UTC).
fn utc(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args;

    /// Required bytes of a network-only plan for these classes.
    fn required(schedule: &Schedule, net: NetworkOutput) -> usize {
        let mut builder = Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(MEMORY)
                    .drop_deadline(Duration::from_secs(3)),
            )
            .network_output("net", net);
        for class in &schedule.classes {
            let topic = format!("tp/{}", class.name);
            builder = if class.raw {
                builder
                    .channel_with::<Raw>(&topic, ChannelOptions::new())
                    .writer_with(class.name, quota(class))
            } else {
                builder
                    .channel_with::<Small>(&topic, ChannelOptions::new())
                    .writer_with(class.name, quota(class))
            };
        }
        builder
            .plan()
            .unwrap_or_else(|e| panic!("plan: {e:?}"))
            .required_bytes
    }

    /// The copy of `default_limits` must charge what the builder derives
    /// itself (subscription and ring buffers are in the plan), so a product
    /// change to the derivation fails here instead of skewing `--window-mib`.
    #[test]
    fn limits_copy_charges_what_the_builder_derives() {
        let server = || ServerConfig {
            enabled: true,
            ..Default::default()
        };
        for profile in ["h6", "size:64", "size:4096", "size:65536", "size:1048576"] {
            let cfg = args::parse(&["--mode", "net", "--profile", profile].map(str::to_owned))
                .unwrap_or_else(|e| panic!("{e}"));
            let schedule = Schedule::new(&cfg);
            let derived = required(&schedule, NetworkOutput::new(server()));
            let copied = required(
                &schedule,
                NetworkOutput::new(server()).limits(limits(&schedule, None)),
            );
            assert_eq!(derived, copied, "{profile}");
            let wider = required(
                &schedule,
                NetworkOutput::new(server()).limits(limits(&schedule, Some(16 << 20))),
            );
            assert!(wider > derived, "{profile}: a 16 MiB window must cost more");
        }
    }

    /// The receive window is checked against the window the server derives,
    /// not a fixed size (REV-104 RV-419). Defaults follow the 8 MiB derived
    /// window and 128 records (TASK-058); the S2 conditions of TASK-053
    /// (raw data `ack_window_records`) are reproduced with explicit flags.
    #[test]
    fn receive_window_follows_the_derived_subscription_window() {
        let window = |extra: &[&str]| {
            let mut a = vec!["--mode", "net"];
            a.extend_from_slice(extra);
            let cfg = args::parse(&a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
                .unwrap_or_else(|e| panic!("{e}"));
            let schedule = Schedule::new(&cfg);
            let explicit = cfg.window_mib.map(|m| {
                limits(
                    &schedule,
                    Some(usize::try_from(m << 20).unwrap_or(usize::MAX)),
                )
            });
            receive_window(&cfg, &schedule, explicit.as_ref())
        };
        // Defaults: 128 records (the derived window holds at least 128 of
        // the largest record up to 8 MiB); 1 MiB records fill 8 MiB with 8.
        for (profile, records) in [
            ("h6", 128),
            ("size:64", 128),
            ("size:256", 128),
            ("size:4096", 128),
            ("size:65536", 128),
            ("size:1048576", 8),
        ] {
            assert_eq!(window(&["--profile", profile]), Ok(records), "{profile}");
        }
        // S2 (TASK-053) conditions: a 4 MiB window and 64 records.
        for profile in ["h6", "size:256", "size:4096", "size:65536"] {
            assert_eq!(
                window(&[
                    "--profile",
                    profile,
                    "--window-mib",
                    "4",
                    "--ack-window",
                    "64"
                ]),
                Ok(64),
                "{profile}"
            );
        }
        assert_eq!(
            window(&[
                "--profile",
                "h6",
                "--window-mib",
                "8",
                "--ack-window",
                "128"
            ]),
            Ok(128)
        );
        // An 8 MiB record gets an 8 MiB derived window: one record fits.
        assert_eq!(window(&["--profile", "size:8388608"]), Ok(1));
        // `size:64` derives 1 MiB, so 32768 x 64 B (2 MiB) is refused here,
        // not at the server's subscribe.
        let Err(err) = window(&["--profile", "size:64", "--ack-window", "32768"]) else {
            panic!("2 MiB of 64 B records must exceed the 1 MiB window");
        };
        assert!(err.contains("1048576 B subscription window"), "{err}");
        assert_eq!(
            window(&["--profile", "size:64", "--ack-window", "16384"]),
            Ok(16384)
        );
    }

    #[test]
    fn utc_formats_known_instants() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_766_102_400), "2025-12-19T00:00:00Z");
        assert_eq!(utc(951_782_400 + 86_399), "2000-02-29T23:59:59Z");
    }
}
