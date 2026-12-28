//! Wall-clock time of records from one monotonic reading (TASK-065 S1).

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Readings this close together need no second try.
const NARROW_NS: u64 = 50_000;
/// Rounding of the two clocks, on top of the time between their readings.
const ROUNDING_NS: i64 = 1_000;

/// The wall clock as an offset to a session's monotonic time. A writer reads
/// one clock per record; the logger's host keeps the offset right. After the
/// wall clock was set, or after a suspend, records carry the old time until
/// the next check.
pub(crate) struct WallClock {
    /// Unix nanoseconds at the session's origin. No other value depends on it:
    /// Relaxed suffices.
    offset: AtomicI64,
}

impl WallClock {
    /// Not usable before the first `check`.
    pub(crate) const fn new() -> Self {
        Self {
            offset: AtomicI64::new(i64::MIN),
        }
    }

    /// Unix nanoseconds at session time `mono_ns`; never before 1970, which
    /// storage would reject.
    pub(crate) fn real_ns(&self, mono_ns: u64) -> i64 {
        self.offset
            .load(Ordering::Relaxed)
            .saturating_add_unsigned(mono_ns)
            .max(0)
    }

    /// Compare the offset with the wall clock and correct it, for the session
    /// that began at `origin`. Three clock readings, more only when the thread
    /// lost its CPU between them.
    pub(crate) fn check(&self, origin: Instant) {
        self.check_with(
            || u64::try_from(origin.elapsed().as_nanos()).unwrap_or(u64::MAX),
            || {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
            },
        );
    }

    fn check_with(&self, mut mono: impl FnMut() -> u64, mut real: impl FnMut() -> i64) {
        // The wall clock was read between two monotonic readings, so the true
        // offset lies between these two bounds.
        let mut measure = || {
            let before = mono();
            let real = real();
            let after = mono();
            (
                after.saturating_sub(before),
                real.saturating_sub_unsigned(after),
                real.saturating_sub_unsigned(before),
            )
        };
        let mut best = measure();
        for _ in 0..2 {
            if best.0 <= NARROW_NS {
                break;
            }
            best = best.min(measure());
        }
        let (_, low, high) = best;
        // An offset the readings do not contradict stays. Each new measurement
        // is off by a little, and records would then step back in time.
        let offset = self.offset.load(Ordering::Relaxed);
        if offset < low.saturating_sub(ROUNDING_NS) || offset > high.saturating_add(ROUNDING_NS) {
            let middle = low.saturating_add(high.saturating_sub(low) / 2);
            self.offset.store(middle, Ordering::Relaxed);
        }
    }

    #[cfg(test)]
    pub(crate) fn shift(&self, by_ns: i64) {
        self.offset.fetch_add(by_ns, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const START: i64 = 1_798_000_000_000_000_000;
    const MS: u64 = 1_000_000;

    /// Two clocks that advance together; every reading takes `gaps` in turn.
    struct Clocks {
        mono: Cell<u64>,
        ahead: Cell<i64>,
        gaps: Vec<u64>,
        reads: Cell<usize>,
    }
    impl Clocks {
        fn new(gaps: &[u64]) -> Self {
            Self {
                mono: Cell::new(0),
                ahead: Cell::new(START),
                gaps: gaps.to_vec(),
                reads: Cell::new(0),
            }
        }
        fn read(&self) -> u64 {
            let n = self.reads.replace(self.reads.get() + 1);
            self.mono
                .set(self.mono.get() + self.gaps[n % self.gaps.len()]);
            self.mono.get()
        }
        fn real(&self) -> i64 {
            self.ahead.get() + self.mono.get() as i64
        }
        fn check(&self, clock: &WallClock) {
            clock.check_with(
                || self.read(),
                || {
                    let mono = self.read();
                    self.ahead.get() + mono as i64
                },
            );
        }
        /// How far a record made now is off.
        fn error(&self, clock: &WallClock) -> i64 {
            clock.real_ns(self.mono.get()) - self.real()
        }
        fn anchored(gaps: &[u64]) -> (Self, WallClock) {
            let clocks = Self::new(gaps);
            let clock = WallClock::new();
            clocks.check(&clock);
            (clocks, clock)
        }
    }

    #[test]
    fn the_offset_stays_while_both_clocks_advance_together() {
        // Uneven readings, some with the thread off its CPU in between.
        let (clocks, clock) = Clocks::anchored(&[20, 45, 30, 90, 25, 20, 3 * MS, 60, 70 * MS, 35]);
        assert!(clocks.error(&clock).abs() <= NARROW_NS as i64);
        let first = clock.offset.load(Ordering::Relaxed);
        for _ in 0..1000 {
            clocks.mono.set(clocks.mono.get() + 100 * MS);
            clocks.check(&clock);
            assert_eq!(clock.offset.load(Ordering::Relaxed), first);
        }
    }

    #[test]
    fn a_wall_clock_that_runs_faster_or_slower_is_followed() {
        // 500 ppm, the fastest usual correction: 50 us in 100 ms.
        for drift in [50_000, -50_000] {
            let (clocks, clock) = Clocks::anchored(&[30]);
            for _ in 0..1000 {
                clocks.mono.set(clocks.mono.get() + 100 * MS);
                clocks.ahead.set(clocks.ahead.get() + drift);
                assert!(clocks.error(&clock).abs() <= 52_000);
                clocks.check(&clock);
                assert!(clocks.error(&clock).abs() <= 2_000);
            }
        }
    }

    #[test]
    fn a_set_wall_clock_and_a_suspend_last_until_the_next_check() {
        const HOUR: i64 = 3_600_000_000_000;
        // Set forward or back, or suspended: monotonic time stood still.
        for jump in [HOUR, -HOUR, 5_000] {
            let (clocks, clock) = Clocks::anchored(&[30]);
            clocks.ahead.set(clocks.ahead.get() + jump);
            assert!((clocks.error(&clock) + jump).abs() <= 1_000);
            clocks.check(&clock);
            assert!(clocks.error(&clock).abs() <= 1_000, "{jump}");
        }
    }

    #[test]
    fn a_check_that_lost_its_cpu_reads_again_and_takes_the_closest() {
        // Wall clock set meanwhile, so that the check must store something.
        for (gaps, reads, off) in [
            (&[9 * MS, 9 * MS, 9 * MS, 10, 10, 10][..], 6, 10),
            (
                &[9 * MS, 9 * MS, 9 * MS, MS, MS, MS, 5 * MS, 5 * MS, 5 * MS][..],
                9,
                MS as i64,
            ),
        ] {
            let (clocks, clock) = Clocks::anchored(&[30]);
            clocks.ahead.set(clocks.ahead.get() + 1_000_000_000);
            let slow = Clocks {
                mono: Cell::new(clocks.mono.get()),
                ahead: Cell::new(clocks.ahead.get()),
                gaps: gaps.to_vec(),
                reads: Cell::new(0),
            };
            slow.check(&clock);
            assert_eq!(slow.reads.get(), reads);
            assert!(slow.error(&clock).abs() <= off, "{}", slow.error(&clock));
        }
    }

    #[test]
    fn times_before_1970_are_zero() {
        let clock = WallClock {
            offset: AtomicI64::new(-5),
        };
        assert_eq!((clock.real_ns(3), clock.real_ns(7)), (0, 2));
    }
}
