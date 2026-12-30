# Configuration

Which settings there are, what they are when you leave them out, and which
values to start from. The exact rules of each are in its API documentation; the
keys of an option file are named alike, some shorter, such as `memory` for
`memory_bytes` ([option files](../README.md#option-files)).

A figure marked *measured* comes from one Linux PC, with the conditions given. It
is a starting point, not a promise. Where nothing was measured, this page says how
to find the value instead of naming one.

- [Start here](#start-here)
- [What you must decide](#what-you-must-decide)
- [How to work out the numbers](#how-to-work-out-the-numbers)
- [What you can tune](#what-you-can-tune)
- [What is off until you ask for it](#what-is-off-until-you-ask-for-it)
- [From symptom to setting](#from-symptom-to-setting)

## Start here

Begin with a preset. It works out memory, slots, the sync period and the drop
deadline from your record rate; anything you set yourself on a `Budget` wins.

| Your case | Start with | Then |
|---|---|---|
| A control loop with small records | `Preset::control(hz)` | Records above 256 B need their own size: `Sizing::small(hz, bytes)` |
| Camera images, point clouds, other large records | `Preset::sensor(hz, bytes)` | Look at `plan().required_bytes`: it holds more than a second of originals |
| A black box that must survive a power cut | `Preset::black_box(hz)` with `Retention::ring` | `Retention::events` to keep the files around an incident |
| Several files on one disk | The preset of the records, one `file_output_named` each | Leave `io_threads` at 1 |
| Files on disks of different speed | The same | `io_threads` = the number of disks, so that a slow one does not hold up the others. It costs CPU |
| Streaming over the network | The preset of the records and `network_output` | A 512-record `window` for many small records ([below](#the-network-window)) |
| Little memory | `Sizing` with a shorter `absorb` | Shorter pauses of the disk then refuse records. With large records and only `continuous` outputs, `sync_ahead` keeps the logger's own synchronizations from being such a pause ([below](#what-is-off-until-you-ask-for-it)) |
| Little CPU while idle | The preset of the records | Leave `idle_wait` alone unless a measurement on your machine says otherwise ([below](#what-you-can-tune)) |

What the presets fill in, for each writer without a quota of its own:

| | `control(hz)` | `sensor(hz, bytes)` | `black_box(hz)` |
|---|---|---|---|
| Small records | `hz` a second, up to 256 B | The same, for metadata | `hz` a second, up to 256 B |
| Large records | None | `hz` a second, up to `bytes` | None |
| Pause of the disk it rides out (`absorb`) | 1 s | 1 s | 2 s |
| `sync_every` | 1 s | 1 s | 100 ms |
| `drop_deadline` | 3 s | 3 s | 3 s |

In code:

```rust,no_run
use dot_logger::logger::{Logger, Preset, Retention};
use std::time::Duration;

fn start(dir: &std::path::Path) -> Result<Logger, Box<dyn std::error::Error>> {
    let logger = Logger::builder()
        .preset(Preset::control(1000).sync_every(Duration::from_millis(100)))
        .file_output(dir, Retention::ring(4 << 30).reserve(1 << 30))
        .channel::<[u8]>("robot/state") // or a type of yours with `Record`
        .writer("control");
    println!("{:#?}", logger.plan()?); // what start() would use; creates nothing
    println!("{:#?}", logger.explain()?); // who set each value
    Ok(logger.start()?)
}
```

In an option file (feature `config-file`), which has no presets, so every value is
written out. The program names the channel and the writer:

```toml
version = 1

[budget]
memory = "64 MiB"
sync_every = "100 ms"
drop_deadline = "3 s"
writer_quota = { small_slots = 1250, small_slot_bytes = 256 }

[[output]]
name = "disk"
kind = "file"
directory = "logs"
retention = { ring = "4 GiB", reserve = "1 GiB" }

[channel."robot/state"]
minimum = "info"
```

Read the plan before you deploy, and keep it: it reproduces the configuration.

**Call `start()` from an ordinary thread**, before you create or raise your
real-time ones. On Linux all of the logger's threads, for files as for the network,
take over the scheduling policy, priority, nice value and CPU set of the thread that
starts them. Started from a `SCHED_FIFO` thread, they would all compete with your
control loop at its own priority. Only the CPUs can be set apart, with `worker_cpus`,
and only on Linux.

## What you must decide

These decide what can be lost, so they have no default. A preset fills in all but
the retention; without one, leaving any out refuses the start.

| Setting | Decides | Larger | Smaller |
|---|---|---|---|
| `memory_bytes` | All the memory of the logger | Room for more slots | `StartError::Budget` names both amounts |
| `sync_every` | How much a power cut can take. Only with a file output | Fewer synchronizations, each of them longer | Less to lose, more synchronizations |
| `drop_deadline` | How long a logger that is dropped without `shutdown` may take | More time to finish the files | A slow disk leaves them unfinished |
| `writer_quota`, `writer_with` | Slots of a writer and their size | Longer pauses without a refusal, more memory | Refusals sooner |
| `Retention::ring(bytes)` | The oldest files are deleted to stay within `bytes` (at least two files: 16 MiB, more with large records) | More history | Less history |
| `Retention::continuous(bytes)` | Recording stops once `bytes` are used (at least one file: 8 MiB, more with large records) | Records for longer | Stops sooner |

Choose `ring` for a logger that always runs and `continuous` where no file may be
deleted.

## How to work out the numbers

**Slots.** A writer never waits: when its slots are full, the record is refused
and counted. They have to last through the longest pause of the disk:

```text
slots = records per second x longest pause in seconds x 1.25, rounded up
```

A loop of 1 kHz that is to ride out 1 s takes 1,250 slots, which is what
`Preset::control(1000)` gives it. A record larger than `small_slot_bytes` is
refused with `LogError::TooLarge`. Large originals have slots of their own
(`WriterQuota::with_raw`) by the same rule.

**The pause to plan for.** A second is a careful value without a measurement. The
`calibrate` feature measures the disk of your machine, and
`Sizing::profile` then plans for at least twice the longest pause it saw.

**Memory.** Do not add it up by hand. `plan().required_bytes` is the exact need;
a preset adds 10 %. Large records decide it: 30 images a second of 1 MiB with
an `absorb` of 1 s are 38 slots, 38 MiB for each writer, before the buffers.

**The sync period.** Take the most you can afford to lose in a power cut. A record
can wait for `idle_wait` and `batching`'s hold (10 ms) before it is written, so
slightly more is at risk. With large records a long period needs more slots, because each
synchronization has more to write. *Measured* with 64 KiB records at 100 MB/s, 64
slots (42 ms) and a `continuous` output: 2 % refused at 1 s, none at 100 ms. A
`ring` output on Linux writes ahead between the synchronizations and refused none
at 1 s or 5 s. `Budget::sync_ahead(true)` does the same for a logger with only
`continuous` outputs: none refused at 1 s.

## What you can tune

The defaults suit most loggers. Change one at a time, for a reason you can see in
`health()`.

| Setting | Default | Raise it | Lower it |
|---|---|---|---|
| `io_threads` | 1 | For files on several disks. At most one a file is started and takes memory. Several files with 2 or more go through a dispatcher, which takes more CPU per record | |
| `batching(records, wait)` | 256, 10 ms | Seldom useful | For a record to reach the file sooner |
| `idle_wait` | 500 µs | For fewer wake-ups while idle; measure whether that saves CPU | For large records at a high rate with few slots |
| `NetworkOutput::window` | The slots of all writers, at least 128 records; up to 8 MiB. The subscriber's own window is 128 | For many small records, on both sides | For less memory with every subscription |
| `NetworkOutput::ring` | One window | For bursts that lose copies as `observed.ring_full` | |
| `NetworkOutput::copy_bytes_per_turn` | The byte budget of a turn | When copies are lost as `observed.copy_budget_dropped` | |

**`idle_wait`**, *measured*: CPU of the logger's threads, of one core. A logger with files
only has one thread that wakes up; it logged nothing. The dispatcher path has two; it
logged one record a second. The last column is that path with 64 KiB records at 4,000 a
second to a file and the network, with 64 raw slots, `sync_every` 100 ms and the file in
memory (tmpfs).

| `idle_wait` | Files only | Dispatcher path | Refused in 20 s |
|---|---|---|---|
| 10 ms | 0.9 % | | |
| 5 ms | 1.6 to 1.7 % | | |
| 2 ms | 3.1 to 3.2 % | | |
| 1 ms | 1.1 to 3.9 % | 2.0 % | 48 to 65 |
| **500 µs** | 1.8 to 1.9 % | 3.4 % | 0 |
| 200 µs | 3.6 to 3.7 % | 6.9 % | 0 |
| 100 µs | 5.6 to 5.8 % | 10.9 % | 0 |

A longer wait means fewer wake-ups, but not always less CPU time: the longer a core
sleeps, the more it costs to wake it. Here that ate up the gain between 1 and 5 ms.
Measure on your machine before you raise it, and remember that records wait in
their slots for as long.

### The network window

```text
records >= records per second x longest pause in seconds
```

*Measured* over loopback, the highest rate that lost nothing in three 60 s runs: 4 KiB
records at 42,365 a second with the default window and 66,913 with 512 records; 256 B
records at 174,363 with 512, while no rate tried held with the default. Set the
subscriber's `ReceiverConfig::records` as well, or nothing changes. More in
[choosing the receive window](../crates/dot-logger-client/README.md#choosing-the-receive-window)
and [performance](performance.md#network-output-without-a-loss).

## What is off until you ask for it

| Setting | Turn it on | Mind |
|---|---|---|
| `Retention::reserve(bytes)` | When the disk is shared: that much of it stays free | A `ring` then deletes its oldest files early, also when others fill the disk, and stops storing records only when nothing is left to delete. A `continuous` output stops at once. Both show in `health().outputs[i].failed_records` |
| `Retention::events(..)` | To keep the files around a `mark_event`, from `pre` before to `post` after it, out of the ring's reach | Only with `ring`. `hold` and `limits` have no default |
| `Budget::sync_ahead(true)` | With only `continuous` outputs, large records and a long `sync_every`: when records are refused with `Capacity` while the disk is fast enough on average | Linux only. Elsewhere, and without a file output, it does nothing: the plan warns and `health().sync_ahead` is `Some(false)`. *Measured* with 64 KiB records at 100 MB/s: 0.24 of a core instead of 0.18; with 256 B at 100,000 a second, 11 to 16 % more CPU per record. It does not help while the disk itself is slow. On Linux a `ring` output has it already |
| `WriterQuota::important(n)` | So that important records still fit when normal ones are refused | Must be fewer than the small slots |
| `ChannelOptions::important_from(level)` | To call records important by their level | Does nothing for a writer without the reserve above. The plan warns only when no writer has one |
| `ChannelOptions::minimum(level)` | To skip less severe records | They are not counted as lost |
| `ChannelOptions::outputs_named(..)` | To send a channel to some of the outputs | Next to files, the network output gets only channels that name it |
| `worker_cpus(cpus, ..)` | To keep the logger's threads off the cores of your real-time threads | Linux only: elsewhere `Requirement::Required` fails `start()`, and `Optional` starts without it and says so in `Health::affinity`. It is not isolation: other programs still run there. Priorities are not set: see [`start()`](#start-here) |
| `telemetry()` | For rates and counters in `health()`, sampled every second | Every record updates counters. Off, `health().telemetry` is `None` |
| `network_output`, `remote` | To stream records. Prefer `network_output`: it counts every copy | Loopback only, unless TLS and tokens are set. Moves the logger to the dispatcher path |
| `NetworkOutput::loss_file(..)` | To keep a summary of network losses on disk | One more thread |

Cargo features, all off: `remote`, `config-file`, `tracing-adapter`, `influxdb`,
`compression-zstd`, `calibrate`, `profiling`
([what they add](../README.md#cargo-features)).

**While the logger runs** you can change a channel's minimum level and sampling
(`Logger::set_channel`) and switch the network output on and off
(`Logger::set_output_enabled`). Everything else needs a restart.

## From symptom to setting

| What you see | Why | What to do |
|---|---|---|
| `LogError::Capacity` | The slots filled before the disk took the records | More slots; `sync_ahead` or a shorter `sync_every` if the records are large; `important` slots for what must not be refused; `minimum` or sampling for less load. If it goes on, the disk is too slow |
| `LogError::TooLarge` | The record is larger than its slot | A larger `small_slot_bytes`, or a raw slot for large records |
| `StartError::Budget` | The memory does not suffice; the error has both amounts | More `memory_bytes`, or fewer slots |
| `StartError::Missing` | A value without a default was left out | Set it, or use a preset |
| `StartError::Retention` | A `ring` does not hold two files, or two beside the protected ones, or a `continuous` output not even one. The error has both amounts | More `bytes`, or a lower `limits` of the events |
| Gaps at a subscriber, `subscriptions.gap` in `Health::network` | The window was full of unacknowledged records | A larger `window` on both sides |
| `observed.ring_full` in `Health::network` | The network thread fell behind | A larger `NetworkOutput::ring` or `window` |
| Too much lost in a power cut | `sync_every` is too long | Shorten it |
| CPU while nothing is logged | The threads wake up to look | Usually nothing to gain: see [`idle_wait`](#what-you-can-tune) |
| Late calls after a sleep of the calling thread | The core was in a deep idle state | Not a setting of the logger: hold `/dev/cpu_dma_latency` open with a low value on Linux |
| Records skipped, but no loss counted | `minimum` or sampling | `Logger::set_channel` |
