//! Command line of one measurement run (MS-013 section 8.2 H6 profile defaults).

use std::path::PathBuf;

/// Which outputs the logger has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// File output only.
    File,
    /// File output plus the network output, every channel observed.
    FileNet,
    /// Network output only.
    Net,
    /// File output plus the legacy `remote()` tap (the EV-143 baseline).
    Tap,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::File => "file",
            Mode::FileNet => "file-net",
            Mode::Net => "net",
            Mode::Tap => "tap",
        }
    }
    pub fn has_file(self) -> bool {
        self != Mode::Net
    }
    /// A subscriber receives records (new network output or legacy tap).
    pub fn has_subscriber(self) -> bool {
        self != Mode::File
    }
    /// The new network output (with `Health::network`) rather than the tap.
    pub fn has_network_output(self) -> bool {
        matches!(self, Mode::FileNet | Mode::Net)
    }
}

/// Load shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Profile {
    /// Two writers: 256 B control records and 64 KiB raw frames, 5,000 : 10
    /// per second times `k`.
    H6,
    /// One writer, records of this size, `--rate` per second.
    Size(usize),
}

/// Everything one run needs.
#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub profile: Profile,
    pub k: f64,
    pub rate: f64,
    pub seconds: u64,
    pub seed: u64,
    pub dir: Option<PathBuf>,
    pub subscribers: usize,
    pub ack_window: Option<usize>,
    pub window_mib: Option<u64>,
    pub ring_mib: u64,
    pub shutdown_s: u64,
    pub worker_cpus: Vec<usize>,
    pub slope_tolerance: f64,
    pub slope_sigma: f64,
    pub markers: bool,
    /// `Budget::idle_wait` in microseconds (None: the product default, 1 ms).
    pub idle_wait_us: Option<u64>,
    /// `Budget::batching` wait of a file target in milliseconds (None: default).
    pub batch_wait_ms: Option<u64>,
    /// Raw slots of the 64 KiB writer.
    pub raw_slots: usize,
    /// Record queue depth of the raw writer (`WriterQuota::small` slots).
    pub raw_queue: usize,
    /// Worker threads of the subscriber's runtime (1: current-thread).
    pub client_threads: usize,
}

pub const USAGE: &str = "\
usage: dot-logger-throughput --mode file|file-net|net|tap [flags]
  --profile h6|size:<bytes>   h6 (default): 256 B control + 64 KiB raw at 5000:10 per s x k
  --k <factor>                h6 load factor (default 1)
  --rate <records/s>          size:<bytes> profile rate (default 1000)
  --seconds <n>               measured window (default 60)
  --seed <n>                  schedule seed (default 1)
  --dir <path>                file output parent; tmpfs or the /data/db device only
  --ring-mib <n>              file retention ring (default 2048)
  --subscribers <n>           subscriber processes (default 1 where one is meaningful)
  --ack-window <n>            client ReceiverConfig.records (default min(128, window / record size))
  --window-mib <n>            server subscription_bytes per subscription (1..=64; default: derived, at most 8 MiB)
  --shutdown-s <n>            shutdown deadline (default 30)
  --worker-cpus a,b,c         Budget::worker_cpus (Optional)
  --slope-tolerance <r/s>     queue slope allowed above 0 (default 0)
  --slope-sigma <n>           a queue grows when slope > tolerance + n x stderr; 0 = strict rule (default 3)
  --idle-wait-us <n>          Budget::idle_wait in microseconds (default: product default, 1000)
  --batch-wait-ms <n>         Budget::batching wait of the file target in ms (default: product default, 10)
  --raw-slots <n>             raw slots of the raw writer (default 64)
  --client-threads <n>        subscriber runtime: 1 = current-thread (default), n > 1 = n workers
  --raw-queue <n>             WriterQuota::small slots of the raw writer; raw records do not use them (default 4)
  --markers on|off            ask for End event and epoch markers where offered (default on)
prints one JSON line; exit 0 when the run completed (lossless or not), 2 when it could not run";

pub fn parse(args: &[String]) -> Result<Config, String> {
    let mut mode = None;
    let mut cfg = Config {
        mode: Mode::File,
        profile: Profile::H6,
        k: 1.0,
        rate: 1000.0,
        seconds: 60,
        seed: 1,
        dir: None,
        subscribers: 1,
        ack_window: None,
        window_mib: None,
        ring_mib: 2048,
        shutdown_s: 30,
        worker_cpus: Vec::new(),
        slope_tolerance: 0.0,
        slope_sigma: 3.0,
        markers: true,
        idle_wait_us: None,
        batch_wait_ms: None,
        raw_slots: 64,
        raw_queue: 4,
        client_threads: 1,
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match flag.as_str() {
            "--mode" => {
                mode = Some(match value("--mode")?.as_str() {
                    "file" => Mode::File,
                    "file-net" => Mode::FileNet,
                    "net" => Mode::Net,
                    "tap" => Mode::Tap,
                    other => return Err(format!("unknown mode {other:?}")),
                })
            }
            "--profile" => {
                let v = value("--profile")?;
                cfg.profile = if v == "h6" {
                    Profile::H6
                } else if let Some(bytes) = v.strip_prefix("size:") {
                    let bytes: usize = bytes.parse().map_err(|_| format!("bad size in {v:?}"))?;
                    if !(9..=16 << 20).contains(&bytes) {
                        return Err("size must be 9 B (the header) to 16 MiB".into());
                    }
                    Profile::Size(bytes)
                } else {
                    return Err(format!("unknown profile {v:?}"));
                }
            }
            "--k" => cfg.k = number(&value("--k")?)?,
            "--rate" => cfg.rate = number(&value("--rate")?)?,
            "--seconds" => cfg.seconds = integer(&value("--seconds")?)?,
            "--seed" => cfg.seed = integer(&value("--seed")?)?,
            "--dir" => cfg.dir = Some(PathBuf::from(value("--dir")?)),
            "--ring-mib" => cfg.ring_mib = integer(&value("--ring-mib")?)?,
            "--subscribers" => cfg.subscribers = count(&value("--subscribers")?)?,
            "--ack-window" => cfg.ack_window = Some(count(&value("--ack-window")?)?),
            "--window-mib" => cfg.window_mib = Some(integer(&value("--window-mib")?)?),
            "--shutdown-s" => cfg.shutdown_s = integer(&value("--shutdown-s")?)?,
            "--worker-cpus" => {
                cfg.worker_cpus = value("--worker-cpus")?
                    .split(',')
                    .map(|c| c.parse::<usize>().map_err(|_| format!("bad cpu {c:?}")))
                    .collect::<Result<_, _>>()?
            }
            "--slope-tolerance" => cfg.slope_tolerance = number(&value("--slope-tolerance")?)?,
            "--slope-sigma" => cfg.slope_sigma = number(&value("--slope-sigma")?)?,
            "--markers" => {
                cfg.markers = match value("--markers")?.as_str() {
                    "on" => true,
                    "off" => false,
                    other => return Err(format!("--markers is on or off, not {other:?}")),
                }
            }
            "--idle-wait-us" => cfg.idle_wait_us = Some(integer(&value("--idle-wait-us")?)?),
            "--batch-wait-ms" => cfg.batch_wait_ms = Some(integer(&value("--batch-wait-ms")?)?),
            "--raw-slots" => cfg.raw_slots = count(&value("--raw-slots")?)?,
            "--client-threads" => cfg.client_threads = count(&value("--client-threads")?)?,
            "--raw-queue" => cfg.raw_queue = count(&value("--raw-queue")?)?,
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("unknown flag {other:?}\n{USAGE}")),
        }
    }
    cfg.mode = mode.ok_or_else(|| format!("--mode is required\n{USAGE}"))?;
    if cfg.seconds == 0 || cfg.k <= 0.0 || cfg.rate <= 0.0 || cfg.ring_mib < 16 {
        return Err("--seconds, --k, --rate must be > 0 and --ring-mib >= 16".into());
    }
    if cfg.raw_slots == 0
        || cfg.raw_queue == 0
        || cfg.client_threads == 0
        || cfg.batch_wait_ms.is_some() && !cfg.mode.has_file()
    {
        return Err(
            "--raw-slots, --raw-queue and --client-threads must be > 0 and --batch-wait-ms needs a file output"
                .into(),
        );
    }
    if cfg.ack_window == Some(0) || cfg.slope_sigma < 0.0 || cfg.slope_tolerance < 0.0 {
        return Err("--ack-window must be > 0 and --slope-sigma, --slope-tolerance >= 0".into());
    }
    if let Some(m) = cfg.window_mib {
        if !cfg.mode.has_subscriber() || !(1..=64).contains(&m) {
            return Err("--window-mib must be 1..=64 and needs a mode with a subscriber".into());
        }
    }
    if cfg.mode.has_file() && cfg.dir.is_none() {
        return Err("--dir is required for a mode with a file output".into());
    }
    if !cfg.mode.has_subscriber() {
        cfg.subscribers = 0;
    } else if cfg.subscribers == 0 || cfg.subscribers > 4 {
        return Err("--subscribers must be 1..=4 for this mode".into());
    }
    Ok(cfg)
}

fn number(text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("bad number {text:?}"))
}

/// A count that must fit this machine's `usize`.
fn count(text: &str) -> Result<usize, String> {
    usize::try_from(integer(text)?).map_err(|_| format!("{text:?} is too large"))
}

fn integer(text: &str) -> Result<u64, String> {
    text.parse::<u64>()
        .map_err(|_| format!("bad integer {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Config, String> {
        parse(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn file_modes_need_a_dir_and_net_does_not() {
        assert!(p(&["--mode", "file"]).is_err());
        assert!(p(&["--mode", "net"]).is_ok());
        let cfg = p(&["--mode", "file", "--dir", "/dev/shm"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cfg.subscribers, 0);
    }

    #[test]
    fn budget_knobs_parse_and_keep_their_defaults() {
        let cfg = p(&["--mode", "net"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (cfg.idle_wait_us, cfg.batch_wait_ms, cfg.raw_slots),
            (None, None, 64)
        );
        let cfg = p(&[
            "--mode",
            "net",
            "--idle-wait-us",
            "100",
            "--raw-slots",
            "256",
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((cfg.idle_wait_us, cfg.raw_slots), (Some(100), 256));
        assert!(p(&["--mode", "net", "--batch-wait-ms", "1"]).is_err());
        assert!(p(&["--mode", "net", "--raw-slots", "0"]).is_err());
        assert_eq!(
            p(&["--mode", "net"])
                .unwrap_or_else(|e| panic!("{e}"))
                .raw_queue,
            4
        );
        let cfg = p(&["--mode", "net", "--raw-queue", "16"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cfg.raw_queue, 16);
        assert!(p(&["--mode", "net", "--raw-queue", "0"]).is_err());
        assert_eq!(
            p(&["--mode", "net"])
                .unwrap_or_else(|e| panic!("{e}"))
                .client_threads,
            1
        );
        assert!(p(&["--mode", "net", "--client-threads", "0"]).is_err());
    }

    #[test]
    fn size_profile_parses() {
        let cfg = p(&["--mode", "net", "--profile", "size:4096", "--rate", "500"])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cfg.profile, Profile::Size(4096));
        assert!(p(&["--mode", "net", "--profile", "size:4"]).is_err());
    }

    #[test]
    fn window_mib_needs_a_subscriber() {
        let cfg = p(&["--mode", "net", "--window-mib", "8"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cfg.window_mib, Some(8));
        assert!(p(&["--mode", "file", "--dir", "/dev/shm", "--window-mib", "8"]).is_err());
        assert!(p(&["--mode", "net", "--window-mib", "0"]).is_err());
        assert!(p(&["--mode", "net", "--window-mib", "65"]).is_err());
    }
}
