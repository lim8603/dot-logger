//! Option files (feature `config-file`): the code registers channel types
//! and writers; an option file decides outputs, channel policies, writer
//! quotas and the budget, so swapping the file changes where records go.
//!
//! ```sh
//! cargo run --locked -p dot-logger --features config-file --example config_file
//! cargo run --locked -p dot-logger --features config-file --example config_file -- my.toml
//! ```
//!
//! Without an argument it writes `examples/config/logger.toml` into a new
//! temporary directory of its own, creates the `logs` directory that file
//! names (a file output needs an existing directory), runs there and removes
//! that directory — unless the logger may still be using it.
use dot_logger::logger::{EncodeError, Logger, LoggerConfig, Record, Schema, Shutdown};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Pose {
    x: f32,
    y: f32,
}
impl Record for Pose {
    const SCHEMA: Schema = Schema::new(0x504f_5345, 1, "le-f32x2");
    fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let out = out.get_mut(..8).ok_or(EncodeError)?;
        out[..4].copy_from_slice(&self.x.to_le_bytes());
        out[4..].copy_from_slice(&self.y.to_le_bytes());
        Ok(8)
    }
}

/// A directory this example created; removed on drop unless `keep`.
struct Demo {
    dir: PathBuf,
    keep: bool,
}

impl Demo {
    /// A new directory: `create_dir` fails if anything is already there, so
    /// an existing path is never reused (or later removed).
    fn new() -> std::io::Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        for attempt in 0..100 {
            let name = format!(
                "dot-logger-config-file-{}-{nanos}-{attempt}",
                std::process::id()
            );
            let dir = std::env::temp_dir().join(name);
            match std::fs::create_dir(&dir) {
                Ok(()) => return Ok(Self { dir, keep: false }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        if self.keep {
            eprintln!("left {} (the logger may still use it)", self.dir.display());
        } else if let Err(e) = std::fs::remove_dir_all(&self.dir) {
            eprintln!("could not remove {}: {e}", self.dir.display());
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(path) = std::env::args_os().nth(1) {
        return run(Path::new(&path), &mut false);
    }
    // Dropped on every return below, so a failed step removes what it made.
    let mut demo = Demo::new()?;
    std::fs::create_dir(demo.dir.join("logs"))?;
    let path = demo.dir.join("logger.toml");
    std::fs::write(&path, include_str!("config/logger.toml"))?;
    run(&path, &mut demo.keep)
}

/// `in_use` is set when the logger did not finish with its directories.
fn run(path: &Path, in_use: &mut bool) -> Result<(), Box<dyn std::error::Error>> {
    // An error names a kind and, when known, a line and column — never the
    // file's text. The path is added here by the application.
    let config =
        LoggerConfig::from_toml_path(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let logger = Logger::builder()
        .channel::<Pose>("robot/pose")
        .writer("control")
        .config(config)
        .start()?;
    println!("file outputs: {:?}", logger.directories());
    let pose = logger.channel::<Pose>("robot/pose")?;
    let mut writer = logger.take_writer("control")?;
    for x in (0..1000).map(|i| i as f32) {
        // Never waits or allocates; a full queue is a counted rejection.
        let _ = writer.try_log(pose, &Pose { x, y: 0.0 });
    }
    drop(writer);
    // Past the deadline the worker keeps draining: wait for it before the
    // directory may go, and keep the directory if it never finishes.
    *in_use = true;
    let mut shutdown = logger.shutdown(Duration::from_secs(5))?;
    if let Shutdown::Incomplete { pending, .. } = shutdown {
        shutdown = pending.wait(Duration::from_secs(30))?;
    }
    *in_use = matches!(shutdown, Shutdown::Incomplete { .. });
    match shutdown {
        shutdown if shutdown.is_success() => Ok(()),
        shutdown => Err(format!("records not all synchronized: {shutdown:?}").into()),
    }
}
