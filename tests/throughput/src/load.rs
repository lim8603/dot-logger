//! The load: one writer thread per record class, each walking the shared
//! schedule and taking the entries of its own class (open loop: a refused
//! record is counted and dropped, never retried, so generated, accepted and
//! received stay independent counts).

use crate::observe::Hist;
use crate::schedule::{Class, Schedule};
use dot_logger::capture::{CaptureError, Importance};
use dot_logger::logger::{Channel, EncodeError, LogError, Logged, Record, Schema, Writer};
use dot_logger::pool::RawRecordOutcome;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Payload header: sequence number (u64 LE) then the class tag.
pub const HEADER: usize = 9;

/// A small (encoded) record: the header and unspecified filler up to `len`.
pub struct Small {
    pub seq: u64,
    pub tag: u8,
    pub len: usize,
}

impl Record for Small {
    const SCHEMA: Schema = Schema::new(0x5448_5200_0000_0000_0000_0000_0000_0001, 1, "thr-small");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let out = out.get_mut(..self.len).ok_or(EncodeError)?;
        out.get_mut(..8)
            .ok_or(EncodeError)?
            .copy_from_slice(&self.seq.to_le_bytes());
        *out.get_mut(8).ok_or(EncodeError)? = self.tag;
        Ok(self.len)
    }
}

/// Marker type of the raw original channel (its payload is written in place).
pub struct Raw;

impl Record for Raw {
    const SCHEMA: Schema = Schema::new(0x5448_5200_0000_0000_0000_0000_0000_0002, 1, "thr-raw");
    fn encode(&self, _: &mut [u8]) -> Result<usize, EncodeError> {
        Err(EncodeError)
    }
}

/// Refusal reasons the RT path can return, in report order.
pub const REASONS: [&str; 10] = [
    "capacity",
    "completion_capacity",
    "closing",
    "too_large",
    "encode",
    "invalid_input",
    "schema_mismatch",
    "exhausted",
    "unsupported",
    "other",
];

fn log_reason(error: LogError) -> usize {
    match error {
        LogError::Capacity => 0,
        LogError::Closing => 2,
        LogError::TooLarge => 3,
        LogError::Encode => 4,
        LogError::InvalidInput => 5,
        LogError::SchemaMismatch => 6,
        LogError::Exhausted => 7,
        _ => 9,
    }
}

fn capture_reason(error: CaptureError) -> usize {
    match error {
        CaptureError::Capacity => 0,
        CaptureError::CompletionCapacity => 1,
        CaptureError::Closing | CaptureError::DeadlineExceeded => 2,
        CaptureError::TooLarge => 3,
        CaptureError::InvalidInput => 5,
        CaptureError::SchemaMismatch => 6,
        CaptureError::SequenceExhausted | CaptureError::GenerationExhausted => 7,
        CaptureError::Unsupported => 8,
    }
}

/// What one writer thread counted.
#[derive(Clone, Debug, Default)]
pub struct ClassResult {
    /// Records whose due time passed inside the window (attempted once).
    pub generated: u64,
    /// `try_log` / `try_record_raw` returned accepted.
    pub accepted: u64,
    /// Filtered by a channel level or sampling (never expected).
    pub skipped: u64,
    pub refused: [u64; REASONS.len()],
    /// Longest time an attempt ran behind its due time.
    pub late_max_ns: u64,
    /// Sampled cost of the admission call (every 64th attempt).
    pub call: Hist,
    /// Wall clock (Unix ns) when this writer left its loop: the writers' stop.
    pub finished_unix_ns: u64,
    /// CPU time of this writer thread (it ends before the process-wide
    /// thread snapshot, so it is read here).
    pub cpu_ms: u64,
}

impl ClassResult {
    pub fn refused_total(&self) -> u64 {
        self.refused.iter().sum()
    }
}

/// How often the admission call is timed (clock reads cost about as much
/// as a small record's admission, so only a sample).
const SAMPLE_EVERY: u64 = 64;

/// A channel handle, either kind.
#[derive(Clone, Copy)]
pub enum Handle {
    Small(Channel<Small>),
    Raw(Channel<Raw>),
}

/// Counts a writer as finished when it leaves `run_class`, also by panic,
/// so the sampling loop never waits for a writer that is gone.
struct DoneOnDrop<'a>(&'a AtomicUsize);

impl Drop for DoneOnDrop<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}

/// Everything one writer thread needs besides its writer.
pub struct Job<'a> {
    pub schedule: &'a Schedule,
    pub class_index: usize,
    pub class: &'a Class,
    pub handle: Handle,
    pub start: Instant,
    pub window: Duration,
    /// Counts finished writers.
    pub done: &'a AtomicUsize,
}

/// Run one class until the window ends.
pub fn run_class(job: &Job<'_>, mut writer: Writer) -> ClassResult {
    let Job {
        schedule,
        class_index,
        class,
        handle,
        start,
        window,
        done,
    } = *job;
    let _done = DoneOnDrop(done);
    let mut result = ClassResult::default();
    let (mut index, mut seq) = (0u64, 0u64);
    let end = window.as_secs_f64();
    loop {
        while schedule.class_of(index) != class_index {
            index += 1;
        }
        let due_s = schedule.due_s(index);
        if due_s >= end {
            break;
        }
        let due = start + Duration::from_secs_f64(due_s);
        wait_until(due);
        let now = Instant::now();
        let late = now.saturating_duration_since(due).as_nanos();
        result.late_max_ns = result
            .late_max_ns
            .max(u64::try_from(late).unwrap_or(u64::MAX));
        let timed = seq % SAMPLE_EVERY == 0;
        let t0 = timed.then(Instant::now);
        let outcome = admit(&mut writer, handle, class, seq);
        if let Some(t0) = t0 {
            result
                .call
                .add(u64::try_from(t0.elapsed().as_nanos()).unwrap_or(u64::MAX));
        }
        result.generated += 1;
        match outcome {
            Ok(true) => result.accepted += 1,
            Ok(false) => result.skipped += 1,
            Err(reason) => result.refused[reason] += 1,
        }
        seq += 1;
        index += 1;
    }
    result.finished_unix_ns = crate::client::unix_ns();
    result.cpu_ms = crate::observe::own_cpu_ms();
    // Dropping the writer hands its state back to the logger's management side.
    drop(writer);
    result
}

/// One admission attempt: `Ok(true)` accepted, `Ok(false)` skipped,
/// `Err(reason index)` refused.
fn admit(writer: &mut Writer, handle: Handle, class: &Class, seq: u64) -> Result<bool, usize> {
    match handle {
        Handle::Small(channel) => {
            let record = Small {
                seq,
                tag: class.tag,
                len: class.bytes,
            };
            match writer.try_log(channel, &record) {
                Ok(Logged::Accepted(_)) => Ok(true),
                Ok(Logged::Skipped) => Ok(false),
                Err(error) => Err(log_reason(error)),
            }
        }
        Handle::Raw(channel) => {
            let metadata = channel.metadata(writer.now_ns(), 0);
            let mut producer = writer.producer();
            let mut loan = producer
                .try_acquire(class.bytes, Importance::Normal)
                .map_err(capture_reason)?;
            let payload = loan.payload_mut();
            payload[..8].copy_from_slice(&seq.to_le_bytes());
            payload[8] = class.tag;
            match producer.try_record_raw(metadata, loan) {
                Ok(RawRecordOutcome::Accepted(_)) => Ok(true),
                Ok(_) => Ok(false),
                Err(error) => Err(capture_reason(error.reason)),
            }
        }
    }
}

/// Sleep most of the way, spin the last 100 us.
fn wait_until(due: Instant) {
    loop {
        let now = Instant::now();
        if now >= due {
            return;
        }
        let left = due - now;
        if left > Duration::from_micros(200) {
            std::thread::sleep(left - Duration::from_micros(100));
        } else {
            std::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer that panics still counts as finished, so the sampling loop
    /// ends and the run reports the panic instead of waiting forever.
    #[test]
    fn a_panicking_writer_still_counts_as_done() {
        let done = AtomicUsize::new(0);
        let joined = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _guard = DoneOnDrop(&done);
                    panic!("writer failed");
                })
                .join()
        });
        assert!(joined.is_err());
        assert_eq!(done.load(Ordering::Acquire), 1);
    }
}
