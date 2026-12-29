//! Reads several inline payloads with one system call. The records that follow
//! each other in a file are mostly due at about the same time, so a window
//! covers a run of them. Where it can, a window begins where the last one of the
//! file ended: the disk is then read in order, which it does fastest.
use super::{Query, Row, matches_filter, timestamp};
use std::io::{Read, Seek, SeekFrom};

/// How the buffer is divided: the windows, and whether they fill in the order of
/// the file or begin at the record that needs one. When too many windows are
/// replaced before they were used, more ranges are due at once than fit, and
/// the next way is tried.
const WAYS: [(usize, bool); 4] = [(16, true), (32, true), (16, false), (32, false)];
/// Windows of the first way, the largest.
const WINDOWS: usize = WAYS[0].0;
const MOST_WINDOWS: usize = 32;
/// Largest range one window covers.
const WINDOW_BYTES: usize = 64 * 1024;
/// Bytes between payloads worth reading to save one call. The payloads' own
/// second copy, out of the window, costs less than a call at any size a
/// window holds (measured up to 24 KiB).
const BYTES_PER_READ: u64 = 8 * 1024;
/// This many wasted windows among `REPLACED` end a way.
const WASTED: u32 = 4;
const REPLACED: u32 = 16;
/// This many windows used well in a row lead back to the first way, twice as
/// many each further time.
const GOOD: u32 = 64;
/// Records read alone when windows are wasted in the last way too, twice as many
/// each further time up to the second number.
const ALONE: u32 = 16;
const MOST_ALONE: u32 = 1024;

#[derive(Clone, Copy, Default)]
struct Window {
    source: usize,
    start: u64,
    length: usize,
    /// The row behind the last one it covers.
    behind: usize,
    // Records this window was read for, how many it has served, and their bytes.
    expected: usize,
    served: usize,
    served_bytes: usize,
    used: u64,
}

/// The record a page or replay is about to return, and what it may read.
pub(super) struct Upcoming<'a> {
    /// Grouped by source, in the order of the files.
    pub(super) rows: &'a [Row],
    /// The record to read now, as an index of `rows`.
    pub(super) at: usize,
    pub(super) query: Query,
    /// Longer payloads become blobs, which a window never serves.
    pub(super) inline_bytes: usize,
    /// Bytes the caller may still read, this record's included. What is read
    /// for this record never exceeds it, short of a second try after an error.
    pub(super) allowance: u64,
}

/// Whether one read for `records` is worth `vain` bytes that are none of theirs.
fn pays(vain: u64, records: usize) -> bool {
    vain <= (records as u64).saturating_sub(1) * BYTES_PER_READ
}

/// Rows worth reading at once.
struct Run {
    first: usize,
    behind: usize,
    end: u64,
    records: usize,
}

impl Upcoming<'_> {
    fn end(&self, row: usize) -> u64 {
        self.rows[row].payload_offset + self.rows[row].record.payload_len as u64
    }

    /// The first run at or behind `from`, up to `longest` bytes, of records the
    /// query has yet to return. None when a run there does not pay.
    fn run(&self, from: usize, longest: u64) -> Option<Run> {
        let source = self.rows[self.at].source;
        let now = timestamp(&self.rows[self.at], self.query.basis).ok()?;
        let due = |row: &Row| {
            (1..=self.inline_bytes).contains(&row.record.payload_len)
                && matches_filter(row, self.query)
                && timestamp(row, self.query.basis).is_ok_and(|t| now <= t && t < self.query.to)
        };
        let first = (from..=self.at).find(|i| due(&self.rows[*i]))?;
        let start = self.rows[first].payload_offset;
        let mut run = Run {
            first,
            behind: first,
            end: start,
            records: 0,
        };
        let mut payloads = 0;
        for (i, row) in self.rows.iter().enumerate().skip(first) {
            if row.source != source || self.end(i) - start > longest {
                break;
            }
            if due(row) {
                run.behind = i + 1;
                run.end = run.end.max(self.end(i));
                run.records += 1;
                payloads += row.record.payload_len as u64;
            }
        }
        let between = (run.end - start).saturating_sub(payloads);
        (run.records > 1 && pays(between, run.records)).then_some(run)
    }
}

pub(super) struct Windows {
    buffer: Vec<u8>,
    windows: [Window; MOST_WINDOWS],
    /// Index of `WAYS`, and the bytes of one of its windows.
    way: usize,
    size: usize,
    replaced: u32,
    wasted: u32,
    good: u32,
    good_enough: u32,
    /// Records still to be read alone, and how many the next time.
    alone: u32,
    next_alone: u32,
    clock: u64,
}

impl Windows {
    /// Takes over the scan buffer, which the reservation already counts.
    pub(super) fn new(mut buffer: Vec<u8>) -> Self {
        // A multiple of every way's number of windows.
        let size = (buffer.len() / MOST_WINDOWS).min(WINDOW_BYTES * WINDOWS / MOST_WINDOWS);
        buffer.truncate(size * MOST_WINDOWS);
        buffer.shrink_to_fit();
        let mut windows = Self {
            buffer,
            windows: [Window::default(); MOST_WINDOWS],
            way: 0,
            size: 0,
            replaced: 0,
            wasted: 0,
            good: 0,
            good_enough: 0,
            alone: 0,
            next_alone: 0,
            clock: 0,
        };
        windows.restart();
        windows
    }

    /// Another query begins: what the last one taught does not hold for it.
    pub(super) fn restart(&mut self) {
        self.good_enough = GOOD;
        self.alone = 0;
        self.next_alone = ALONE;
        self.divide(0);
    }

    fn divide(&mut self, way: usize) {
        self.way = way;
        self.size = self.buffer.len() / WAYS[way].0;
        self.windows = [Window::default(); MOST_WINDOWS];
        (self.replaced, self.wasted, self.good) = (0, 0, 0);
    }

    /// Read the payload of the record at `next.at` into `out`.
    pub(super) fn read<R: Read + Seek>(
        &mut self,
        reader: &mut R,
        next: &Upcoming<'_>,
        out: &mut [u8],
    ) -> std::io::Result<()> {
        if out.is_empty() {
            return Ok(());
        }
        let row = &next.rows[next.at];
        let (source, offset) = (row.source, row.payload_offset);
        self.clock += 1;
        for (i, w) in self.windows[..WAYS[self.way].0].iter_mut().enumerate() {
            let end = w.start + w.length as u64;
            if w.source == source && offset >= w.start && offset + out.len() as u64 <= end {
                w.served += 1;
                w.served_bytes += out.len();
                w.used = self.clock;
                let base = i * self.size + (offset - w.start) as usize;
                out.copy_from_slice(&self.buffer[base..base + out.len()]);
                return Ok(());
            }
        }
        if self.alone > 0 {
            self.alone -= 1;
        } else if self.fill(reader, next, out) {
            return Ok(());
        }
        // Also after an error in a window: one beyond this record must not fail it.
        reader.seek(SeekFrom::Start(offset))?;
        reader.read_exact(out)
    }

    /// Read windows up to the one with the record, and it into `out`. False when
    /// no window has it.
    fn fill<R: Read + Seek>(
        &mut self,
        reader: &mut R,
        next: &Upcoming<'_>,
        out: &mut [u8],
    ) -> bool {
        let mut from = self.behind_last(next).unwrap_or(next.at);
        let mut left = next.allowance;
        loop {
            let longest = left.min(self.size as u64);
            let Some(run) = next.run(from, longest) else {
                if from == next.at {
                    return false;
                }
                from = next.at;
                continue;
            };
            let way = self.way;
            let Some(slot) = self.replace() else {
                return false;
            };
            if self.way != way {
                // Its windows have another size, and none is filled.
                from = next.at;
                continue;
            }
            let start = next.rows[run.first].payload_offset;
            let length = (run.end - start) as usize;
            let base = slot * self.size;
            self.windows[slot] = Window::default();
            let bytes = &mut self.buffer[base..base + length];
            if reader.seek(SeekFrom::Start(start)).is_err() || reader.read_exact(bytes).is_err() {
                return false;
            }
            left -= length as u64;
            let here = run.behind > next.at;
            self.windows[slot] = Window {
                source: next.rows[next.at].source,
                start,
                length,
                behind: run.behind,
                expected: run.records,
                served: usize::from(here),
                served_bytes: if here { out.len() } else { 0 },
                used: self.clock,
            };
            if here {
                let at = (next.rows[next.at].payload_offset - start) as usize;
                out.copy_from_slice(&bytes[at..at + out.len()]);
                return true;
            }
            from = run.behind;
        }
    }

    /// The row behind the last window of the record's file, if the windows fill
    /// in order and hold all that lies between it and the record. A smaller limit
    /// makes the rare long call shorter and reading from a disk much slower.
    fn behind_last(&self, next: &Upcoming<'_>) -> Option<usize> {
        let (count, in_order) = WAYS[self.way];
        let source = next.rows[next.at].source;
        let behind = self.windows[..count]
            .iter()
            .filter(|w| w.source == source && w.expected > 0)
            .map(|w| w.behind)
            .max()?;
        let room = (self.buffer.len() - self.size) as u64;
        let gap = (next.end(next.at)).saturating_sub(next.rows.get(behind)?.payload_offset);
        (in_order && behind <= next.at && gap <= room.min(next.allowance)).then_some(behind)
    }

    /// The window to give up: one that served all it was read for, else the one
    /// unused for longest. It may change the way, which empties all windows.
    /// None when windows are not worth it for a while.
    fn replace(&mut self) -> Option<usize> {
        let count = WAYS[self.way].0;
        let slot = (0..count).min_by_key(|i| {
            let w = &self.windows[*i];
            (w.served < w.expected, w.used)
        })?;
        let old = self.windows[slot];
        if old.expected == 0 {
            return Some(slot);
        }
        let last = self.way + 1 == WAYS.len();
        // It paid if it read no more in vain than its calls saved are worth.
        // The next way is better already when half of it was in vain.
        let vain = old.length - old.served_bytes.min(old.length);
        let paid = pays(vain as u64, old.served);
        self.replaced += 1;
        if !paid || (!last && old.served * 2 < old.expected) {
            self.wasted += 1;
            self.good = 0;
        } else {
            self.good += 1;
        }
        if self.wasted == WASTED {
            if last {
                self.alone = self.next_alone;
                self.next_alone = (self.next_alone * 2).min(MOST_ALONE);
                (self.replaced, self.wasted) = (0, 0);
                return None;
            }
            self.divide(self.way + 1);
            return Some(0);
        }
        if self.way > 0 && self.good >= self.good_enough {
            self.good_enough = self.good_enough.saturating_mul(2);
            self.divide(0);
            return Some(0);
        }
        if self.replaced == REPLACED {
            (self.replaced, self.wasted) = (0, 0);
        }
        Some(slot)
    }
}

// Safe code over megabytes of file bytes: nothing for Miri to find, and slow.
#[cfg(all(test, not(miri)))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::capture::{CaptureReceipt, CapturedRecord, Level, RecordMetadata};
    use crate::query::TimeBasis;
    use std::io::Cursor;

    /// Counts calls and bytes, and reads that do not go on where the last one
    /// ended; reading any byte from `bad` on fails.
    struct Source {
        file: Cursor<Vec<u8>>,
        jumps: usize,
        end: u64,
        calls: usize,
        bytes: usize,
        bad: u64,
    }
    impl Read for Source {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.file.position() + out.len() as u64 > self.bad {
                return Err(std::io::Error::other("bad sector"));
            }
            self.calls += 1;
            // Up to the framing between two records is no jump.
            self.jumps += usize::from(self.file.position().wrapping_sub(self.end) > 200);
            let n = self.file.read(out)?;
            self.end = self.file.position();
            self.bytes += n;
            Ok(n)
        }
    }
    impl Seek for Source {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.file.seek(to)
        }
    }
    fn row(source: usize, payload_offset: u64, payload_len: usize, mono_ns: u64) -> Row {
        Row {
            record: CapturedRecord {
                receipt: CaptureReceipt {
                    session_id: 1,
                    producer_id: 0,
                    accepted_seq: 1,
                },
                metadata: RecordMetadata {
                    channel_id: 1,
                    schema_id: 1,
                    schema_version: 1,
                    mono_ns,
                    real_ns: 0,
                    source_time: None,
                    level: Level::Info,
                    importance: None,
                },
                revision: 1,
                payload_len,
            },
            source,
            payload_offset,
        }
    }
    /// `count` records of `len` bytes per source, `gap` bytes apart. Record `n` of
    /// a source is due at `time(n)`.
    fn files(
        sources: usize,
        count: usize,
        len: usize,
        gap: usize,
        time: impl Fn(usize) -> u64,
    ) -> (Vec<Source>, Vec<Row>) {
        let step = len + gap;
        let files = (0..sources).map(|s| Source {
            file: Cursor::new(
                (0..count * step)
                    .map(|i| (i * 7 + i / 251 + s) as u8)
                    .collect(),
            ),
            jumps: 0,
            end: 0,
            calls: 0,
            bytes: 0,
            bad: u64::MAX,
        });
        let time = &time;
        let rows = (0..sources)
            .flat_map(|s| (0..count).map(move |i| row(s, (i * step) as u64, len, time(i))));
        (files.collect(), rows.collect())
    }
    const ALL: Query = Query {
        basis: TimeBasis::Mono,
        from: 0,
        to: 1 << 64,
        channel: None,
        minimum_level: Level::Trace,
    };
    /// The rows a query returns, in its order.
    fn order(rows: &[Row], query: Query) -> Vec<usize> {
        let mut order: Vec<usize> = (0..rows.len())
            .filter(|i| matches_filter(&rows[*i], query))
            .collect();
        order.sort_by_key(|i| (rows[*i].record.metadata.mono_ns, *i));
        order
    }
    /// When record `n` is due in a file into which `writers` threads, all at
    /// the same rate, had `run` records written at a time.
    fn runs(writers: usize, run: usize) -> impl Fn(usize) -> u64 {
        move |n| (n / run / writers * run + n % run) as u64
    }
    fn shuffled(n: usize) -> u64 {
        (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 20
    }
    fn next(rows: &[Row], at: usize, query: Query) -> Upcoming<'_> {
        Upcoming {
            rows,
            at,
            query,
            inline_bytes: 1 << 20,
            allowance: u64::MAX,
        }
    }
    /// Read the rows in `order` and compare them with the file.
    fn read_all(windows: &mut Windows, files: &mut [Source], rows: &[Row], order: &[usize]) {
        read_query(windows, files, rows, order, ALL);
    }
    fn read_query(
        windows: &mut Windows,
        files: &mut [Source],
        rows: &[Row],
        order: &[usize],
        query: Query,
    ) {
        for &at in order {
            let row = &rows[at];
            let mut out = vec![0; row.record.payload_len];
            let file = &mut files[row.source];
            windows
                .read(file, &next(rows, at, query), &mut out)
                .unwrap();
            let from = row.payload_offset as usize;
            assert!(
                out == file.file.get_ref()[from..from + out.len()],
                "row {at}"
            );
        }
    }
    fn totals(files: &[Source]) -> (usize, usize) {
        (
            files.iter().map(|f| f.calls).sum(),
            files.iter().map(|f| f.bytes).sum(),
        )
    }

    #[test]
    fn records_next_to_each_other_share_a_read() {
        let count = 3000;
        // One file, and as many files at once as there are windows.
        for sources in [1, WINDOWS] {
            let (mut files, rows) = files(sources, count, 256, 121, |n| n as u64);
            let order = order(&rows, ALL);
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_all(&mut windows, &mut files, &rows, &order);
            let (calls, bytes) = totals(&files);
            assert!(calls * 20 < rows.len(), "{sources}: {calls} calls");
            assert!(bytes < rows.len() * 2 * 377, "{sources}: {bytes} bytes");
        }
    }

    #[test]
    fn a_record_with_no_near_neighbour_is_read_alone() {
        // None within a window, and too few to be worth copying what lies between.
        for gap in [100_000, 20_000] {
            let (mut files, rows) = files(1, 50, 64, gap, |n| n as u64);
            let order = order(&rows, ALL);
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_all(&mut windows, &mut files, &rows, &order);
            assert_eq!(totals(&files), (50, 50 * 64), "{gap}");
        }
    }

    #[test]
    fn large_neighbours_share_a_read_too() {
        // Two fit a window, and nothing but a little framing lies between.
        let (mut files, rows) = files(1, 40, 30_000, 121, |n| n as u64);
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order);
        assert_eq!(totals(&files).0, 20);
    }

    /// A page in the order of time goes to and fro between the runs.
    #[test]
    fn runs_of_several_writers_share_reads_in_the_order_of_the_file() {
        const WRITERS: usize = 8;
        for run in [50, 90, 127, 250] {
            let count = 40 * WRITERS * run;
            let (mut files, rows) = files(1, count, 256, 121, runs(WRITERS, run));
            let order = order(&rows, ALL);
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_all(&mut windows, &mut files, &rows, &order);
            let (calls, bytes) = totals(&files);
            assert!(calls * 100 < count, "{run}: {calls} calls of {count}");
            assert!(bytes < count * 400, "{run}: {bytes} bytes of {count}");
            assert!(files[0].jumps <= 1, "{run}: {} jumps", files[0].jumps);
        }
    }

    /// More ranges are due at once than the buffer holds.
    #[test]
    fn runs_beyond_the_buffer_still_share_reads() {
        const WRITERS: usize = 24;
        let count = 20 * WRITERS * 250;
        let (mut files, rows) = files(1, count, 256, 121, runs(WRITERS, 250));
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order);
        let (calls, bytes) = totals(&files);
        assert!(calls * 20 < count, "{calls} calls of {count}");
        assert!(bytes < count * 2 * 377, "{bytes} bytes of {count}");
    }

    /// Nothing next to a record is due soon, as with the clock of another source.
    /// At the price `pays` puts on a call, windows cost no more than reading each
    /// record alone, but for what it takes to find out and to look again later.
    #[test]
    fn records_out_of_order_cost_no_more_than_reading_each_alone() {
        const FINDING_OUT: u64 = 5 << 20;
        for count in [2000, 20_000, 60_000] {
            let (mut files, rows) = files(1, count, 256, 121, shuffled);
            let order = order(&rows, ALL);
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_all(&mut windows, &mut files, &rows, &order);
            let (calls, bytes) = totals(&files);
            let cost = |calls: usize, bytes: usize| calls as u64 * BYTES_PER_READ + bytes as u64;
            let (all, alone) = (cost(calls, bytes), cost(count, count * 256));
            assert!(
                all <= alone + alone / 50 + FINDING_OUT,
                "{count}: {calls} calls, {bytes} bytes"
            );
        }
    }

    #[test]
    fn order_after_disorder_shares_reads_again() {
        let half = 40_000;
        let time = |n: usize| match n < half {
            true => shuffled(n),
            false => (1 << 50) + n as u64,
        };
        let (mut files, rows) = files(1, 2 * half, 256, 121, time);
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order[..half]);
        let before = totals(&files).0;
        read_all(&mut windows, &mut files, &rows, &order[half..]);
        let calls = totals(&files).0 - before;
        // At most the longest pause is read alone.
        assert!(calls < 2 * MOST_ALONE as usize, "{calls} calls of {half}");
        assert_eq!(windows.way, 0);
    }

    /// Records the query leaves out are no reason to read what lies there.
    #[test]
    fn records_of_other_channels_do_not_count() {
        for (channels, shared) in [(8, true), (40, false)] {
            let (mut files, mut rows) = files(1, 40_000, 256, 121, |n| n as u64);
            for (n, row) in rows.iter_mut().enumerate() {
                row.record.metadata.channel_id = 1 + n as u32 % channels;
            }
            let query = Query {
                channel: Some(2),
                ..ALL
            };
            let order = order(&rows, query);
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_query(&mut windows, &mut files, &rows, &order, query);
            let (calls, bytes) = totals(&files);
            if shared {
                assert!(calls * 10 < order.len(), "{calls} calls");
            } else {
                assert_eq!((calls, bytes), (order.len(), order.len() * 256));
            }
        }
    }

    /// Not in one read, nor in all that one record waits for.
    #[test]
    fn no_record_reads_more_than_is_allowed() {
        for allowance in [256, 1000, 20_000, 300_000] {
            let (mut files, rows) = files(1, 8000, 256, 121, runs(8, 50));
            let mut windows = Windows::new(vec![0; 1 << 20]);
            for at in order(&rows, ALL) {
                let mut out = [0; 256];
                let next = Upcoming {
                    allowance,
                    ..next(&rows, at, ALL)
                };
                let before = totals(&files).1;
                windows.read(&mut files[0], &next, &mut out).unwrap();
                let bytes = totals(&files).1 - before;
                assert!(bytes as u64 <= allowance, "{bytes} of {allowance}");
            }
        }
    }

    /// An empty payload is never read, so it is no reason to read what lies
    /// before it, and a window does not wait for it.
    #[test]
    fn empty_records_do_not_count() {
        let (mut files, mut rows) = files(1, 6000, 256, 121, |n| n as u64);
        for (n, row) in rows.iter_mut().enumerate() {
            if n % 3 > 0 {
                row.record.payload_len = 0;
            }
        }
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order);
        assert_eq!((windows.way, windows.wasted), (0, 0));

        let far = [row(0, 0, 64, 1), row(0, 7064, 0, 2)];
        let before = totals(&files);
        read_all(
            &mut Windows::new(vec![0; 1 << 20]),
            &mut files,
            &far,
            &[0, 1],
        );
        let after = totals(&files);
        assert_eq!((after.0 - before.0, after.1 - before.1), (1, 64));
    }

    /// A window that served one of its two records read the other in vain.
    #[test]
    fn large_records_out_of_order_are_soon_read_alone() {
        let count = 600;
        let (mut files, rows) = files(1, count, 30_000, 121, shuffled);
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order);
        let (_, bytes) = totals(&files);
        assert!(bytes < count * 30_000 * 5 / 4, "{bytes} bytes");
    }

    #[test]
    fn any_order_size_and_buffer_returns_the_bytes_of_the_file() {
        let mut x = 1u64;
        let mut random = |n: usize| {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) as usize % n
        };
        // Down to no buffer at all and windows shorter than a record.
        for buffer in [0, 7, 64, 5000, 100_000, 1 << 20] {
            let (mut files, _) = files(3, 1, 60_000, 0, |_| 0);
            let mut windows = Windows::new(vec![0; buffer]);
            for _ in 0..30 {
                let mut rows: Vec<Row> = (0..200)
                    .map(|_| {
                        let len = [0, 1, 40, 900, 9000][random(5)];
                        let offset = random(60_000 - len + 1) as u64;
                        row(random(3), offset, len, random(100) as u64)
                    })
                    .collect();
                rows.sort_by_key(|r| (r.source, r.payload_offset));
                let order: Vec<usize> = (0..200).map(|_| random(200)).collect();
                read_all(&mut windows, &mut files, &rows, &order);
            }
        }
    }

    #[test]
    fn a_later_unreadable_record_does_not_fail_the_ones_before() {
        let (mut files, rows) = files(1, 100, 256, 121, |n| n as u64);
        files[0].bad = 50 * 377;
        let order = order(&rows, ALL);
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order[..50]);
        let mut out = [0; 256];
        let e = windows.read(&mut files[0], &next(&rows, 50, ALL), &mut out);
        assert_eq!(e.unwrap_err().to_string(), "bad sector");
    }
}
