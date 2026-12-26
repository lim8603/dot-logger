# Performance

How fast dot-logger is, what that costs, and how it compares with other
loggers. Every figure here comes from one PC and can be measured again with the
scripts named at the end.

- **dot-logger is not the fastest logger.** With the file synchronized every
  100 ms it writes 1.79 million records of 256 B per second to an SSD: 72 % of
  Quill, 59 % of NanoLog, more than spdlog and `tracing`. It uses more CPU per
  record than all of them but `tracing`. For that it stores checksums, an
  index, clocks, sequence numbers and loss counters with the records and knows
  when each one is on the disk ([comparison](#compared-with-other-loggers)).
- **A logging call takes 230 ns at the median and 371 ns at the 99th
  percentile.** It never waits: a full queue is a counted refusal.
- **The network output delivers 315 MB/s of 4 KiB records without a loss** with
  a 512-record receive window, 170 MB/s with the default one. Small records
  with the default window are the weak spot: of 256 B, no rate tried held for
  three 60 s runs in a row ([network output](#network-output-without-a-loss)).
- **Reading files back is limited by opening them**, which checks every record.

Measured on 2026-12-26 with the development version after 0.2.0 (commit
`2a258622`). **In 0.2.0 itself, paging and replay are slower, and so is the
network output for records of about 1 to 16 KiB**; the
[changelog](../CHANGELOG.md) has the differences.

## Compared with other loggers

One thread writes 2 million records of 256 B as fast as the logger takes them.
Every logger is set up to lose nothing, and none did. Median of 5 runs, with
the lowest and highest. The order is that of the first column.

| Logger | SSD, synchronized every 100 ms (million rec/s) | CPU per record | Peak memory | File per record | Memory disk (million rec/s) |
|---|---|---|---|---|---|
| NanoLog (compressed binary) | 3.04 (2.99–3.05)¹ | 544 ns | 133 MiB | 263 B | 10.22 (10.06–10.42) |
| Quill (text) | 2.49 (2.41–2.53) | 490 ns | 446 MiB | 342 B | 4.29 (4.26–4.37) |
| rosbag2 storage, default (MCAP) | 2.43 (2.38–2.47) | 390 ns | 11 MiB | 303 B | 3.61 (3.55–3.66) |
| fmtlog (text) | 2.23 (2.18–2.27) | 844 ns | 5 MiB | 303 B | 3.09 (3.08–3.14) |
| rosbag2 storage, with CRC (MCAP) | 2.08 (2.04–2.10) | 475 ns | 11 MiB | 303 B | 2.75 (2.72–2.77) |
| **dot-logger (MCAP)** | **1.79 (1.78–1.80)** | **1,414 ns²** | **26 MiB** | **377 B** | **2.32 (2.28–2.36)** |
| spdlog, asynchronous (text) | 1.67 (1.67–1.69) | 999 ns | 10 MiB | 297 B | 1.86 (1.83–1.86) |
| `tracing`, non-blocking (text) | 0.87 (0.79–0.89) | 2,183 ns | 45 MiB | 300 B | 1.04 (0.84–1.05) |

1. NanoLog synchronizes every write (`O_DSYNC`) instead.
2. Includes the calling thread, which here calls again after each refusal,
   about 7 million times a run.

The ranges of Quill and of rosbag2's default format overlap. CPU and memory are
those of the SSD runs. The time ends when the file and its folder are
synchronized.

How long one call takes, on the SSD under the same synchronization, one record
every 10 µs, 200,000 a run, 5 runs:

| Logger | Median | 99th percentile | Longest call of a run |
|---|---|---|---|
| fmtlog | 20 ns | 80 ns | 0.6 µs (0.4–4.2) |
| NanoLog | 30 ns | 130 ns | 0.6 µs (0.5–8.1) |
| Quill | 40 ns | 120 ns | 4.2 µs (4.1–20.1) |
| rosbag2 storage, default | 170 ns | 231 ns | 712 µs (696–1,213) |
| **dot-logger** | **230 ns** | **371 ns** | **2.1 µs (1.3–7.2)** |
| rosbag2 storage, with CRC | 251 ns | 371 ns | 856 µs (683–1,219) |
| spdlog | 1,603 ns | 3,777 ns | 27 µs (22–72) |
| `tracing` | 2,385 ns | 3,997 ns | 26 µs (18–34) |

### They do not do the same work

| Logger | What it writes | When its queue is full in this test | Settings |
|---|---|---|---|
| dot-logger | MCAP with a checksum and an index per chunk; clocks, sequence number and loss counters with every record. Synchronizes itself and reports completion | Refuses and counts; the test calls again | 16,384 slots, 512 MiB limit, synchronized every 100 ms |
| NanoLog | Binary that a separate tool turns into text | The call waits | Default |
| Quill | A line of text | The queue grows, up to 2 GiB | Default |
| fmtlog | A line of text | The call waits (it drops by default) | Its thread polls without a pause (every second by default) |
| spdlog | A line of text | The call waits | Default asynchronous logger, 8,192 slots |
| `tracing` | A line of text | The call waits (it drops by default) | `tracing_appender::non_blocking` into an unbuffered `File`, one `write` a line, so that the test sees when each line is written; a buffered writer would be faster |
| rosbag2 | MCAP, with or without checksums | No queue: the calling thread writes the file | The storage layer only, cache off, in the `ros:lyrical-ros-base` container. No topics, no `ros2 bag record` |

The other loggers do not synchronize by themselves. A second process calls
`fdatasync` on their file every 100 ms. That time is not in their CPU figure and
does not hold up their threads, while dot-logger waits for its own
synchronization and pays for it. The difference is to their advantage.

Not compared: several threads writing at once, records larger than 256 B, runs
longer than 3 s, and loggers left at settings that drop records.

## Network output without a loss

The highest rate found at which nothing was refused, missing or duplicated and
the queue did not grow. Steps of 15 % find the limit in 20 s runs; 60 s runs
then confirm it, 5 % lower after each loss. **Bold** rates held for three such
runs in a row, the others for one, which a single lucky minute can flatter.
MB/s are millions of bytes of payload per second.

| Record | Default window (128 records) | 512 records | File on the SSD and network, default window |
|---|---|---|---|
| 64 B | 78,200 rec/s (5.0 MB/s) | | |
| 256 B | none held¹ | **159,600 rec/s (40.9 MB/s)** | 47,500 rec/s (12.2 MB/s) |
| 1 KiB | 57,499 rec/s (58.9 MB/s) | 158,700 rec/s (163 MB/s) | |
| 4 KiB | **41,400 rec/s (170 MB/s)** | **76,950 rec/s (315 MB/s)** | 41,400 rec/s (170 MB/s) |
| 64 KiB | **12,695 rec/s (832 MB/s)** | | 2,431 rec/s (159 MB/s)² |
| 1 MiB | 640 rec/s (671 MB/s)³ | | |
| mixed: 256 B and 64 KiB⁴ | **62,474 rec/s (24.1 MB/s)** | | |

1. Six rates from 59,130 down to 45,754 rec/s. Four of the ten 60 s runs lost
   nothing; the others lost 25 to 63 of about 3 million records.
2. Above it the real-time side refuses records: 83 of 153,540 at 2,559 rec/s.
   Everywhere else in the table the first loss is a gap in what the subscriber
   receives.
3. The 8 MiB window holds 8 records of this size.
4. 500 records of 256 B for each record of 64 KiB.

The next rate that lost records:

| Record, window | Rate | Lost |
|---|---|---|
| 64 B, 128 | 89,930 rec/s, 20 s | 36 of 1,798,600 |
| 1 KiB, 128 | 66,124 rec/s, 20 s | 32 of 1,322,480 |
| 4 KiB, 128 | 47,609 rec/s, 20 s | 38 of 952,180 |
| 64 KiB, 128 | 14,600 rec/s, 20 s | 38 of 292,000 |
| 1 MiB, 8 | 736 rec/s, 20 s | 4 of 14,720 |
| mixed, 128 | 65,731 rec/s, 60 s | 103 of 3,943,872 |
| 256 B, 512 | 168,000 rec/s, 60 s | 129 of 10,080,000 |
| 1 KiB, 512 | 182,505 rec/s, 20 s | 89 of 3,650,100 |
| 4 KiB, 512 | 81,000 rec/s, 60 s | 211 of 4,860,000 |
| 256 B, 128, with a file | 54,624 rec/s, 20 s | 9 of 1,092,480 |
| 4 KiB, 128, with a file | 47,609 rec/s, 20 s | 4 of 952,180 |

**The window decides, not the CPU.** 128 records of 256 B last 2 to 3 ms at
these rates, and a longer pause of either side fills the window. For small
records at tens of thousands per second, ask for a
[larger window](../crates/dot-logger-client/README.md#choosing-the-receive-window).
Every loss is counted and reported to the subscriber.

### With more than it can send

Most records that arrived with far more offered, so with losses. Median of
three 2 s runs.

| Record | Window | Arrived |
|---|---|---|
| 256 B | 512 | 430,986 rec/s (417,381–437,753), 110 MB/s |
| 1 KiB | 512 | 470,495 rec/s (460,678–470,900), 482 MB/s |
| 4 KiB | 128 | 173,358 rec/s (169,816–175,304), 710 MB/s |
| 4 KiB | 512 | 248,351 rec/s (246,323–254,246), 1,017 MB/s |

A file output alone, offered 2.5 million records of 256 B per second, accepted
1.73 million on the SSD (1.68–1.74, three 2 s runs) and refused and counted the
rest.

## Reading files back

A snapshot of closed files, opened and read by one thread. "SSD" drops the page
cache before each step, "memory" reads files on a memory disk. Median of three
runs, per record.

| Files | From | Open | Page through all | Open and page | Replay without pauses |
|---|---|---|---|---|---|
| 256 B, 1 producer | SSD | 349 ns | 284 ns | 633 ns | 311 ns |
| | memory | 220 ns | 94 ns | 314 ns | 170 ns |
| 256 B, 8 producers | SSD | 411 ns | 531 ns | 942 ns | 590 ns |
| | memory | 271 ns | 354 ns | 625 ns | 430 ns |
| 256 B, 32 producers in 16 files at once | SSD | 419 ns | 683 ns | 1,102 ns | 761 ns |
| | memory | 279 ns | 540 ns | 819 ns | 617 ns |
| 4 KiB, 1 producer | SSD | 2,838 ns | 2,698 ns | 5,536 ns | 2,670 ns |
| | memory | 792 ns | 708 ns | 1,500 ns | 735 ns |

- **Opening reads and checks every record**, whatever is asked for afterwards:
  0.14 s for the 151 MB of the first row. A range of 1 ms in an open snapshot of
  about 400,000 records of 256 B then takes 3 to 5 ms.
- Most replay polls take 0.1 µs because several records are read at once; the
  one that reads takes longer: the 99th percentile is 0.1 to 8.5 µs from memory
  and up to 73 µs from the SSD. The first poll sorts the selection and took up
  to 76 ms.

## Older figures

Not measured again; kept because nothing above replaces them.

- 2026-12-23, commit `9ec5d34b`: with 200,400 rec/s (77 MB/s, mixed) going to a
  file and the network output, far more than the network output can send, no
  record was refused and every one reached the file. The network output lost
  51 % and counted it.
- 2026-12-24, the same commit: with every CPU of the PC busy with other work, 15
  to 25 % of 301 MB/s of 4 KiB records was lost on the network output.

## Conditions and limits

- AMD Ryzen 7 H 255 (16 threads), 56 GB, HP SSD EX950 512 GB (ext4,
  `noatime`), Linux 7.0.0-44-realtime. CPU frequency at the distribution's
  settings (`amd-pstate-epp`, governor `powersave`, preference
  `balance_performance`, boost on), no CPU pinning. Rust 1.96.0, g++ 15.2 `-O3`.
- **One PC, one SSD.** Runs of 1 to 3 s fit an SSD's fast cache; a longer one is
  limited by what the SSD sustains.
- The network is loopback without TLS and one subscriber. A real network and TLS
  were not measured.
- Nothing else ran on the PC. The CPU used by anything but the measurement was
  recorded every 5 s: at most 0.1 cores at the median of each stage (0.2 while
  the stopped cell below was finished), and never above half a core for 15 s in
  a row. No stage was repeated.
- The rules for what is published were
  [written down and reviewed](../.cowork/05_verification/perf_runs/task062-s6-2026-12-26/plan.md)
  before the measurement. Two things changed since: the limits on SSD writes were
  raised before the start (from 35 and 60 GB to 42 and 75 GB), and one cell
  (64 KiB with a file) still stopped at its limit and was finished from the next
  step.
- Versions: Quill 14.1.0, fmtlog 2.3.0, spdlog 1.17.0, NanoLog `2a94d70`,
  `tracing` 0.1 with `tracing-appender` 0.2, rosbag2 0.33.4.

## Measuring again

The [raw data and scripts](../.cowork/05_verification/perf_runs/task062-s6-2026-12-26/)
are in the repository: `s6.py` runs every stage (about 70 minutes, about 90 GB
written to the SSD), `sum.py` prints the tables. The other loggers are fetched
and built by
[`build.sh`](../.cowork/05_verification/perf_runs/task061-compare-2026-12-25/s4/build.sh).
The paths and the disks are those of this PC and have to be changed. For your own
machine, start with
[`scripts/throughput-sweep.py`](../scripts/throughput-sweep.py), which finds the
lossless network rate. This documentation is in English; the plan and the
reports are in Korean.
