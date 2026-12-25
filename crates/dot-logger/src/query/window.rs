//! Reads several inline payloads with one system call. The upcoming records of
//! a page or replay are known, so a window covers only ranges that hold enough
//! of them; anything else is read on its own, as large as it is.
use super::Row;
use std::io::{Read, Seek, SeekFrom};

/// Windows kept at once: records of several files or producers interleave in time.
const WINDOWS: usize = 8;
/// Largest range one window covers.
const WINDOW_BYTES: usize = 64 * 1024;
/// How many following records a window may be chosen for.
const LOOK_AHEAD: usize = 256;
/// Bytes worth copying to save one read call.
const BYTES_PER_READ: u64 = 8 * 1024;

#[derive(Clone, Copy, Default)]
struct Window {
    source: usize,
    start: u64,
    length: usize,
    // Records this window was read for, and how many it has served.
    expected: usize,
    served: usize,
    used: u64,
}

pub(super) struct Windows {
    buffer: Vec<u8>,
    windows: [Window; WINDOWS],
    size: usize,
    ahead: usize,
    clock: u64,
}

impl Windows {
    /// Takes over the scan buffer, which the reservation already counts.
    pub(super) fn new(mut buffer: Vec<u8>) -> Self {
        let size = (buffer.len() / WINDOWS).min(WINDOW_BYTES);
        buffer.truncate(size * WINDOWS);
        buffer.shrink_to_fit();
        Self {
            buffer,
            windows: [Window::default(); WINDOWS],
            size,
            ahead: LOOK_AHEAD,
            clock: 0,
        }
    }

    /// Read the payload of `order[at]` into `out`.
    pub(super) fn read<R: Read + Seek>(
        &mut self,
        reader: &mut R,
        rows: &[Row],
        order: &[usize],
        at: usize,
        out: &mut [u8],
    ) -> std::io::Result<()> {
        let row = &rows[order[at]];
        let (source, offset) = (row.source, row.payload_offset);
        self.clock += 1;
        for (i, w) in self.windows.iter_mut().enumerate() {
            let end = w.start + w.length as u64;
            if w.source == source && offset >= w.start && offset + out.len() as u64 <= end {
                w.served += 1;
                w.used = self.clock;
                let base = i * self.size + (offset - w.start) as usize;
                out.copy_from_slice(&self.buffer[base..base + out.len()]);
                return Ok(());
            }
        }
        if let Some((start, end, expected)) = self.choose(rows, order, at) {
            let slot = (0..WINDOWS)
                .min_by_key(|i| self.windows[*i].used)
                .unwrap_or(0);
            let old = self.windows[slot];
            // Windows replaced before use mean more ranges interleave than fit.
            if old.served * 2 < old.expected {
                self.ahead = (self.ahead / 2).max(2);
            } else {
                self.ahead = (self.ahead * 2).min(LOOK_AHEAD);
            }
            let length = (end - start) as usize;
            let base = slot * self.size;
            self.windows[slot] = Window::default();
            let bytes = &mut self.buffer[base..base + length];
            if reader.seek(SeekFrom::Start(start)).is_ok() && reader.read_exact(bytes).is_ok() {
                let from = (offset - start) as usize;
                out.copy_from_slice(&bytes[from..from + out.len()]);
                self.windows[slot] = Window {
                    source,
                    start,
                    length,
                    expected,
                    served: 1,
                    used: self.clock,
                };
                return Ok(());
            }
            // An error beyond this record must not fail it: read it alone.
        }
        reader.seek(SeekFrom::Start(offset))?;
        reader.read_exact(out)
    }

    /// The range around `order[at]` that holds the most of the next records.
    fn choose(&self, rows: &[Row], order: &[usize], at: usize) -> Option<(u64, u64, usize)> {
        let first = &rows[order[at]];
        let end = |r: &Row| r.payload_offset + r.record.payload_len as u64;
        let (mut lo, mut hi, mut count) = (first.payload_offset, end(first), 1);
        for &next in order[at + 1..].iter().take(self.ahead) {
            let row = &rows[next];
            if row.source != first.source {
                continue;
            }
            let (l, h) = (lo.min(row.payload_offset), hi.max(end(row)));
            if h - l <= self.size as u64 {
                (lo, hi, count) = (l, h, count + 1);
            }
        }
        (count > 1 && hi - lo <= (count as u64 - 1) * BYTES_PER_READ).then_some((lo, hi, count))
    }
}

// Safe code over megabytes of file bytes: nothing for Miri to find, and slow.
#[cfg(all(test, not(miri)))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::capture::{CaptureReceipt, CapturedRecord, Level, RecordMetadata};
    use std::io::Cursor;

    /// Counts calls and bytes; reading any byte from `bad` on fails.
    struct Source {
        file: Cursor<Vec<u8>>,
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
            let n = self.file.read(out)?;
            self.bytes += n;
            Ok(n)
        }
    }
    impl Seek for Source {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.file.seek(to)
        }
    }
    fn row(source: usize, payload_offset: u64, payload_len: usize) -> Row {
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
                    mono_ns: 0,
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
    /// `count` records of `len` bytes per source, `gap` bytes apart.
    fn files(sources: usize, count: usize, len: usize, gap: usize) -> (Vec<Source>, Vec<Row>) {
        let step = len + gap;
        let files = (0..sources).map(|s| Source {
            file: Cursor::new(
                (0..count * step)
                    .map(|i| (i * 7 + i / 251 + s) as u8)
                    .collect(),
            ),
            calls: 0,
            bytes: 0,
            bad: u64::MAX,
        });
        let rows =
            (0..count).flat_map(|i| (0..sources).map(move |s| row(s, (i * step) as u64, len)));
        (files.collect(), rows.collect())
    }
    /// Read every row in `order` and compare it with the file.
    fn read_all(windows: &mut Windows, files: &mut [Source], rows: &[Row], order: &[usize]) {
        read_first(order.len(), windows, files, rows, order);
    }
    fn read_first(
        count: usize,
        windows: &mut Windows,
        files: &mut [Source],
        rows: &[Row],
        order: &[usize],
    ) {
        for at in 0..count {
            let row = &rows[order[at]];
            let mut out = vec![0; row.record.payload_len];
            let file = &mut files[row.source];
            windows.read(file, rows, order, at, &mut out).unwrap();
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
            let (mut files, rows) = files(sources, count, 256, 121);
            let order: Vec<usize> = (0..rows.len()).collect();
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
            let (mut files, rows) = files(1, 50, 64, gap);
            let order: Vec<usize> = (0..rows.len()).collect();
            let mut windows = Windows::new(vec![0; 1 << 20]);
            read_all(&mut windows, &mut files, &rows, &order);
            assert_eq!(totals(&files), (50, 50 * 64), "{gap}");
        }
    }

    /// More interleaved ranges than windows: most windows would be replaced
    /// before use, so the choice looks less far ahead instead of rereading.
    #[test]
    fn more_ranges_than_windows_do_not_multiply_the_bytes_read() {
        let count = 400;
        let (mut files, rows) = files(5 * WINDOWS, count, 256, 121);
        let order: Vec<usize> = (0..rows.len()).collect();
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_all(&mut windows, &mut files, &rows, &order);
        let (calls, bytes) = totals(&files);
        assert!(calls <= rows.len(), "{calls} calls");
        assert!(bytes < rows.len() * 256 * 4, "{bytes} bytes");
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
            let (mut files, _) = files(3, 1, 60_000, 0);
            let mut windows = Windows::new(vec![0; buffer]);
            for _ in 0..30 {
                let rows: Vec<Row> = (0..200)
                    .map(|_| {
                        let len = [0, 1, 40, 900, 9000][random(5)];
                        row(random(3), random(60_000 - len + 1) as u64, len)
                    })
                    .collect();
                let order: Vec<usize> = (0..200).map(|_| random(200)).collect();
                read_all(&mut windows, &mut files, &rows, &order);
            }
        }
    }

    #[test]
    fn a_later_unreadable_record_does_not_fail_the_ones_before() {
        let (mut files, rows) = files(1, 100, 256, 121);
        files[0].bad = 50 * 377;
        let order: Vec<usize> = (0..rows.len()).collect();
        let mut windows = Windows::new(vec![0; 1 << 20]);
        read_first(50, &mut windows, &mut files, &rows, &order);
        let mut out = [0; 256];
        let e = windows.read(&mut files[0], &rows, &order, 50, &mut out);
        assert_eq!(e.unwrap_err().to_string(), "bad sector");
    }
}
