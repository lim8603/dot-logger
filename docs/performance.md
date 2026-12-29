# Performance

How fast dot-logger is, what that costs, and how it compares with other
loggers. Every figure here comes from one PC and can be measured again with the
scripts named at the end.

- **dot-logger is neither the fastest logger nor the cheapest.** At the same
  rate it takes 1.2 to 1.3 times the CPU cycles of rosbag2's storage layer (1.3
  to 1.5 times the CPU time), 1.3 times those of fmtlog and 1.4 times those of
  Quill. With the file synchronized every 100 ms it writes at
  most 2.31 million records of 256 B per second to an SSD: 90 % of Quill, 76 %
  of NanoLog, more than fmtlog, spdlog and `tracing`. For that it stores
  checksums, an index, clocks, sequence numbers and loss counters with the
  records and knows when each one is on the disk
  ([comparison](#compared-with-other-loggers)).
- **A logging call takes 100 ns at the median and 150 ns at the 99th
  percentile.** It never waits for the disk: a full queue is a counted refusal.
- **The network output delivers 274 MB/s of 4 KiB records without a loss** with
  a 512-record receive window, 174 MB/s with the default one. Small records
  with the default window are the weak spot: of 256 B, no rate tried held for
  three 60 s runs in a row ([network output](#network-output-without-a-loss)).
- **Reading files back is limited by opening them**, which checks every record
  ([reading files back](#reading-files-back)).

Measured on 2026-12-29 with development versions shortly before 0.3.0 (commit
`87ba7d7d`; reading files back `f7c7aa2f`). 0.3.0 is not slower than the first of them
(`scripts/check-slowdown.py`). **0.2.0 is
different**: it takes more CPU per record and writes fewer records per second. The
[changelog](../CHANGELOG.md) has the differences.

## Compared with other loggers

### CPU per record at the same rate

Every logger gets the same records of 256 B at the same rate, a burst each
millisecond for 3 s, on the SSD. The file is synchronized every 100 ms inside
the measured process, so that CPU counts for every logger. It is the CPU of the
calling thread inside the bursts and of all other threads. Two sets of 5 runs;
the figures are the medians of the two sets. Nothing was lost or refused. The
order is that of the cycles at 500,000 records per second.

| Logger | 100,000 rec/s: cycles | CPU time | 500,000 rec/s: cycles | CPU time |
|---|---|---|---|---|
| Quill (text) | 2,299 / 2,292 | 1,184 / 1,167 ns | 2,025 / 2,025 | 834 / 827 ns |
| NanoLog (compressed binary)¹ | 5,202 / 5,248 | 2,838 / 2,843 ns | 2,055 / 2,048 | 898 / 894 ns |
| fmtlog (text) | 2,507 / 2,492 | 1,262 / 1,251 ns | 2,190 / 2,203 | 861 / 851 ns |
| rosbag2 storage, with CRC (MCAP) | 2,413 / 2,413 | 1,106 / 1,114 ns | 2,356 / 2,352 | 903 / 903 ns |
| **dot-logger (MCAP)** | **3,181 / 3,197** | **1,638 / 1,670 ns** | **2,868 / 2,874** | **1,209 / 1,220 ns** |
| spdlog, asynchronous (text) | 3,252 / 2,982 | 1,747 / 1,953 ns | 3,324 / 3,202 | 1,167 / 1,141 ns |
| rosbag2 storage, with CRC and a 100 MiB cache² | 5,076 / 5,220 | 2,363 / 2,356 ns | 5,547 / 5,560 | 1,559 / 1,563 ns |
| `tracing`, non-blocking (text) | 11,455 / 10,420 | 4,428 / 4,584 ns | 10,972 / 10,606 | 2,487 / 2,418 ns |

1. NanoLog synchronizes every write (`O_DSYNC`) instead.
2. The cache `ros2 bag record` uses by default. Two sets of 3 runs, measured
   next to rosbag2 without a cache and dot-logger, whose figures were within 2 %
   of those above.

rosbag2's storage without checksums was not measured this way.

### Most records per second

One thread writes 2 million records of 256 B as fast as the logger takes them.
Every logger is set up to lose nothing, and none did. Median of 5 runs, with
the lowest and highest. The time ends when the file and its folder are
synchronized.

| Logger | SSD, synchronized every 100 ms (million rec/s) | Peak memory | File per record |
|---|---|---|---|
| NanoLog¹ | 3.02 (2.95–3.04) | 133 MiB | 264 B |
| Quill | 2.57 (2.36–2.58) | 446 MiB | 342 B |
| rosbag2 storage, default | 2.53 (2.48–2.57) | 11 MiB | 303 B |
| **dot-logger** | **2.31 (2.28–2.33)** | **16 MiB** | **377 B** |
| fmtlog | 2.24 (2.22–2.26) | 5 MiB | 303 B |
| rosbag2 storage, with CRC | 2.08 (2.06–2.11) | 11 MiB | 303 B |
| spdlog | 1.74 (1.70–1.75) | 10 MiB | 297 B |
| `tracing` | 0.87 (0.78–0.89) | 45 MiB | 300 B |

1. Synchronizes every write.

The ranges of Quill and of rosbag2's default format overlap. dot-logger loses
nothing here because the test calls again after each refusal, 10 to 11 million
times a run. A caller that does not call again loses what does not fit, as with
any logger that does not wait. The CPU of these runs is not shown: it would
count those repeated calls for dot-logger only.

### How long one call takes

On the SSD under the same synchronization, one record every 10 µs, 200,000 a
run, 5 runs. The calling thread does not sleep between the calls.

| Logger | Median | 99th percentile | Longest call of a run: median (lowest–highest) |
|---|---|---|---|
| fmtlog | 20 ns | 80 ns | 0.5 µs (0.5–0.6) |
| NanoLog | 30 ns | 130 ns | 0.6 µs (0.4–0.8) |
| Quill | 40 ns | 120 ns | 3.9 µs (3.7–5.0) |
| **dot-logger** | **100 ns** | **150 ns** | **1.4 µs (0.8–10.0)** |
| rosbag2 storage, default | 170 ns | 231 ns | 699 µs (688–984) |
| rosbag2 storage, with CRC | 251 ns | 380 ns | 1,058 µs (683–1,168) |
| rosbag2 storage, with CRC and a 100 MiB cache | 1,513 ns | 3,066 ns | 28 µs (20–33) |
| spdlog | 1,593 ns | 3,837 ns | 27 µs (21–37) |
| `tracing` | 2,344 ns | 3,687 ns | 32 µs (23–47) |

A single pause of the PC sets the longest call. In other runs of the same day
without the added synchronization, one call of dot-logger took 22 µs and one of
rosbag2 with its cache 451 µs. The records of a run do not fill that cache; calls
that find it full are not in this table.

### They do not do the same work

| Logger | What it writes | When its queue is full in this test | Settings |
|---|---|---|---|
| dot-logger | MCAP with a checksum and an index per chunk; clocks, sequence number and loss counters with every record. Synchronizes itself and reports completion | Refuses at once and counts, in the files too; the test calls again | 16,384 slots, 512 MiB limit, synchronized every 100 ms |
| NanoLog | Binary that a separate tool turns into text | The call waits | Default |
| Quill | A line of text | The queue grows, up to 2 GiB | Default |
| fmtlog | A line of text | The call waits (it drops by default) | Its thread polls without a pause (every second by default) |
| spdlog | A line of text | The call waits | Default asynchronous logger, 8,192 slots |
| `tracing` | A line of text | The call waits (it drops by default) | `tracing_appender::non_blocking` into an unbuffered `File`, one `write` a line, so that the test sees when each line is written; a buffered writer would be faster |
| rosbag2 | MCAP, with or without checksums | No queue: the calling thread writes the file. With the cache, records that do not fit are dropped | The storage layer only, cache off unless the table says so, in the `ros:lyrical-ros-base` container. No topics, no `ros2 bag record` |

The other loggers but NanoLog do not synchronize by themselves. For the CPU
figures a thread of the same process does it. For the other two tables a second
process does; its CPU is not shown, and it does not hold up their threads, while
dot-logger waits for its own synchronization. That difference is to their
advantage.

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
| 64 B | 85,433 rec/s (5.5 MB/s) | | |
| 256 B | none held¹ | **174,363 rec/s (44.6 MB/s)** | 62,818 rec/s (16.1 MB/s) |
| 1 KiB | 66,123 rec/s (67.7 MB/s) | 158,700 rec/s (163 MB/s) | |
| 4 KiB | **42,365 rec/s (174 MB/s)** | **66,913 rec/s (274 MB/s)** | not measured² |
| 64 KiB | **14,599 rec/s (957 MB/s)** | | 2,309 rec/s (151 MB/s)³ |
| 1 MiB | 736 rec/s (772 MB/s)⁴ | | |
| mixed: 256 B and 64 KiB⁵ | **61,623 rec/s (23.8 MB/s)** | | |

1. Six rates from 89,929 down to 69,585 rec/s. Two of the eight 60 s runs lost
   nothing; the others lost 13 to 138 of 4.2 to 5.4 million records.
2. The search reached the limit on SSD writes set before the measurement. The
   last 60 s run, at 45,229 rec/s, had lost 16 of 2,713,740 records.
3. Above it the real-time side refuses records: 3 of 145,860 at 2,431 rec/s.
   Everywhere else in the table the first loss is a gap in what the subscriber
   receives.
4. The 8 MiB window holds 8 records of this size.
5. 500 records of 256 B for each record of 64 KiB.

The next rate that lost records:

| Record, window | Rate | Lost |
|---|---|---|
| 64 B, 128 | 89,930 rec/s, 60 s | 42 of 5,395,800 |
| 1 KiB, 128 | 76,042 rec/s, 20 s | 15 of 1,520,840 |
| 4 KiB, 128 | 44,595 rec/s, 60 s | 17 of 2,675,700 |
| 64 KiB, 128 | 16,789 rec/s, 20 s | 1,439 of 335,780 |
| 1 MiB, 8 | 846 rec/s, 20 s | 7 of 16,920 |
| mixed, 128 | 64,829 rec/s, 60 s | 100 of 3,889,764 |
| 256 B, 512 | 183,540 rec/s, 60 s | 30 of 11,012,400 |
| 1 KiB, 512 | 182,505 rec/s, 20 s | 47 of 3,650,100 |
| 4 KiB, 512 | 76,950 rec/s, 20 s | 195 of 1,539,000 |
| 256 B, 128, with a file | 72,241 rec/s, 20 s | 199 of 1,444,820 |

These limits move from day to day. On 2026-12-26 the version of that day held
76,950 rec/s of 4 KiB with 512 records, where a 20 s run now lost 195 records,
and 12,695 rec/s of 64 KiB, where 14,599 now held.

**The window decides, not the CPU.** 128 records of 256 B last 1.4 to 1.8 ms
at these rates, and a longer pause of either side fills the window. For small
records at tens of thousands per second, ask for a
[larger window](../crates/dot-logger-client/README.md#choosing-the-receive-window).
Every loss is counted and reported to the subscriber.

### With more than it can send

Most records that arrived with far more offered, so with losses. Median of
three 2 s runs.

| Record | Window | Arrived |
|---|---|---|
| 256 B | 512 | 453,089 rec/s (448,785–462,949), 116 MB/s |
| 1 KiB | 512 | 482,303 rec/s (478,542–486,286), 494 MB/s |
| 4 KiB | 128 | 175,250 rec/s (174,446–176,844), 718 MB/s |
| 4 KiB | 512 | 266,970 rec/s (254,677–271,208), 1,094 MB/s |

A file output alone, offered 2.5 million records of 256 B per second, accepted
2.30 million on the SSD (2.24–2.32, three 2 s runs) and refused and counted the
rest.

## Reading files back

A snapshot of closed files, opened and read by one thread. "SSD" drops the page
cache before each step, "memory" reads files on a memory disk. Median of three
runs, per record.

| Files | From | Open | Page through all | Open and page | Replay without pauses |
|---|---|---|---|---|---|
| 256 B, 1 producer | SSD | 346 ns | 281 ns | 627 ns | 311 ns |
| | memory | 223 ns | 94 ns | 317 ns | 171 ns |
| 256 B, 8 producers | SSD | 400 ns | 476 ns | 876 ns | 518 ns |
| | memory | 272 ns | 274 ns | 546 ns | 350 ns |
| 256 B, 32 producers in 16 files at once | SSD | 420 ns | 458 ns | 878 ns | 520 ns |
| | memory | 284 ns | 292 ns | 576 ns | 370 ns |
| 4 KiB, 1 producer | SSD | 2,888 ns | 2,630 ns | 5,518 ns | 2,615 ns |
| | memory | 725 ns | 628 ns | 1,353 ns | 658 ns |

- **Opening reads and checks every record**, whatever is asked for afterwards:
  0.14 s for the 151 MB of the first row. A range of 1 ms in an open snapshot of
  about 400,000 records of 256 B then takes 3 to 5 ms.
- A file that several threads wrote takes longer to page through than one of a
  single thread: their records lie in turns, and a page is in the order of time.
- The figures of 4 KiB from memory differ by a third from hour to hour, those of
  one version as much as those of two.
- Most replay polls take 0.1 µs because several records are read at once; the
  one that reads takes longer: the 99th percentile is 0.1 to 8 µs from memory
  and up to 69 µs from the SSD, the 99.9th 6 to 12 µs and 40 to 104 µs. With 4
  producers of 4 KiB records it is 66 µs from memory. The first poll sorts the
  selection and took up to 76 ms.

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
  recorded every 5 s: at most 0.14 cores at the median of each stage, and never
  above half a core for 15 s in a row. No stage was repeated.
- The rules for what is published were
  [written down and reviewed](../.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md)
  before the measurement. The CPU at the same rate comes from a
  [measurement of the same day](../.cowork/05_verification/perf_runs/task066-2026-12-29/)
  with the same programs.
- Versions: Quill 14.1.0, fmtlog 2.3.0, spdlog 1.17.0, NanoLog `2a94d70`,
  `tracing` 0.1 with `tracing-appender` 0.2, rosbag2 0.33.4.

## Measuring again

The [raw data and scripts](../.cowork/05_verification/perf_runs/task062-s6-2026-12-29/)
are in the repository: `build.sh` builds the tools, `s6.py` runs the stages
(about 70 minutes, about 100 GB written to the SSD), `sum.py` prints the tables.
Reading files back was measured again with its stage D
([data](../.cowork/05_verification/perf_runs/task067-2026-12-29/s2/)); the 66 µs
of 4 producers come from `final-a.txt` and `final-b.txt` there.
The CPU at the same rate is
[`cost.py`](../.cowork/05_verification/perf_runs/task064-2026-12-26/cost.py) and
`table.py` next to it. The other loggers are fetched and built by
[`build.sh`](../.cowork/05_verification/perf_runs/task064-2026-12-26/build.sh).
The paths and the disks are those of this PC and have to be changed. For your own
machine, start with
[`scripts/throughput-sweep.py`](../scripts/throughput-sweep.py), which finds the
lossless network rate. This documentation is in English; the plan and the
reports are in Korean.
