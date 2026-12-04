//! Option files (feature `config-file`): the code registers channel types
//! and writers; an option file decides outputs, channel policies, writer
//! quotas and the budget, so swapping the file changes where records go.
//!
//! ```sh
//! cargo run --locked -p dot-logger --features config-file --example config_file
//! cargo run --locked -p dot-logger --features config-file --example config_file -- my.toml
//! ```
//!
//! Without an argument it copies `examples/config/logger.toml` into a new
//! temporary directory, creates the `logs` directory that file names (a file
//! output needs an existing directory), runs there and removes it.
use dot_logger::logger::{EncodeError, Logger, LoggerConfig, Record, Schema};
use std::path::PathBuf;
use std::time::Duration;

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let demo = std::env::args_os().nth(1).is_none().then(|| {
        std::env::temp_dir().join(format!("dot-logger-config-file-{}", std::process::id()))
    });
    let path = match &demo {
        Some(dir) => {
            std::fs::create_dir_all(dir.join("logs"))?;
            let path = dir.join("logger.toml");
            std::fs::write(&path, include_str!("config/logger.toml"))?;
            path
        }
        None => PathBuf::from(std::env::args_os().nth(1).unwrap_or_default()),
    };
    let result = run(&path);
    if let Some(dir) = demo {
        let _ = std::fs::remove_dir_all(dir);
    }
    result
}

fn run(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    // An error names a kind and a line and column, never the file's text.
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
    match logger.shutdown(Duration::from_secs(5))? {
        shutdown if shutdown.is_success() => Ok(()),
        shutdown => Err(format!("records not all synchronized: {shutdown:?}").into()),
    }
}
