//! The one input generator (REV-084 RV-274): a stateless function of
//! `(seed, global index)` that names the class of every generated record and
//! its due time, so the merged order of all channels is decided in one place
//! and identical for a given seed. Each writer thread walks the same index
//! space and takes the entries of its own class; nothing crosses threads.

use crate::args::{Config, Profile};

/// One record class: a channel, its size and nominal rate.
#[derive(Clone, Debug)]
pub struct Class {
    pub name: &'static str,
    /// Tag byte at payload offset 8.
    pub tag: u8,
    pub bytes: usize,
    /// Zero-copy original (raw pool) instead of an encoded small record.
    pub raw: bool,
    pub per_s: f64,
}

/// Records per H6 block: 5,000 control records and 10 frames.
const BLOCK: u64 = 5010;
const FRAMES: u64 = 10;
const SUB: u64 = BLOCK / FRAMES;
/// Largest record the small pool carries; bigger ones are raw originals.
pub const SMALL_MAX: usize = 4096;

/// The classes and the index-to-class function of one profile.
#[derive(Clone, Debug)]
pub struct Schedule {
    pub classes: Vec<Class>,
    seed: u64,
    /// Global records per second (all classes).
    pub rate: f64,
    /// Raw slots and record queue depth of the raw writer's quota.
    pub raw_slots: usize,
    pub raw_queue: usize,
}

impl Schedule {
    pub fn new(cfg: &Config) -> Self {
        match cfg.profile {
            Profile::H6 => Self {
                classes: vec![
                    Class {
                        name: "ctl",
                        tag: 0,
                        bytes: 256,
                        raw: false,
                        per_s: 5000.0 * cfg.k,
                    },
                    Class {
                        name: "frame",
                        tag: 1,
                        bytes: 64 * 1024,
                        raw: true,
                        per_s: 10.0 * cfg.k,
                    },
                ],
                seed: cfg.seed,
                rate: BLOCK as f64 * cfg.k,
                raw_slots: cfg.raw_slots,
                raw_queue: cfg.raw_queue,
            },
            Profile::Size(bytes) => Self {
                classes: vec![Class {
                    name: "rec",
                    tag: 0,
                    bytes,
                    raw: bytes > SMALL_MAX,
                    per_s: cfg.rate,
                }],
                seed: cfg.seed,
                rate: cfg.rate,
                raw_slots: cfg.raw_slots,
                raw_queue: cfg.raw_queue,
            },
        }
    }

    /// Class of global record `index`. H6: exactly 10 frames in every block
    /// of 5,010, each at a seeded offset inside its own 501-record sub-block.
    pub fn class_of(&self, index: u64) -> usize {
        if self.classes.len() == 1 {
            return 0;
        }
        let (block, rest) = (index / BLOCK, index % BLOCK);
        let (sub, offset) = (rest / SUB, rest % SUB);
        usize::from(offset == mix(self.seed, block * FRAMES + sub) % SUB)
    }

    /// Seconds after the window start at which global record `index` is due.
    pub fn due_s(&self, index: u64) -> f64 {
        index as f64 / self.rate
    }

    /// Records of each class due within `seconds`.
    #[cfg(test)]
    pub fn counts(&self, seconds: f64) -> Vec<u64> {
        let total = (seconds * self.rate).ceil() as u64;
        let mut counts = vec![0; self.classes.len()];
        for i in 0..total {
            counts[self.class_of(i)] += 1;
        }
        counts
    }

    /// Total payload bytes per second at the nominal rates.
    pub fn bytes_per_s(&self) -> f64 {
        self.classes.iter().map(|c| c.per_s * c.bytes as f64).sum()
    }
}

/// SplitMix64 finalizer over `seed` and `x`.
fn mix(seed: u64, x: u64) -> u64 {
    let mut z = seed
        .wrapping_add(x.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::args::{Mode, Profile};

    fn cfg(profile: Profile, k: f64, seed: u64) -> Config {
        Config {
            mode: Mode::Net,
            profile,
            k,
            rate: 100.0,
            seconds: 60,
            seed,
            dir: None,
            subscribers: 1,
            ack_window: None,
            window_mib: None,
            ring_mib: 2048,
            shutdown_s: 30,
            worker_cpus: vec![],
            slope_tolerance: 0.0,
            slope_sigma: 3.0,
            markers: true,
            idle_wait_us: None,
            batch_wait_ms: None,
            raw_slots: 64,
            raw_queue: 4,
            client_threads: 1,
        }
    }

    #[test]
    fn h6_blocks_hold_exactly_ten_frames_and_are_seed_deterministic() {
        let a = Schedule::new(&cfg(Profile::H6, 1.0, 7));
        let b = Schedule::new(&cfg(Profile::H6, 1.0, 7));
        let c = Schedule::new(&cfg(Profile::H6, 1.0, 8));
        let mut differs = false;
        for block in 0..20 {
            let frames: usize = (block * BLOCK..(block + 1) * BLOCK)
                .map(|i| a.class_of(i))
                .sum();
            assert_eq!(frames, 10, "block {block}");
            differs |= (block * BLOCK..(block + 1) * BLOCK).any(|i| a.class_of(i) != c.class_of(i));
        }
        assert!((0..BLOCK * 3).all(|i| a.class_of(i) == b.class_of(i)));
        assert!(differs, "another seed must reorder the frames");
    }

    #[test]
    fn counts_follow_the_soak_ratio() {
        let s = Schedule::new(&cfg(Profile::H6, 2.0, 1));
        assert_eq!(s.counts(3.0), vec![30_000, 60]);
        let one = Schedule::new(&cfg(Profile::Size(64), 1.0, 1));
        assert_eq!(one.counts(2.0), vec![200]);
    }
}
