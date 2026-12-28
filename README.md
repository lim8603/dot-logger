# dot-logger

Bounded logging and telemetry for robotics, in Rust.

Real-time threads hand records off without waiting or allocating. A default
worker writes them to standard [MCAP](https://mcap.dev) files that Foxglove,
Lichtblick and the `mcap` tools read directly. Every queue, pool, file and
reservation has a declared limit, and every record that does not make it is
counted rather than silently lost.

> **Status:** pre-release (0.2). The API may still change. Linux is the
> measured platform, and CI passes on Linux, Windows and macOS; see
> [Verification](#verification). Licensed under MIT or
> Apache-2.0; see [License](#license).

## Features

- **Real-time safe capture.** `try_log` never blocks or allocates. A full
  queue is a counted rejection. Important records can have reserved slots.
- **Bounded memory.** Memory partitions, queues and file budgets are declared
  up front. Presets compute them from a control-loop rate.
- **Choice of outputs.** Files, one network output that streams to gRPC
  subscribers, or both. The network output counts every copy it could not
  deliver and can be switched off and on while the logger runs. Settings come
  from code, a TOML option file, or both.
- **Standard files.** Records are stored as native MCAP with your own schema
  and encoding (for example protobuf, JSON or raw bytes). Loss counters and
  record metadata are stored in the same file.
- **Retention.** Ring retention, event windows that keep a period before and
  after a mark, rotation when the configuration changes, and
  [recovery](crates/dot-logger-cli/README.md#recovery) of interrupted files
  into new files.
- **Live and recorded access.** An optional gRPC server for subscribe, query,
  replay and status; the `dot-logger` CLI; and a Rust client library.
- **Visualization.** `dot-logger-viewer` streams live or recorded data to
  Foxglove or Lichtblick and serves a read-only operations dashboard.
- **Operations.** Runtime level and sampling changes, telemetry windows,
  before/after comparison, file-system checks, and an emergency flush on a
  power alarm.
- **Integrations.** `tracing`/`log` input. InfluxDB v2 writes and numeric
  queries on the advanced path (`adapters::influxdb`); the default `Logger`
  has no database output.

## Workspace

| Crate | What it is |
|---|---|
| [`dot-logger`](crates/dot-logger) | The library: capture, storage, query/replay, adapters and telemetry |
| [`dot-logger-cli`](crates/dot-logger-cli) | The `dot-logger` command: status, query, replay, tail, recover, loss, compare, checks |
| [`dot-logger-client`](crates/dot-logger-client) | Rust client for the gRPC server and for offline files |
| [`dot-logger-viewer`](crates/dot-logger-viewer) | Foxglove WebSocket bridge and operations dashboard |

## Getting started

Rust 1.85 or newer is required. dot-logger is not published on crates.io yet;
use it as a git dependency pinned to a release tag (see
[CHANGELOG.md](CHANGELOG.md)):

```toml
[dependencies]
dot-logger = { git = "https://github.com/lim8603/dot-logger", tag = "v0.2.0" }
```

dot-logger's dependencies are version ranges, so Cargo picks their newest
compatible releases. On Rust 1.85 itself, a project on edition 2021 should set
`resolver = "3"` in its `[package]` (or `[workspace]`) so Cargo picks releases
that still support 1.85; edition 2024 projects already do, and a committed
`Cargo.lock` keeps whatever versions it records.

`dot_logger::logger` is the default path. This is the complete L1 recipe,
[`examples/recipes/l1_file.rs`](examples/recipes/l1_file.rs):

<!-- recipe:l1_file.rs -->
```rust
//! L1 recipe: record typed messages from a real-time thread into
//! files and judge the shutdown. No support module, `unsafe` or lifetimes.
use dot_logger::logger::{EncodeError, Logger, Preset, Record, Retention, Schema};
use std::time::Duration;

/// Your message type and its encoding (not counted as integration code).
struct Pose {
    x: f32,
    y: f32,
}
impl Record for Pose {
    const SCHEMA: Schema = Schema::new(0x504f_5345, 1, "le-f32x2");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let out = out.get_mut(..8).ok_or(EncodeError)?;
        out[..4].copy_from_slice(&self.x.to_le_bytes());
        out[4..].copy_from_slice(&self.y.to_le_bytes());
        Ok(8)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let logger = Logger::builder()
        .preset(Preset::control(1000)) // 1 kHz control loop: fills memory, sync and drop limits
        .file_output(std::env::temp_dir(), Retention::ring(64 << 20)) // an existing directory
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()?;
    let pose = logger.channel::<Pose>("robot/pose")?;
    let mut writer = logger.take_writer("control")?;
    let rt = std::thread::spawn(move || {
        for x in (0..1000).map(|i| i as f32) {
            // Never waits or allocates; a full queue is a counted rejection.
            let _ = writer.try_log(pose, &Pose { x, y: 0.0 });
        }
    });
    rt.join().map_err(|_| "control thread panicked")?;
    match logger.shutdown(Duration::from_secs(5))? {
        shutdown if shutdown.is_success() => Ok(()),
        shutdown => Err(format!("records not all synchronized: {shutdown:?}").into()),
    }
}
```
<!-- /recipe -->

```sh
cargo run --locked -p dot-logger --example recipe_l1_file
```

- `Preset::control(1000)` fills in memory, sync interval, shutdown deadline
  and writer quotas for a 1 kHz loop. Use `Budget` to set them yourself.
- `try_log` never waits. When the queue is full the record is rejected and
  counted.
- `shutdown(..).is_success()` is true only when every record was written,
  synchronized and published in the files before the deadline.

## Recipes

Each recipe is a complete program kept small on purpose. A check script
counts its lines (after rustfmt, without `use`, comments, blank lines and the
message type) and the `dot_logger` names it uses.

| Recipe | Shows | Limit | Now |
|---|---|---|---|
| [`l1_file.rs`](examples/recipes/l1_file.rs) | Typed records from a real-time thread into files, judged shutdown | ≤ 20 lines, ≤ 6 names | 20, 6 |
| [`l2_rt_writers.rs`](examples/recipes/l2_rt_writers.rs) | Two real-time writers, zero-copy frames from a loaned slot | ≤ 40 lines, ≤ 10 names | 40, 7 |
| [`l3_tracing.rs`](examples/recipes/l3_tracing.rs) | L1 plus `tracing`/`log` input | ≤ 6 lines more than L1 | +3 |
| [`l3_remote.rs`](examples/recipes/l3_remote.rs) | L1 plus a loopback gRPC server | ≤ 6 lines more than L1 | +5 |
| [`l3_network.rs`](examples/recipes/l3_network.rs) | L1 without files: records go only to a loopback gRPC server's subscribers | ≤ 6 lines more than L1 | +6 |

```sh
cargo run --locked -p dot-logger --example recipe_l2_rt_writers
cargo run --locked -p dot-logger --features tracing-adapter --example recipe_l3_tracing
cargo run --locked -p dot-logger --features remote --example recipe_l3_remote
cargo run --locked -p dot-logger --features remote --example recipe_l3_network
```

The L3 remote and network recipes print their server address and exit after
writing; with nobody subscribed, the network recipe reports its 1,000 copies
as lost. To try subscriptions, use the longer-running `live_host` example described in
[Live view and dashboard](#live-view-and-dashboard).

## Options on the default path

Add these only when you need them. They are documented on
`LoggerBuilder`, `ChannelOptions`, `WriterQuota` and `EventWindow`.

```rust
let log_dir = project_root.join(".logger");
std::fs::create_dir_all(&log_dir)?;
let logger = Logger::builder()
    .budget(budget)
    .file_output(&log_dir, Retention::ring(4 << 30)
        .events(EventWindow::new(Duration::from_secs(30), Duration::from_secs(10))
            .hold(Duration::from_secs(3600))
            .limits(8, 512 << 20)))                       // keep 30 s before and 10 s after a mark
    .channel_with::<Status>("robot/status", ChannelOptions::new()
        .minimum(Level::Info)                             // below Info is skipped
        .important_from(Level::Warn))                     // Warn and above are Important
    .writer_with("control", WriterQuota::small(64, 256).important(8)) // reserved Important slots
    .start()?;
writer.try_log(alarm.important(), &msg)?;                 // mark one record Important
let revision = logger.set_channel(alarm, Level::Warn, 3)?; // change level and Normal sampling
let mark = logger.mark_event()?;                          // protect [-30 s, +10 s] around now
```

- **Important records** are protected from saturation only when the writer
  reserves slots (`WriterQuota::important`). Using `important_from` without a
  reserve makes `plan()` report `PlanWarning::NoImportantReserve`.
- **Level and sampling** changes return the posted configuration revision.
  Normal records keep the first and every `sample_every`-th record (1 keeps
  all); Important records are never sampled, but the minimum level applies to
  them too. Files rotate at the revision boundary.
- **Idle writers** apply a new configuration on their next `try_log`. A writer
  you took that stays idle can make a later change return `ConfigError::Busy`;
  call `writer.refresh()` on its thread from time to time. A posted revision
  does not mean the files are synchronized.
- **Event windows:** call `mark_event` on an ordinary thread (a real-time
  thread can signal one). Protection ends after `hold` or on `release_event`.

A host application can pass a `.logger/` directory under its own project root,
as above; the name dot-logger comes from that quiet `.logger/` folder.

## Option files

With the `config-file` feature, an option file can decide outputs, channel
policies, writer quotas and the budget, so the same program writes files,
streams over the network or both depending on the file it is given. The code
still registers channel types and writer names:

```rust
let config = LoggerConfig::from_toml_path("robot/logger.toml")?;
let logger = Logger::builder()
    .channel::<Pose>("robot/pose")
    .writer("control")
    .config(config)          // merged with the code in call order
    .start()?;
```

```toml
version = 1

[budget]
memory = "64 MiB"
sync_every = "20 ms"
drop_deadline = "3 s"
writer_quota = { small_slots = 64, small_slot_bytes = 64 }

[[output]]
name = "disk"
kind = "file"
directory = "logs"            # relative to this file; must already exist
retention = { ring = "64 MiB" }

[channel."robot/pose"]
minimum = "info"
```

- **Merging:** `LoggerBuilder::config` can be called more than once, mixed
  with code, in call order. A configuration with outputs replaces every
  output declared before it; channel policy fields and budget fields
  override one by one; a writer quota replaces the earlier one.
  `LoggerBuilder::explain()` tells where each value came from. A topic or
  writer that only the file names is refused (`StartError::Undeclared`).
- **Outputs and existing code:** a configuration without outputs keeps the
  current list, and outputs declared in code after a replacement are
  appended. Once a configuration replaced the outputs, a channel's final
  selection must name them (`outputs = ["disk"]` in the file, or
  `ChannelOptions::outputs_named`); a numeric `ChannelOptions::outputs(&[0])`
  left from code is refused (`StartError::InvalidOutputs`) until the file or
  code selects that channel by name.
- **Values:** sizes are integers or `"<n> B|KiB|MiB|GiB|TiB"`, durations
  `"<n> ns|us|ms|s|min|h"`. Unknown keys are refused. A file is at most
  1 MiB. A `kind = "network"` output also needs the `remote` feature.
- **Secrets** are referenced, never written in the file: a token
  `{ env = "VAR" }` or `{ path = "token.txt" }`, and `tls_cert_path` /
  `tls_key_path`. They are read only after the whole file passed the schema.
- **Errors** (`ConfigFileError`) name a kind and, when known, a line and
  column — never the file's text, a value, a path or a variable name.
  Checks run in steps: reading the file (`Io`, `TooLarge`: no position),
  parsing (`Syntax`), the schema, then the secrets. In the schema step the
  first problem in the document is reported, except that a missing or wrong
  `version` comes first (missing: no position) and a literal secret key
  comes first in its table; any other missing key is placed at the start of
  its table, and in an output whose `kind` is
  wrong or unsupported only `name` is checked besides it. A secret that
  cannot be read points at its `env`, `path` or `tls_*_path` key.

[`examples/config_file.rs`](examples/config_file.rs) runs with
[`examples/config/logger.toml`](examples/config/logger.toml) from a temporary
directory of its own:

```sh
cargo run --locked -p dot-logger --features config-file --example config_file
```

The same file shows a network output in comments. To try files and network
together, copy the file, create `logs` next to it, uncomment the network
block and the channel's `outputs = ["disk", "net"]` line (without it the
channel goes to the file output only), set `ROBOT_LOGGER_TOKEN` to a token
of 16–256 printable ASCII characters if you keep the `tokens` line, and pass
the copy with both features:

```sh
cargo run --locked -p dot-logger --features remote,config-file --example config_file -- path/to/logger.toml
```

## Outputs and what each guarantees

A logger writes to file outputs, to one network output
(`LoggerBuilder::network_output`, feature `remote`), or to both. A network
output streams copies to gRPC subscribers and counts every copy it could not
deliver. The older `LoggerBuilder::remote` tap also serves copies next to
files and cannot be combined with a network output; it counts the copies it
loses but does not hold shutdown for them.

| Outputs | Durability | By the shutdown deadline | Who knows about losses | `Health::durability` |
|---|---|---|---|---|
| Files only | Synchronized every `sync_every` | Records written and synchronized | The logger: shutdown report and the `.logger/loss` topic in the files | `File { sync_every }` |
| Files + `remote()` tap | Files as above | Files only; shutdown does not wait for the tap | Files: the logger. Tap copies: the logger counts the copies dropped on a full window (`gap`), never sent at shutdown (`cut`) and sent without an acknowledgement (`unacked`) in `FacadeReport::tap` and live in `Health::tap` (feature `remote`); the subscriber sees the gaps, a plain subscription is not told of the rest | `File { .. }` |
| Files + network output | Files as above; copies are not stored | Files written and synchronized. Copies: sent and acknowledged where possible; what is still queued or unacknowledged at the deadline is counted as lost | Files: the logger. Network: `Health::network` and the subscriber's gaps | `File { .. }` |
| Network output only | None: records live in memory only | Copies sent and acknowledged where possible; at the deadline the rest is counted as lost | `Health::network`, an optional `NetworkOutput::loss_file`, and the subscriber's gaps | `None` |

- **Files only:** a logger with file outputs, no network output and no
  `remote()` writes its files straight from the writers' queues, which takes
  less CPU time per record and, short of very many channels with few slots
  (`PlanWarning::DirectMemory`), less memory. A network output, `remote()`, or
  several files with `Budget::io_threads` of 2 or more move the logger to the
  path through a dispatcher; what is stored and guaranteed stays the same. The
  direct path also wakes fewer threads, so cores
  sleep longer: with small and raw records from a thread that sleeps between its
  1 ms cycles, the 99th percentile of the first call after waking was 6.9 µs
  instead of 3.2 on the test machine, and no higher than before when the cores
  could not sleep. Where that matters, keep cores out of deep idle states, on
  Linux by holding `/dev/cpu_dma_latency` open with a low value.
  `Plan::write_path` and `Health::write_path` tell which one is used.
- **Network only:** no record file, directory or IO thread is created;
  the only file written is an explicitly configured
  `NetworkOutput::loss_file`.
  `Plan::sync_every` is zero and `sync_every` is not needed (a given value
  is reported as `PlanWarning::Unused`); `drop_deadline` still is. Event
  windows return `EventError::NotConfigured`.
- **Shutdown:** `Closed` waits only for the configured outputs.
  `is_success()` judges the file side (with no file output, that the core
  closed in time). `report.is_lossless()` adds the network side: its counts
  are final and `report.network_loss()` is zero. A copy that reached no
  subscriber is a counted loss.
- **Loss accounting:** `Health::network` counts each copy once at three
  stages (copy ring, ring items, subscription copies). Each stage adds up
  within each fresh snapshot (`stale == false`); stages are published
  separately, so a live snapshot can be a moment apart between them. The
  shutdown report's final counts add up across all stages.
  `NetworkOutput::loss_file` keeps a local JSON Lines summary of losses (time
  interval, cause, subscription, records, bytes).

## Network output throughput

The highest lossless rate per record size, measured 2026-12-25 unless noted.
Lossless means no real-time refusal, no Gap, nothing missing or duplicated,
and a queue that does not grow over the 60 s window (slope within 3σ of 0).
Every rate in the table held for one 60 s run started on an idle CPU, and is
rounded down.

| Record | Network only, default window (128 records) | Network only, 512 records | File and network, default window |
|---|---|---|---|
| 64 B | 68,281 rec/s (4.4 MB/s)¹ | — | — |
| 256 B | 68,750 rec/s (17.6 MB/s) | 168,750 rec/s (43.2 MB/s) | 47,500 rec/s (12.2 MB/s)² |
| 4 KiB | 35,943 rec/s (147 MB/s)¹ | 81,163 rec/s (332 MB/s) | 35,943 rec/s (147 MB/s)² |
| 64 KiB | 14,640 rec/s (959 MB/s)³ | — | 1,935 rec/s (127 MB/s)⁴ |
| 1 MiB | 641 rec/s (672 MB/s)¹ ⁵ | — | — |
| mixed: 256 B + 64 KiB frames (h6) | 43,837 rec/s (16.9 MB/s)⁶ | — | — |

1. The step next to the limit is noise: one pause can turn it. The table of
   2026-12-23 had 100,000 rec/s of 64 B, 39,056 of 4 KiB and 750 of 1 MiB.
   Compared in turns near these limits, five 20 s runs of each version
   (`profiling` off), no loss from the change shows: 64 B was lossless in 2 of
   5 both before and after, 4 KiB in 5 and 4, 1 MiB in 2 and 4.
2. Measured 2026-12-23.
3. The first loss is at 15,250 rec/s: 191 records in 20 s.
4. Measured 2026-12-24 on ext4, `profiling` off. The first losses are real-time refusals:
   0.2 % at 2,104 rec/s and 0.007 % at 2,287 rec/s, one 60 s run each. The
   files were synchronized every 100 ms; a longer `sync_every` needs more than
   the 64 raw slots used here.
5. 8 records in flight: the 8 MiB window holds 8 records of 1 MiB.
6. Measured 2026-12-23: k = 8.75 of 5,000 × 256 B + 10 × 64 KiB per second. On
   2026-12-25 the lowest rate tried for 60 s, 72,995 rec/s, lost 1 record of
   4.4 million.

Up to 4 KiB, and in the mix, the first loss is a Gap, and CPU is not the limit
(the busiest thread of the logger, its server's, used at most 0.33 cores at
the 2026-12-25 rates in the first column up to 4 KiB). There 128 records last
1.9 to 3.6 ms, and a longer pause of either side fills the window. A larger
window rides out more: at 73,500 rec/s of 4 KiB (301 MB/s), three 60 s runs each lost
0.004 to 0.007 % with 128 records and 0 to 0.003 % with 256, and with 512 the
table's 332 MB/s held. That rate needs a quiet PC: with every CPU busy 15 to
25 % was lost (2026-12-24, before the record cost work). The most that
arrived, with far more offered, was 784 MB/s of 4 KiB and 418,000 rec/s of
256 B (mean of three 2 s runs, 512 records, `profiling` off).

The network output does not slow the file side: at 200,400 rec/s (77 MB/s)
with the network output on, no record was refused and every one reached the
file, while the network output, far over its own limit, lost 51 % and counted
it (2026-12-23). A file alone, one writer of 256 B, took 1.63 million rec/s on
the SSD with more offered (2026-12-25, mean of three 2 s runs, `profiling`
off).

Conditions: loopback, no TLS, one subscriber, one writer per record class (no
CPU affinity), AMD Ryzen 7 H 255 (16 threads), Linux 7.0.0-44-realtime, files
on a separate NVMe SSD (ext4), feature `profiling` on unless noted. Measured
with `tests/throughput` and `scripts/throughput-sweep.py`; raw data and the
method are in `.cowork/05_verification/perf_runs/` (`record-cost-*`;
`task060-s3` for the rates of 2026-12-23, `task061-ssd-2026-12-25` for the file
alone, `task060-s4-max-2026-12-24` for note 4 and `task060-goal-2026-12-24` for
the busy PC).

## Live view and dashboard

Enable the gRPC server on the default path with `LoggerBuilder::remote` or
`LoggerBuilder::network_output`. It binds to loopback by default, on a port
chosen by the system; read the actual address from `logger.remote_addr()`.
Remote hosts need HTTPS and a token.
Without explicit `RemoteLimits`, each subscription may hold 128
unacknowledged records of up to 64 KiB (8 MiB); larger records get as many as
fit 8 MiB (8 of 1 MiB, at least one). For throughput, subscribe with that
receive window. Set another one with `NetworkOutput::window(records, bytes)`:
smaller to spend less memory, larger for tens of thousands of records per
second or on Windows, where the subscriber has to ask for it too (see
[Choosing the receive window](crates/dot-logger-client/README.md#choosing-the-receive-window)).

The viewer turns that server into a Foxglove WebSocket and an operations
dashboard. With the demo host:

```sh
cargo run --locked -p dot-logger-viewer --example live_host -- ./viewer-demo
# In another terminal, use the URL the demo printed:
cargo run --locked -p dot-logger-viewer -- \
    --upstream http://127.0.0.1:PORT --catalog ./viewer-demo/viewer-catalog.json \
    --dashboard 127.0.0.1:0
```

Open the printed `ws://` URL in Foxglove or Lichtblick and the `http://` URL
in a browser. See the [viewer README](crates/dot-logger-viewer/README.md).

From a terminal, the CLI subscribes to the same server. `--record-bytes` must
fit the host's record limit (64 KiB in the demo):

```sh
cargo run -p dot-logger-cli -- tail --endpoint http://127.0.0.1:PORT --record-bytes 65536 --limit 10
```

See the [CLI README](crates/dot-logger-cli/README.md).

## Two layers

- **Default path — `logger`:** a builder, a default worker, `'static` writers
  that can move between threads, presets and machine calibration profiles
  (`calibrate` feature), health and a shutdown report.
- **Advanced path — the other modules:** memory partitions (`config`),
  capture (`capture`), fan-out (`routing`), completion tracking
  (`completion`), sync, shutdown and power-alarm handling (`control`), MCAP
  files, retention and recovery (`storage`), query and replay (`query`,
  `replay`), adapters (`adapters`: gRPC, InfluxDB, tracing), operational
  telemetry and reports (`telemetry`) and checks (`diagnostics`). The default
  path is built on these.

Each module documents its contract in rustdoc:

```sh
cargo doc --open -p dot-logger --all-features
```

## Cargo features

No feature is enabled by default.

| Feature | Adds |
|---|---|
| `remote` | gRPC server and client types (tonic, Tokio) |
| `influxdb` | Bounded InfluxDB v2 writes and numeric queries on the advanced path, `adapters::influxdb` (reqwest, Tokio). Writes also work on InfluxDB 3 Core 3.12.3 through its v2-compatible API; queries need 2.x (v3 has no Flux). The Docker tag `influxdb:latest` is 3 Core |
| `tracing-adapter` | `tracing` and `log` input |
| `compression-zstd` | zstd support in the MCAP dependency (dot-logger itself writes uncompressed chunks) |
| `calibrate` | Machine calibration and JSON profiles for presets |
| `config-file` | TOML option files for `LoggerConfig` (`toml` parser) |
| `profiling` | Cost measurement of the network output (`dot_logger::profiling`); not covered by SemVer |

## Examples

| Example | Shows |
|---|---|
| [`dot_probe_facade`](examples/dot_probe_facade.rs) | A robot-application integration on the default path only: `tracing` logs, 1 kHz joint telemetry and 30 Hz camera frames into files plus a gRPC server. Modeled on dot-probe, the first application that uses dot-logger |
| [`dot_probe_*`](crates/dot-logger-client/examples) | Advanced-path integrations modeled on the same application, including InfluxDB output and a configuration before/after comparison; see the [client README](crates/dot-logger-client/README.md) |
| [`config_file`](examples/config_file.rs) | One program whose outputs, channel policies and budget come from an option file ([`logger.toml`](examples/config/logger.toml)); `--features config-file` |
| [`general_logs`](examples/general_logs.rs) | `tracing`/`log` input on the advanced path |
| [`ups_simulation`](crates/dot-logger/examples/ups_simulation.rs) | Power-alarm and shutdown-deadline simulation (`--plan`, `--run DIR`) |
| [`soak`](crates/dot-logger/examples/soak.rs) | Long-run load with resource samples, and an external power cut: alarm, then a kill 3 s later (Linux) |
| [`os_exchange`](crates/dot-logger/examples/os_exchange.rs) | Files written on one OS and checked record by record on another (`write DIR`, `verify DIR...`) |
| [`influxdb_write`](crates/dot-logger/examples/influxdb_write.rs) | Advanced-path InfluxDB v2 `Writer`: write a few points, read the numeric ones back (`--features influxdb`, settings from `INFLUX_HOST`, `INFLUX_ORG`, `INFLUX_BUCKET`, `INFLUX_TOKEN`) |
| [`live_host`](crates/dot-logger-viewer/examples/live_host.rs), [`operations_host`](crates/dot-logger-viewer/examples/operations_host.rs) | Demo hosts for the viewer and dashboard |
| [`tests/api-consumer`](tests/api-consumer/src/main.rs) | Using the public API from a separate crate |

## Verification

- **Tests.** The workspace has about 1,150 unit and integration tests, run with
  Rust 1.96.0 and the 1.85 MSRV. The library's unit tests and its pool,
  routing, completion, control, retention, storage-fault, query and replay
  tests also run under Miri.
- **Platform.** Measured on one Linux x86_64 PC, with both a generic and a
  PREEMPT_RT kernel. CI runs the tests, including the real-time allocation
  tests, on Ubuntu 24.04, Windows Server 2025 and macOS 15 with both Rust
  versions, and they pass. A CI job also writes a log on each of the three
  systems and reads all three logs back on each of them. Performance was not
  measured on Windows or macOS.
- **Power loss** was verified with simulated UPS signals and real file IO,
  not with a physical UPS.
- **24-hour soak** (on 0.1.1) on the PREEMPT_RT kernel: 432 million records at
  about 2.5 MB/s into a 16 GiB ring, with no loss, no rejected record, no
  missed control-loop deadline and every remaining file read back intact. Open
  files and the live heap stayed flat; the resident size rose 1% over 22 hours
  as the system allocator kept freed pages. It covered recording and rotation;
  queries and remote streaming were not running at the same time.
- **4-hour mixed run** (on 0.1.1) with the same load, adding another process
  that reads closed files, two remote subscribers, status polling and event
  protection while the ring deletes old files: no loss, no rejected record, no
  missed deadline, no allocation on the real-time threads, and every file read
  was intact.
- **Fault injection** (on 0.1.1) on the same PC: a slow disk, stalled
  subscribers, a full disk, a dropped network link and repeated `SIGKILL`, with
  no missed deadline in any of them. On the slow and full disk the loss report
  matched the gaps in the files; the other faults lost no record from the
  files, and after each `SIGKILL` the closed files were intact and the
  recovered records had no gaps. A connection that stops silently is not
  detected by a subscriber (no keepalive yet).
- **Killed writers** (on 0.2, Linux): after `SIGKILL` under load, with normal
  and with slowed synchronization, `recover` restored every unfinished file up
  to its last complete chunk, and the records of a logger continued without a
  gap across its files. `recover` reports such files as `recovered`
  (exit 5); see [Recovery](crates/dot-logger-cli/README.md#recovery).
- **Not yet done:** a production integration, and on 0.2 the 24-hour soak, the
  mixed run and the other fault injections. The network output alone ran for
  4 hours without a loss.
- **Dependencies** are audited with RustSec. One indirect dependency, `paste`,
  is reported as unmaintained.

Results measured on that PC with 0.1 over a wired 1 GbE LAN (2026-11-21, not
guarantees for other hardware):

| Scenario | Result |
|---|---|
| 256-byte records, 10,000 per second, 60,000 in total | All acknowledged by the receiver; acknowledgement p99 4.12 ms |
| 8 MiB records over gRPC | 115.9–116.4 MB/s, 99–100 % of a raw TCP baseline |

Latency of `try_log` with 0.1 (2026-11-25 and 26) on the same PC (AMD Ryzen 7 H
255, SMT and boost on, `performance` CPU governor). The calling thread runs at
`SCHED_FIFO` 70, pinned to one core, with its memory locked, and records go to
a 1 GiB ring on tmpfs. Each figure is the median of three runs; the maximum is
the largest of the three. Call times include the two clock reads around the
call, which take about 20 ns.

| Measurement | PREEMPT_RT kernel: p50 / p99 / p99.99 / max | Generic kernel: p50 / p99 / p99.99 / max |
|---|---|---|
| One 256-byte call in a warm loop (10 million calls) | 251 / 375 / 4,031 / 49,361 ns | 263 / 375 / 3,711 / 122,739 ns |
| One 256-byte call after a 32 MiB cache sweep (20,000 calls) | 767 / 1,407 / 6,655 / 19,466 ns | 831 / 1,311 / 6,271 / 8,476 ns |
| 50 calls in one cycle of a 1 kHz control loop (60,000 cycles) | 11.0 / 15.1 / 92.2 / 116.7 µs | 11.0 / 14.6 / 86.0 / 115.6 µs |
| 50 calls in one cycle of a 10 ms control loop (6,000 cycles) | 11.5 / 17.9 / 102.4 / 106.2 µs | 11.8 / 22.0 / 31.1 / 34.7 µs |
| Wake-up delay of the 10 ms loop, with the 50 calls and another thread logging 6.5 MB/s to an SSD | 23.0 / 112.6 / 116.7 / 117.3 µs | 23.0 / 112.6 / 116.7 / 195.8 µs |

For single calls the two kernels agree up to p99.99; the difference is in the
maximum. In the warm loop, five of the six generic-kernel results (three
sizes, two governors) exceeded 85 µs, against at most 54 µs on PREEMPT_RT. In
about one cycle in a thousand, the 50 calls of a cycle take 75–115 µs instead
of about 11 µs, on both kernels. On this PC those cycles coincide with a
periodic slowdown of the measuring core: while the machine is otherwise idle,
the core runs about nine times slower for about 0.5 ms, mostly every 600 ms,
and the same episodes appear in the loop's response time when it logs nothing
([EV-130](.cowork/05_verification/verification_evidence.md#ev-130)). We
attribute these tails to that slowdown; the runs do not measure how much
logging adds within such a cycle, and the warm-loop maxima may include the
same slowdown. In runs while other programs were active, the episodes did not
occur and the 1 kHz row had a p99.9 of 32–35 µs and a maximum of 48–54 µs
(generic kernel, `powersave`). With 6,000 cycles per run, the 10 ms loop's
p99.99 is the largest sample of each run, so it depends on whether a run met
one of those cycles. In the 10 ms loop, wake-up p50 and p99 were the same with
no calls, with 50 calls and with the SSD load, on both kernels and both
governors. In the 1 kHz loop the wake-up p99 moved slightly between those
three cases (4.5 / 5.2 / 5.5 µs on PREEMPT_RT with `performance`); these runs
cannot tell whether logging caused that. Adding the SSD load raises the 1 kHz
row's p99 by up to 20 % and its maximum to about 145 µs on both kernels. With the default
`powersave` governor, call p50 is 15–45 % higher and p99 about 40 % higher.
Every row, both governors, the rejection path and multiple writers are in
[EV-129](.cowork/05_verification/verification_evidence.md#ev-129), together
with the raw results and the commands to reproduce them.

## Development

The development toolchain is Rust 1.96.0 (`rust-toolchain.toml`); the minimum
supported version is 1.85. `Cargo.lock` pins dependencies.

```sh
cargo test --workspace --all-features --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
python3 scripts/check-feature-matrix.py --toolchain 1.85.0
python3 scripts/check-integration-surface.py   # needs nightly-2026-10-26
cargo run --locked -p dot-logger-api-consumer
```

`check-integration-surface.py` guards the `logger` API surface and the recipe
limits. When it reports a surface change, review it, update the snapshot with
`--bless`, and commit the snapshot with the change.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.

The vendored [`mcap`](vendor/mcap-0.26.0) 0.26.0 crate is MIT-licensed by
Foxglove Technologies Inc; its license text is in
[`vendor/mcap-0.26.0/LICENSE`](vendor/mcap-0.26.0/LICENSE), and
[`VENDORED.md`](vendor/mcap-0.26.0/VENDORED.md) lists the local changes.
