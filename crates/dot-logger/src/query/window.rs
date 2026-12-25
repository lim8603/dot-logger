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
            if w.source == source && offset >= w.start {
                let from = (offset - w.start) as usize;
                if from + out.len() <= w.length {
                    w.served += 1;
                    w.used = self.clock;
                    let base = i * self.size + from;
                    out.copy_from_slice(&self.buffer[base..base + out.len()]);
                    return Ok(());
                }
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
