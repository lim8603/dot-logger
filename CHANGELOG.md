# Changelog

All notable changes to this project are documented here. The project follows
[Semantic Versioning](https://semver.org/). Before 1.0, a breaking change
bumps the minor version (0.1 → 0.2) and every workspace crate shares one
version.

## [Unreleased]

### Documentation

- `examples/tracing_layer.rs`: the logger as a `tracing_subscriber` layer beside the
  log output an application already has. It needs nothing newer than 0.3.0.
- `examples/tracing_layer_robots.rs`: the same with several loggers in one process,
  picked by a span field.
- `LoggerBuilder::start` and the configuration guide say what the logger's threads
  take over from the thread that starts them: on Linux its scheduling policy,
  priority, nice value and CPU set.

## [0.3.0] — 2026-12-30 (preview)

Recording costs less, and files that several threads wrote read back faster. A
logger with only files writes them straight from the writers' queues: a record of
256 B takes 35 to 41 % fewer CPU cycles, a call almost half as long at the 99th
percentile, and the process less memory. `recover` tells a recovered file from an
undamaged one. A logger with only `continuous` outputs can write ahead between
synchronizations, and there is a
[configuration guide](docs/configuration.md). Still a GitHub pre-release; the
crates are not on crates.io yet.

```toml
[dependencies]
dot-logger = { git = "https://github.com/lim8603/dot-logger", tag = "v0.3.0" }
```

Code written for 0.2 compiles unchanged. Scripts that look at the exit code of
`dot-logger recover` need a change, and a memory budget that was just enough can be
too small in rare configurations (see the two Changed sections). Files and the
remote protocol are the same as in 0.2.

### Changed (breaking for scripts that use the CLI)

- `dot-logger recover` reports `recovered` with exit code 5 when a source was
  interrupted or damaged and everything before that point was recovered.
  Before, it ended with `complete` (0) when the file stopped between two chunks
  and with `limit` (3) otherwise. Such a file no longer ends the job: later
  sources are recovered too. Every source's row has a `result`, and
  `recovered_files` in the summary is the number of `recovered` sources.
- A source of which nothing could be recovered, such as an empty file, makes
  the job `invalid_data` (exit 4) instead of `limit` (exit 3) or
  `io_or_transport`, after the other sources were recovered. A compressed one
  still makes it `unsupported` (exit 2). `limit` now only means a limit. The
  results and exit codes are tabled under
  [Recovery](crates/dot-logger-cli/README.md#recovery).

### Changed

- The third worker thread of a logger with a `ring` output is named
  `dot-logger-disk`, not `dot-logger-del`: on Linux it also writes files out ahead
  of their synchronization and publishes full ones. Scripts that look for the old
  name need the new one.
- `Writer::try_log` derives the wall-clock time of a record from the monotonic
  clock and an offset that the logger compares with the system clock about
  every 100 ms. Right after the system clock was set, or after the machine was
  suspended, records carry the old wall-clock time until the next comparison.
  Monotonic times and the order of records are not affected. `try_log_at` is
  unchanged.
- A logger with file outputs, no network output and no `remote()` now writes its
  files straight from the writers' queues (see Performance), also with a raw
  pool or `Retention::events`. Several files with `Budget::io_threads` of 2 or
  more stay on the previous path. It is chosen at the start and needs no
  setting. What the files hold, the meaning of `sync_every`
  and the loss causes are the same. What differs:
  - `Plan::memory` and `Plan::required_bytes` are smaller. For
    `Preset::control(1000)` with one writer, `required_bytes` goes from 14.05
    to 13.15 MB. The input partition doubles, the others shrink. With thousands
    of channels and few slots they are larger instead: 32 writers of 4 slots and
    5,000 channels need 170.3 MB, not 169.2. `Plan::warnings` then holds
    `PlanWarning::DirectMemory`, and `start()` refuses a memory budget that was
    just enough before with `StartError::Budget`, which names the bytes needed.
    Several files need this sooner: with 100 channels, below 8 slots a writer.
  - While the disk pauses, each writer gets twice its own small slots accepted.
    Before, the second half was shared, so a small writer could use the room of
    a large one, or lose its own to it. Likewise small records no longer take
    the room of raw slots that are not in use. Raw slots are not doubled, as
    before, nor is the reserve of `WriterQuota::important`: normal records are
    refused once twice the small slots less the reserve are taken.
  - After a failed synchronization the loss counters hold every record written
    since the last good one. Before, records whose tracking slot had been used
    again were missing from them.
  - In the shutdown report every accepted record that did not end counts as
    `ingress`; the stages behind it (`queued`, `pending`, `in_flight`,
    `raw_in_use`, `raw_queued`, `raw_return_pending`) are 0. In a report at the
    deadline a waiting record counts as one copy in `totals.assigned`, however
    many files it goes to; at the end every copy is counted. `raw_loaned` still
    counts the originals the application holds, and the logger closes only once
    they are back.

### Added

- `Budget::sync_ahead(true)`, or `sync_ahead = true` under `[budget]` in a file:
  on Linux a logger with only `continuous` outputs then writes its files out
  between the synchronizations, as one with a `ring` output always does. Large
  records are no longer refused because a long `sync_every` makes each
  synchronization long: with 64 KiB records at 100 MB/s, a period of 1 s and 64
  raw slots, 2 % before and none now, for 0.24 of a core instead of 0.18 and
  256 KiB. Refusals while the disk itself is slow remain. Off by default. Where
  it can do nothing (other systems, no file output) `PlanWarning::NoSyncAhead`
  and `Health::sync_ahead == Some(false)` say so. `PlanSources` has a new last
  budget key, `budget.sync_ahead`; code that compares the whole list needs it.
- `Plan::write_path` and `Health::write_path` tell which way records take to the
  files: `WritePath::Direct` or `WritePath::Dispatched`.
- `PlanWarning::DirectMemory`: the direct path needs more memory for this plan
  than the other one would.

### Performance

- A logger with several files and one file thread takes 35 to 42 % fewer CPU
  cycles for a 256-byte record that goes to one of two or four files, and 30 %
  fewer for one that goes to both of two, on an SSD at 100,000 and 500,000
  records/s. With more records offered than fit, two files take 2.23 million a
  second instead of 1.40 million.
- The network output takes its accounting lock once for a small record instead
  of two times plus once per subscriber, and once for up to 64 acknowledgements
  instead of once each. On the test machine, 256-byte records at 100,000
  records/s take 16 % fewer CPU cycles each with one subscriber and 7 % fewer
  with three. When far more is offered than a subscriber can take, it keeps
  receiving: with 700,000 records/s offered, 384,000 instead of 56,000 a second.
- A logger that writes its files straight from the writers' queues (see Changed)
  no longer copies each record to an output queue or tracks its completion one
  by one. With one file, the 99th percentile of a `try_log` call went from 371 to 200 ns on the
  test machine, with the file in memory. With more 256-byte records offered than fit, 2.40 million a
  second reached the SSD instead of 1.83 million, and the process peaked at 16
  MiB instead of 26. Together with the next item, 256-byte records to a file on
  an SSD take 41 % fewer CPU cycles each at 100,000 records/s and 35 % fewer at
  500,000 records/s. Compared with the dispatcher, raw records take 7 % (64 KiB)
  to 27 % (4 KiB) fewer cycles each, and 256-byte records with an event window
  36 % fewer.
- Recording takes less CPU time. The memory of finished records now waits for
  the next ones instead of being freed whenever none arrived for a moment,
  marking records as synchronized reads the clock once per pass, and `try_log`
  reads one clock instead of two. On the test machine, 256-byte records to a
  file on an SSD take 14 % fewer CPU cycles each at 100,000 records/s and 9 %
  fewer at 500,000 records/s, and the 99th percentile of a `try_log` call went
  from 371 to 351 ns.
- Query pages and replay read the payloads that follow each other in a file
  together instead of one by one, and the file from front to back as far as the
  buffer holds what is due. On the test machine, paging through 256-byte records
  of 8 threads in one file takes 0.48 µs a record from an SSD with a cold page
  cache and 0.27 µs from memory; of one thread, 0.28 and 0.09 µs. Opening a
  snapshot and querying a narrow time range take about as long as before. A
  replay poll that reads for several records takes longer than one that read a
  single record: the slowest 0.1 % take about 10 µs from memory, with 4-KiB
  records of 4 threads 66 µs. One read covers at most 64 KiB; one record may wait
  for several, together never more than `QueryConfig::read_bytes` or the file's
  pin still permit. The buffer is the one the
  initial scan already reserved, now up to 1 MiB of it, so
  `QueryConfig::reservation` does not change.
- The network output sends a backlog in whole HTTP/2 frames. Records of about
  1 to 16 KiB no longer cost a second socket write for a few hundred bytes: on
  loopback, with more records offered than fit, one subscriber received about
  40% more 4 KiB records per second with a 512-record window and 10 to 17%
  more with the default one. Nothing waits for a frame to fill.

### Documentation

- [docs/configuration.md](docs/configuration.md): every setting with its default,
  values to start from, how to work out your own, and what to change for which
  symptom.
- [docs/performance.md](docs/performance.md): a comparison with other loggers at
  the same rate and the same synchronization, the lossless network rates and the
  speed of reading files back. It replaces the README's section on network
  throughput. The two tables are not comparable line by line: the old one used
  one 60 s run per rate with the `profiling` counters on, the new one uses three
  runs for the main sizes and builds without them.

### Fixed

- `Budget::io_threads` starts as many file threads as asked for, up to one a
  file, and gives them the files in turn. Three threads for four files were two.
  `Plan::required_bytes` no longer holds the stacks (2 MiB each) of threads
  beyond one a file, which never start.
- When a file thread panics, the records that did not end count as `Unknown`
  (cause `Unconfirmed`) with several file threads, a network output or
  `remote()` too, as they do otherwise. Those still waiting counted as refused by the output, in
  `failed` and `Health::outputs[].failed_records`.
- After a panic of the file thread, a shutdown report at the deadline counts the
  records that did not end as `unknown` at once, not as `pending` until every raw
  loan is back.

### Verified

- About 1,290 tests pass with Rust 1.96.0 and the 1.85 MSRV on Ubuntu
  24.04, Windows Server 2025 and macOS 15, and logs written on each of the
  three systems are read back on all three.
- 0.2.0 and this release work together: each reads the files the other wrote, and
  the CLI of each reads the status and the live records of a logger built with the
  other (Linux). The remote protocol major is still 1 and the file format is still
  `dot-logger/standard/2`.
- All integration tests, examples and test programs of 0.2.0 compile unchanged
  against this release.
- Compared with 0.2.0 on one Linux PC (`scripts/check-slowdown.py`), recording,
  calls, queries and replays as a whole are as fast or faster. One figure is
  worse: with 4-KiB records, the 99th percentile of a replay poll went from
  1.7 to 2.0 µs to 8.5 µs from memory and from 53 µs to 73 to 77 µs from an SSD with
  a cold page cache,
  because one poll in about 15 reads for the others. The whole replay takes 47 %
  and 8 % less time. With 256-byte records that percentile fell by about 90 %.
- Writers killed with `SIGKILL` under load (Linux, one PC), with one and with
  several files, left files without a gap in the records.
- The 24-hour soak, the 4-hour mixed run and the fault injection listed under
  0.1.1 were not repeated since, nor was the 4-hour run of the network output
  alone listed under 0.2.0.

### Known issues

- No production integration yet.
- With the default receive window of 128 records the network output loses copies
  of small records at high rates: a pause of a few milliseconds fills it. Of
  256 B, no rate tried held for three 60 s runs in a row; use a larger window
  ([docs/performance.md](docs/performance.md#network-output-without-a-loss)).
- A long `Budget::sync_every` refuses large records in real time in a logger with
  only `continuous` outputs, unless `Budget::sync_ahead` is on, and on systems
  other than Linux. Shorten the period or add raw slots there.
- Database outputs cannot be combined with the default `Logger`'s file and
  network outputs; use the advanced path for InfluxDB.
- No subscription detects a connection that stops silently (no keepalive); a call
  ends at its timeout. The idle heartbeat a marker subscription receives is not
  used to detect a dead link.
- After a real `ENOSPC` the file output stays failed for the rest of the
  session (`IoPoisoned`); InfluxDB 3 Core has no `query_numeric`; power
  loss, old Lichtblick files, write-error reopening, compression, remote
  pause or split, and the `paste` warning: unchanged from 0.1.1.

## [0.2.0] — 2026-12-25 (preview)

A logger can now pick its outputs: files, one network output, or both,
including a network-only logger with no file at all, with every copy sent to
subscribers counted until it is acknowledged or reported lost. The network
output can be switched off and on while running, and subscribers that ask see
exactly where each switch took effect. Settings can come from code, from an
option file, or both. The network output's lossless throughput is measured
and published ("Network output throughput" in the README). Still a GitHub
pre-release; the crates are not on crates.io yet.

```toml
[dependencies]
dot-logger = { git = "https://github.com/lim8603/dot-logger", tag = "v0.2.0" }
```

This release breaks code written for 0.1 (see the three Changed sections
below). Not in this release: database outputs are still only on the advanced
path (`adapters::influxdb`) and cannot be combined with the default
`Logger`'s outputs; whether they come in 0.2 or later is decided after their
design review.

### Added

- Core copy observer for the advanced routing API: a
  channel route can name an observer with `Route::observe`, and the
  dispatcher copies those records into a bounded single-producer ring
  (`RoutingConfig::observer`, `Router::take_observer`, `ObserverReader`)
  within the same dispatch, outside completion tracking. A configuration
  with no tracked target now starts when an observer is configured.
  `ObserverReader::try_next` returns an `ObservedItem`: a copied record
  (`ObservedRecord`) or, in the same ring order, a transmit switch marker
  (`ObservedMarker`, its per-producer boundary in the caller's buffer).
  `routing::ObserverCounts` is `#[non_exhaustive]`.
- Facade network output declaration:
  `LoggerBuilder::network_output(name, NetworkOutput)` with ring, copy
  budget, limits and initial switch, `LoggerBuilder::file_output_named` and
  `ChannelOptions::outputs_named`. Channels without a selection keep going
  to every file output (to every output when no file output exists). The
  copy ring is charged to the external memory partition on the same ledger
  as the server buffers.
- Network output thread and loss accounting: a
  `dot-logger-network` thread drains the copy ring into the subscriptions,
  woken by the routing host after a turn that copied. Every copy is counted
  once in `Health::network` (`NetworkHealth`): the copy ring (L1,
  `ObserverCounts`), the ring items (L2, `RingCounts`) and the subscription
  copies (L3, `SubscriptionCounts`, per subscription in
  `SubscriptionReport`); each identity holds within each fresh snapshot,
  and the final counts at shutdown agree across all stages.
  `Health::durability` (`Durability::File { sync_every }` or `None`). A
  failed network thread degrades only that output
  (`Degradation::OutputLosing`); file outputs keep recording. A copy that
  can never fit a subscription's window is `too_large` and takes no transfer
  number, so the subscriber sees no hole for it. `ObservedRecord::original`
  carries the raw original payload.
- Network-only logger: `start()` succeeds with only a
  `network_output`. No file, directory or IO thread is created;
  `Health::durability` is `None`, `Plan::sync_every` is `Duration::ZERO`
  and `Budget::sync_every` is not required (a given value is reported as the
  new `PlanWarning::Unused(Missing::SyncEvery)`); `drop_deadline` still is.
  Event windows are `EventError::NotConfigured`. Recipe
  `examples/recipes/l3_network.rs`; the README and the `logger` rustdoc
  table what each output combination guarantees.
- Shutdown reports per configured output:
  `FacadeReport::files_closed_at`, `files_late`, `network`
  (`NetworkReport { counts, finalized, reclaimed }`), and
  `files_complete()`, `files_settled()`, `network_loss()`, `is_lossless()`.
  The worker keeps watching the deadline while the last file segments are
  published and the network output finishes (it waits for subscribers'
  ACKs until the deadline), and `Closed` waits only for what is configured.
- `NetworkOutput::loss_file(path, max_bytes)`: an optional
  local summary of network losses as JSON Lines — one line per time
  interval of one loss cause (`start_unix_ns`, `end_unix_ns`, `cause`,
  `subscription`, `records`, `bytes`), sampled every 10 ms from the
  accounting counters (from zero at start, each sample as of one
  publication), at most 1,024 intervals per second (more are merged into
  their cause without losing a count, `NetworkHealth::loss_file_coarsened`),
  written by a dedicated thread from
  a four-second queue (overflow: `loss_file_dropped`), rotated to
  `<path>.1` at `max_bytes`. A write error is `Degradation::OutputLosing`.
- Feature `profiling`: opt-in cost measurement of the network
  output path in `dot_logger::profiling` — timed sections (network thread
  item, hub lock wait and hold, server chunk, frame encoding and ACK, client
  frame and handoff) and counters (frames and ACKs per record, contended
  locks, wakes). `dot-logger-client` forwards it for its sections. Not
  covered by SemVer; without the feature nothing is compiled in.

- Shared configuration type:
  `LoggerConfig` holds outputs, channel policies, writer quotas and budget
  fields, and `LoggerBuilder::config(LoggerConfig)` merges it with the code
  declarations in call order. A configuration with outputs replaces every
  output declared before it; channel policies and writer quotas are
  assigned field by field; code still registers channel types and writer
  names. `LoggerBuilder::explain()` returns `PlanSources`, the
  `ValueSource` of every budget field, output, channel policy field and
  writer quota. A topic or writer only a configuration names rejects start
  with the new `StartError::Undeclared`; a selection by index inside a
  configuration, or once a configuration replaced the outputs, is
  `StartError::InvalidOutputs`. Output names may not contain `#`
  (`StartError::Duplicate`).

- Option files, behind the new
  `config-file` feature: `LoggerConfig::from_toml_path` and
  `LoggerConfig::from_toml_str(text, base_dir)` read TOML schema version 1
  (budget, outputs, channel policies, writer quotas) up to 1 MiB, with
  paths relative to the file. Secrets are referenced only (`env` or `path`
  tokens, TLS file paths) and read after the whole document passed the
  schema; a literal secret is refused. Errors are `ConfigFileError`, a
  `ConfigFileErrorKind` with a line and column when known (reading errors
  and a missing `version` have none), and never show the text, values,
  paths or variable names. Checks run in steps — read, parse, schema,
  secrets — and in the schema step the first problem in the document is
  reported, except that a missing or wrong `version` comes first and a
  literal secret key comes first in its table; any other missing key is
  placed at the start of its table, an output with a wrong or unsupported
  `kind` checks only `name` besides it, and a secret error points at the
  key of its reference. A `network` output in a file needs the `remote`
  feature (`Unsupported`). New dependency: `toml` 1.2.3 (parser only).
  Example `config_file` with `examples/config/logger.toml`:
  one program whose outputs come from the file; a file output's directory
  must already exist.
- Runtime transmit switch of the network output (`remote` feature):
  `Logger::set_output_enabled(name, enabled,
  deadline, &mut boundary)` returns a `SwitchReceipt { epoch, changed,
  at_ns }` and fills the caller's `boundary` buffer (empty, or
  `OutputState::producers` long; otherwise `SwitchError::BoundaryLength`)
  with, per producer, the lowest `accepted_seq` the change applies to —
  the call allocates nothing. A zero deadline returns `Timeout` without
  making a command. It waits at most the deadline plus 100 ms
  (`Committed` grace); a call that returns later (a late wake-up,
  preemption) is counted in `OutputState::late_returns` and `max_late`. The worker never
  waits for a lock a switch caller holds: it leaves the switch for that
  turn and dispatch goes on.
  `Logger::output_state(name)` (`OutputState { epoch, enabled,
  subscribers, producers, late_returns, max_late }`, `None` for a name that
  is not the network output) and
  `Logger::switch_status(CommandId, &mut boundary)`
  (`Result<SwitchStatus, SwitchError>`). Each command has
  exactly one result: `SwitchError::Closing`, `Busy`, `Timeout` and
  `WorkerFailed` guarantee no effect; `Committed { id, epoch }` takes
  effect exactly once if the worker resumes, and `HostFailed { id, epoch }`
  means the worker ended before publishing the epoch. File outputs and the
  `remote()` tap have no switch (`NotFound`). Option files accept
  `enabled = false` on a network output. Up to four switch markers wait in
  the copy ring at once (a fifth switch is `Busy` until one is read); the
  ring reserves exactly those four control slots.
- Switch markers on the remote protocol (protocol major unchanged):
  `SubscribeRequest.epoch_markers` (0 off,
  1 preferred, 2 required) and the handshake's `epoch_markers` answer. Only
  a stream that asks gets three new frame kinds: the switch marker (3:
  `EpochMarker { epoch, enabled, at_ns, boundary }`, the boundary packed as
  12 bytes per producer), the idle heartbeat (4, every half age, from the
  server's timer — such a stream no longer ends after an idle age) and the
  End frame (5: `StreamEnd { reason, cut, unacked }`, the hub's counts for
  that stream at its end), after which the stream ends cleanly. Whatever
  the reason, the marker and gaps still waiting go before the End (under
  `Disconnect`, the copy over the limit is the last gap), so an unsent
  initial marker is still the first event and every transfer number is a
  record, a gap or a count in the End; the marker that overflowed is never
  sent. A server
  without a switch (the `remote()` tap) serves `preferred` without markers
  and refuses `required` (`UNIMPLEMENTED`). Streams that do not ask, and
  old clients, are unchanged. At start the longest marker frame for the
  logger's producers, measured with the real encoder, must fit
  `RemoteLimits::message_bytes` (otherwise `StartError::InvalidBudget`).
  Subscribe streams reserve each frame's length before writing it and send
  each piece as its own copy, so the encoding buffer never grows, and
  `RemoteLimits::reservation()` counts each subscription's sending as five
  messages plus 20 bytes (was two), above the three messages and fixed
  stream state the path holds (the frame being encoded, the encoding
  buffer and the copy HTTP/2 still holds). `http-body` (already a tonic
  dependency, same version) is now a direct dependency of `remote`. The
  external reservation grows accordingly (393,296 bytes with the default
  limits of four 32 KiB subscriptions). The protocol check also
  compares the schema's wire-code table and nested message types, with a
  self-test in CI.
- Client switch markers: `RemoteClient::epoch_markers(EpochMarkers::{Off,
  Preferred, Required})` chooses what later `subscribe` calls ask for (default
  `Off`, unchanged); `RemoteSubscription::has_epoch_markers()` tells what the
  server granted. `Required` against a server without markers (old server or
  the `remote()` tap) fails with `RemoteError::Unsupported`. A marker
  subscription yields `RemoteEvent::Epoch { epoch, enabled, at_ns, boundary }`
  (the boundary per producer id) in its stream place, consumes heartbeats
  itself, and ends with `RemoteEvent::End { reason: EndReason, server_cut,
  server_unacked, ack_unknown }`; the next `next` reads the stream's end and
  returns `Ok(None)` (once before that, an error status in its place reads as
  it would before End — a reset is `RemoteError::Transport` — and a frame in
  its place is `Corrupt`). A marker stream that ends without End fails with
  `RemoteError::Transport`. `ack_unknown` is the client's count when it read
  End — handed-off records whose acknowledgement was not confirmed — and is
  fixed then: later replies change neither it nor `acknowledged()`, and
  `acknowledged() + ack_unknown` equals the records handed off. On a marker
  subscription an ACK refused because the server already ended it (`Gone`) no
  longer closes the stream: `handoff` and `flush` report
  `AcknowledgementUnknown` (a later `handoff` still delivers the data, sends no
  ACK and counts it unknown), and `next` keeps reading until End, EOF or
  `timeout` after that first refusal, then fails. Every other ACK failure, and
  every failure on a plain subscription, closes the stream as before.

- `query::QueryBudget` implements `Clone` (clones share one ledger) and
  `Debug`.

- `NetworkOutput::window(records, bytes)` and the options-file key
  `window = { records, bytes }` of a network output: replace only the
  subscription window (`subscription_records`, `subscription_bytes`) of the
  derived or explicit limits, to trade throughput for memory without writing
  every `RemoteLimits` field. The copy ring follows unless `ring` is set.

- `FacadeReport::tap` and `Health::tap` (feature `remote`): a logger with the
  `remote()` tap now counts every copy the tap loses, summed over its
  subscriptions, in records and payload bytes. `TapReport` gives the copies
  offered and acknowledged, the ones dropped because a subscription window was
  full (`gap`), the ones still queued or half sent when the subscription ended
  (shutdown, disconnect or lease expiry: `cut`), and the ones sent whose
  acknowledgement never came (`unacked`). Every read is one consistent
  state. Shutdown still does not wait for the tap to drain.

### Performance

- Small records cost far less on the way to a file: the free space is read
  once per batch instead of once per record, a message header is written in
  one piece, and finished records hand their memory back to the dispatcher
  instead of freeing it on the IO thread. A batch reads the space again in a
  new file and when its own bytes could have used up the room; space taken by
  other programs is seen at the next reading. A single `append` always reads.
  A plan needs 32 bytes and 8 per output more (64 more on macOS), plus the
  preset's margin.
- The network output joins records that are already waiting into one socket
  write (up to 32 KiB, less with a small `message_bytes`) and no longer
  checks every record of the window for each one sent or acknowledged.
  Nothing waits for more records, and the memory reserved per subscription
  is unchanged.
- On Linux, in a logger with a `ring` output, no file output stops writing
  while a full file is synchronized: the thread that closes deleted files does
  it, and also writes out the open file ahead of its synchronization. What a
  synchronization confirms is unchanged; under more load than the disk takes,
  the confirmation can come later than before, with at most four full files or
  64 MiB waiting. After a crash, up to five `.active` files per output can
  remain instead of one.
- Measured on one Linux PC (mean of three 2 s runs, `profiling` off, more
  offered than was taken). One writer of 256 B into a file on an SSD: the
  cheaper records took it from 385,000 to 1,114,000 records/s, and in a second
  measurement the change to the synchronization took it from 1,060,000 to
  1,630,000. 4 KiB over the network output (loopback, 512 records in flight):
  341 → 784 MB/s. A mix with 64 KiB frames at 1,002,000 records/s is no longer
  refused on that SSD.

### Changed (breaking for client users)

- `#[non_exhaustive]` on `dot_logger_client::RemoteEvent` (new `Epoch` and
  `End` variants, themselves non-exhaustive) and `ClientError`: matches
  need a wildcard arm. A plain subscription never yields the new events.

### Changed (breaking for direct users of the core routing types)

- `Route` has a new `observe` field and `RoutingConfig` a new `observer`
  field; struct literals need `observe: None` and `observer: None`.
- `config::Resource` has a new `External` variant (observer ring
  reservations); exhaustive matches need an arm for it.

### Changed (breaking for facade users)

- **`FacadeReport::is_success()` and `Shutdown::is_success()` are stricter
  (same signature, different meaning).** Success now also requires every
  file segment to be published by the deadline: a `Closed` shutdown whose
  last segment was published after the deadline is no longer a success
  (`report.files_late == Some(true)`). Code that treated `Closed` as
  success, or that retries on `is_success() == false`, should read
  `files_late` and `files_settled()` to tell a late but complete file from
  a failed one. `is_success()` still judges files only; with a network
  output, use `is_lossless()` to include the network side. With no file
  output, `is_success()` means the core closed in time.
- **`LoggerBuilder::budget()` merges instead of replacing.** The first
  budget is kept as given; a later call (or a `config()` budget) now
  overrides only the fields its `Budget` sets:
  `budget(Budget::new().memory_bytes(a).sync_every(s)).budget(Budget::new().memory_bytes(b))`
  keeps `sync_every(s)` and uses `b`. Before, the second call replaced the
  whole budget. A field set to its default value still counts as set.
- **Start errors report name problems first.** `start()`, `plan()` and
  `explain()` now check names and selections (`Duplicate`, `Undeclared`,
  `InvalidOutputs`) before missing values (`Missing`) and the other start
  checks (`Conflict`, budget). A builder with both a duplicate topic and no
  budget now returns `Duplicate` instead of `Missing([Budget])`.
- `logger::Missing::FileOutput` is now `Missing::Output` (no output of any
  kind), and `StartError` has new variants `Conflict` (a second
  `network_output`, or one next to `remote()`) and `Undeclared` (a
  configuration names a topic or writer that code never registered).
- **Remote reservations are larger, also for the 0.1 `remote()` tap and an
  advanced-path `RemoteHub`.** `RemoteLimits::reservation()` now counts each
  subscription's sending as five messages plus 20 bytes (was two messages),
  393,296 bytes more with the default limits (four 32 KiB subscriptions). A
  memory budget sized exactly to 0.1.1 can now be too small (for the
  default `Logger`, `StartError::Budget`); add that much to the external
  partition.
- `Health` has new fields `durability` and (feature `remote`) `network` and
  `tap`,
  and `Degradation` a new `OutputLosing` variant.
- `PlanWarning` has a new `Unused` variant.
- `#[non_exhaustive]` on the facade report and error types `Health`,
  `OutputHealth`, `HealthState`, `Degradation`, `Failure`, `FacadeReport`,
  `Plan`, `PlanWarning`, `Missing`, `StartError`, `ShutdownError`,
  `EventError`, `ConfigError`, `LookupError` and `LogError`: matches need a
  wildcard arm and the structs
  cannot be built with a literal outside the crate. Later additions to them
  are then not breaking. `Shutdown`, `Logged` and `Level` stay exhaustive.

- The default limits derived for `remote()` and `network_output` (no explicit
  `RemoteLimits`) admit a subscription window of at least 128 records,
  whatever the writer slots: `subscription_records` is at least 128 and
  `subscription_bytes` at least 128 records of the largest slot, capped at
  8 MiB (up from the slots' sum capped at 4 MiB), so a subscriber can keep 128
  records of 64 KiB in flight. Each of the four subscriptions, and the network
  output's copy ring (which follows the window), reserve the larger window, so
  `plan().required_bytes` grows. With 64 KiB records and few slots the growth
  is largest: about 40 MiB for a network output and 32 MiB for the `remote()`
  tap with one 64 KiB slot, about 20 MiB and 16 MiB with 64 of them; with
  4 KiB records about 3 MiB. A budget that no longer fits fails `start()` with
  `StartError::Budget`; set a smaller window with `NetworkOutput::window`
  (see Added), or give `remote_with` explicit `RemoteLimits` for the
  `remote()` tap. Small-record throughput is bounded by the subscriber's
  receive window (measured on loopback, network only, 60 s, when the default
  changed: 128 records carried 2.0–2.1× the records of 64 at 64 B–4 KiB and 1.9× for
  the h6 mix; see "Network output throughput" in the README).
- The ingress queue of a writer has room for its raw slots beside its small
  ones (see Fixed). `plan().required_bytes` grows by 40 bytes per writer (32
  input, 8 worker), 160 input bytes per raw slot and, for a logger with raw
  slots, 16 worker bytes per writer and file output; the preset memory grows
  with it. The core's
  `CaptureOwner::input_reserved_bytes()` grows by the input part of that, so a
  `MemoryBudget::input_bytes` sized exactly to 0.1 can now be too small.
  Values are for 64-bit targets.
- `Budget::idle_wait` defaults to 500 µs (was 1 ms), so workers see new records
  and return raw slots sooner. With 64 raw slots of 64 KiB on a file and a
  network output, 4,000 records/s no longer hit `Capacity` (20 s runs on
  tmpfs). An idle logger with one file output uses about 3.4 % of a core
  instead of 2.0 % (one 15 s run each). Both were measured on Linux; on
  Windows and macOS the real sleep, and so both effects, depend on the
  system's timer resolution. Set `idle_wait` to 1 ms for the old behavior.

- Returning finished records to the dispatcher (see Performance) adds 32 bytes
  and 8 per output to `plan().required_bytes` (64 more on macOS), plus the
  preset's margin, with the same effect on an exact `memory_bytes`.
- A logger with a `ring` output has one more worker thread
  (`dot-logger-del`, see Fixed). `plan().required_bytes` grows by its 256 KiB
  stack, so a `memory_bytes` set exactly to the old requirement fails
  `start()` with `StartError::Budget`. `Shutdown::Closed` also waits until
  every deleted file is closed.

### Fixed

- A small record could be refused with `Capacity` although there was room.
  After each synchronization the logger marks the written records, and a
  writer that needed the tracking slot being marked was refused: one record at
  a time, about one in two million at 1 million records/s. It took more
  records per `sync_every` than twice the writer's slots. The marking now
  starts ahead of the writer, so it normally ends before the writer comes
  around; a worker held up in the middle of it can still cause a refusal.
- `Health::network` could show `ring` one record short of adding up in a
  reading with `stale == false`: a record was counted as copied just after
  the network thread could already take it. It is counted first now.
- Deleting the oldest file of a `ring` output held the file thread for 43 to
  45 ms (256 MiB, ext4), and 64 KiB records at 100 MB/s with 64 raw slots were
  refused at each change to a new file. The file thread now only removes the
  name; another thread closes the file, which is what takes the time. In the
  same two runs of 38 s (files synchronized every 100 ms) nothing was refused,
  and the change took 3.0 to 10.1 ms instead of 46.6 to 48.7. Measured on
  Linux (ext4) only. When several files are deleted
  together, the directory is synchronized once instead of once per file.
- `Producer::try_record_raw` refused raw originals with `Capacity` although
  their loan already held a raw slot: they also counted against the
  writer's small slots, so `WriterQuota::small(4, 256).with_raw(64, ..)` could
  queue only 4 of its 64 originals before the next worker turn. The raw pool
  alone now bounds them, and queued originals no longer take room from small
  records or from the Important reserve.
- A file output's write batch could hold every raw slot of a writer until the
  batch wait (`Budget::batching`, 10 ms by default) ended, refusing
  `try_acquire` meanwhile. The batch is now written as soon as it holds half
  of a writer's raw slots, divided by the number of file outputs.
- `shutdown` waited for the batch wait (`Budget::batching`) before writing the
  last held batch, and ended `Incomplete` when that wait was longer than its
  deadline. A held batch is now written as soon as shutdown begins.
- Subscribers lost records to Gaps at rates their link and CPU could carry,
  because the receive window stayed full while ACKs waited unseen:
  - The default `Logger`'s remote serving thread, while busy sending, left
    arrived ACKs unread for about 3 ms. It now looks for them after every task.
  - A subscription with records waiting kept that thread until about 400 KiB
    were queued, so nothing was written and no ACK read meanwhile. It now lets
    the connection run after every 64 KiB.
  - The server spent two socket writes on each record; it now uses one, which
    alone took about a quarter off the serving thread's CPU time at 42,000
    records/s of 4 KiB.
  - `RemoteSubscription::next` left a finished ACK request unnoticed for up to
    5 ms when no frame arrived, and with it the ACKs queued behind it.
  - The client's connection kept reading while the server kept sending, up to
    about 500 KiB, before the subscriber got a turn to take records and send
    ACKs. It now yields every few reads.

- The `remote()` tap lost copies without a trace: a subscriber that read
  slowly saw only a gap, and copies still queued when shutdown closed the tap
  were missing from the subscriber and from every report (a plain subscription
  ends with no end marker). They are now counted and reported (see
  `FacadeReport::tap` and `Health::tap` under Added); the tap's behavior
  itself is unchanged.

- Remote subscribers of the default `Logger` (`remote()`) missed records
  when a full continuous retention failed part of a write batch: records
  the output still flushed into the file after the failure were not copied
  to subscribers, and no Gap reported them. Subscribers now receive every
  record the first file output holds.

### Security

- `Cargo.lock` takes `serde_json` 1.0.157 for RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650. dot-logger's own requirement is a range, so a project
  with its own `Cargo.lock` should run `cargo update -p serde_json`.

### Verified

- About 1,150 tests pass with Rust 1.96.0 and the 1.85 MSRV on Ubuntu
  24.04, Windows Server 2025 and macOS 15, and logs written on each of the
  three systems are read back on all three.
- Wire compatibility with 0.1.1 both ways: a 0.1.1 client on this release's
  network output or `remote()` tap reads only frames it knows, and this
  release's client works against a 0.1.1 server with markers off or
  preferred and refuses it when markers are required. The remote protocol
  major is still 1 and the file format is still `dot-logger/standard/2`.
- The 24-hour soak, the 4-hour mixed run and the fault injection listed
  under 0.1.1 were not repeated for this release; they covered the file path,
  not the network output added here. The network output alone ran once for
  4 hours without a loss: 20,040 records/s of 256 B and 64 KiB (7.7 MB/s),
  a 128-record window, one subscriber, loopback without TLS, on Linux.
- Writers killed with `SIGKILL` under load (Linux, one PC) left files that
  `dot-logger recover` restored up to their last complete chunk, with no gap
  in the records across the files.
- The network output's lossless throughput, per record size from 64 B to
  1 MiB, was measured on loopback on Linux (realtime kernel) and is
  published in the README with its conditions. Under a network output at
  0.8 of the file-only limit, the file output lost nothing and its
  saturated throughput fell by at most 1.8 % (2026-12-20, before the changes
  under Performance; not repeated since).

### Known issues

- No production integration yet.
- Network-output throughput of records up to 4 KiB is bounded by the
  subscriber's receive window, which a pause of a few milliseconds fills, not
  by CPU (see "Network output throughput" in the README).
- A long `Budget::sync_every` refuses large records in real time in a logger
  with only `continuous` outputs, and on systems other than Linux: each
  synchronization then has more data to write out and holds the file thread
  longer than the slots last. With 64 raw slots, 64 KiB records at 100 MB/s
  were refused at 1 s (2 %) and not at 100 ms or 20 ms (Linux). Shorten the
  period or add raw slots. A `ring` output on Linux writes ahead and refused
  none.
- `dot-logger recover` ends with `limit` (exit 3) when the file that was open
  at a crash stops inside a chunk, although everything before it is
  recovered. List that file last (see "Recovery" in the CLI README).
- Database outputs cannot be combined with the default `Logger`'s file and
  network outputs; use the advanced path for InfluxDB.
- No subscription detects a connection that stops silently (no keepalive,
  as in 0.1.1); a call ends at its timeout. The idle heartbeat a marker
  subscription receives only keeps the server's idle lease alive and is not
  used to detect a dead link.
- After a real `ENOSPC` the file output stays failed for the rest of the
  session (`IoPoisoned`); InfluxDB 3 Core has no `query_numeric`; power
  loss, old Lichtblick files, write-error reopening, compression, remote
  pause or split, and the `paste` warning: unchanged from 0.1.1.

## [0.1.1] — 2026-11-28 (preview)

A patch preview. File output now starts on macOS and Windows, and the
release adds the 24-hour soak, a 4-hour mixed run, fault injection and
cross-OS file exchange to the verification. Still a GitHub pre-release; the
crates are not on crates.io yet.

```toml
[dependencies]
dot-logger = { git = "https://github.com/lim8603/dot-logger", tag = "v0.1.1" }
```

### Added

- `diagnostics::available_bytes`: free space below a path on Linux, macOS
  and Windows. A missing path is an error on every OS.
- `ReceiverConfig::reservation_bytes` (client) and
  `Reassembler::reservation_bytes` (core): the budget bytes one live receiver
  reserves. Size a `LiveBudget` or `QueryBudget` as subscriptions times this
  value; the receiver's bookkeeping differs by platform, so a formula built
  from the payload size alone can fall short on macOS.
- `influxdb_write` example (`--features influxdb`): the advanced-path
  InfluxDB v2 `Writer` writes a few points and reads the numeric ones back.
  `scripts/check-influxdb.py --example` runs it against a throwaway DB.
- `scripts/check-influxdb.py --server v3`: runs the live InfluxDB tests and
  the example against InfluxDB 3 Core 3.12.3 and checks the stored rows
  with SQL.

### Changed

- README: InfluxDB output is on the advanced path (`adapters::influxdb`),
  not the default `Logger`.
- `adapters::influxdb` and README: server version table. InfluxDB 3 Core
  takes the same writes through its v2-compatible API but has no Flux, so
  `query_numeric` needs InfluxDB 2.x. On 3 Core a batch with a type conflict
  is rejected whole (still reported as `Unknown`).

### Fixed

- File output on macOS and Windows: `Logger::start()` failed with
  `Unsupported` because the free-space check and the directory sync were
  Linux-only. They now use `statvfs` on Unix and the `fs4` crate on Windows,
  and Windows skips the directory sync (NTFS journals it). On Windows, keep
  logs on a local NTFS volume: after a power loss a just-removed ring file
  can reappear, and FAT32, exFAT and network shares give no such guarantee.
- Memory accounting on macOS: Apple's std allocates a lock's storage on its
  first use, which the facade, remote hub and live receivers did not count.
  Each warmed lock now adds 64 bytes to its reservation (0 elsewhere), so a
  budget sized exactly to the old figure on macOS may need a little more.
- MCAP files record the writing version in their header (`dot-logger/0.1.1`)
  instead of a fixed `dot-logger/0.1.0`.

### Security

- `Cargo.lock` takes `url` 2.5.9 for RUSTSEC-2026-0592 (stack overflow in
  `Url::origin()` on nested `blob:` URLs), reached through `reqwest` with the
  `influxdb` feature. dot-logger's own requirements are ranges, so a project
  with its own `Cargo.lock` should run `cargo update -p url`.

### Verified

- About 750 tests pass with Rust 1.96.0 and the 1.85 MSRV, on Ubuntu 24.04,
  Windows Server 2025 and macOS 15. File output tests that ran on Linux only
  now run on all three.
- Logs written on Linux, Windows and macOS are read back on all three in CI.
- A 24-hour soak on the PREEMPT_RT kernel (432 million records, about
  2.5 MB/s, 16 GiB ring) finished with no loss, rejection or missed deadline,
  and every remaining file read back intact.
- A 4-hour run with the same load added, at the same time, another process
  reading closed files, two remote subscribers, status polling and event
  protection while the ring deleted old files. No record was lost or
  rejected, no deadline was missed, real-time threads did not allocate, and
  every file read was intact.
- Fault injection on the same PC: a slow disk, stalled subscribers, a full
  disk, a dropped network link and repeated `SIGKILL`, with no missed
  deadline. On the slow and full disk the loss report matched the gaps in the
  files; the other faults lost no record from the files, and after each
  `SIGKILL` the closed files were intact and the recovered records had no
  gaps.

### Known issues

- No production integration yet.
- A subscriber does not notice a connection that stops silently (no
  keepalive); only the command timeout ends it. A closed connection is
  noticed at once.
- After a real `ENOSPC` the file output stays failed for the rest of the
  session (`IoPoisoned`), while real-time capture keeps accepting records and
  counts them as failed. Restart the logger once space is back.
- On InfluxDB 3 Core, `query_numeric` is not available (no Flux); use
  InfluxDB 2.x for queries.
- Power loss, old Lichtblick files, write-error reopening, compression,
  remote pause or split, and the `paste` warning: unchanged from 0.1.0.

## [0.1.0] — 2026-11-22 (preview)

The first preview release of dot-logger, a Rust logging and telemetry library
for robotics and real-time applications. It is a GitHub pre-release: the API
may still change, and the crates are not on crates.io yet.

```toml
[dependencies]
dot-logger = { git = "https://github.com/lim8603/dot-logger", tag = "v0.1.0" }
```

### Added

- **Real-time safe capture.** `try_log` never blocks or allocates. A full
  queue is a counted rejection, and important records can have reserved slots.
- **Bounded resources.** Memory partitions, queues and file budgets are
  declared up front. Control-loop presets compute them, `plan()` previews
  them, and `calibrate` measures a device profile.
- **Native MCAP storage** (`dot-logger/standard/2`). Your own schema and
  encoding are kept, and metadata and loss counters are stored in the
  `.logger/meta` and `.logger/loss` channels. Files open in Foxglove,
  Lichtblick and the `mcap` tools without conversion.
- **Retention.** A ring limit, event protection before and after
  `mark_event`, and rotation at configuration revision boundaries.
- **Runtime control.** Change channel levels and sampling while running
  (`set_channel`, `dot-logger config apply`).
- **Recovery and loss reports.** `recover` restores interrupted files, and
  `loss` reports cumulative loss counters.
- **Remote access.** A gRPC server for subscribe, query, replay, status and
  completion, with batched and pipelined acknowledgements. The `dot-logger`
  CLI and the `dot-logger-client` crate use it.
- **Viewer.** `dot-logger-viewer` provides a Foxglove WebSocket bridge for
  live data and recorded replay, and a read-only operations dashboard.
- **Operations.** Telemetry windows (10/60/300 s), before/after comparison,
  and file system checks (`check`).
- **Power alarm path** (advanced, off by default). On a UPS warning,
  important files are synchronized in priority order.
- **Adapters.** `tracing` and `log` input, InfluxDB v2 output.

### Formats and protocols

| Interface | Version |
|---|---|
| File profile | `dot-logger/standard/2` |
| Offline manifest | `schema_version: 2` |
| Loss report | v2 |
| gRPC protocol | major 1 |
| Viewer WebSocket | `foxglove.websocket.v1` |
| Dashboard data | `dot_logger.viewer.dashboard.v1` |

Development formats are not accepted as input: the `dot-logger/standard/1`
file profile and version 1 manifests.

### Verification

- About 740 tests pass with Rust 1.96.0 and the 1.85 MSRV. The core
  ownership, routing, completion, retention, storage-fault, query and replay
  tests also run under Miri.
- CI passes on Ubuntu 24.04, Windows Server 2025 and macOS 15 with both Rust
  versions, including the real-time allocation tests.
- Performance and power-loss behavior were measured on one Linux x86_64 PC,
  with both a generic and a PREEMPT_RT kernel. The numbers in the README are
  not guarantees for other hardware.

### Known issues

- No 24-hour soak test and no production integration yet.
- Files have not been exchanged between different operating systems
  (written on one, read on another) in a test.
- The power alarm path was verified with simulated UPS signals and real file
  IO, not with a physical UPS. Durability on physical power loss is not
  claimed.
- Some `standard/2` files written before Schema/Channel registration moved
  ahead of the message chunks show a 1970 start in Lichtblick and fail its
  preload. `dot-logger recover` writes a compatible copy.
- Reopening after a write error, compressed writing, and remote pause or
  split are not implemented.
- The indirect dependency `paste` is reported as unmaintained (one RustSec
  warning, no vulnerability). `cargo audit` does not check the vendored MCAP
  crate (`vendor/mcap-0.26.0`); check MCAP advisories by hand.

[0.3.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.3.0
[0.2.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.2.0
[0.1.1]: https://github.com/lim8603/dot-logger/releases/tag/v0.1.1
[0.1.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.1.0
