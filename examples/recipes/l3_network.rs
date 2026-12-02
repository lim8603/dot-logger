//! L3 recipe: L1 without files. Records go only to subscribers of a
//! loopback gRPC server (`dot-logger tail`); nothing is written to disk.
use dot_logger::adapters::remote::ServerConfig;
use dot_logger::logger::{EncodeError, Logger, NetworkOutput, Preset, Record, Schema, Shutdown};
use std::time::Duration;

/// Your message type and its encoding (not counted as integration code).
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
    let server = ServerConfig {
        enabled: true,
        ..ServerConfig::default()
    }; // loopback, anonymous read
    let logger = Logger::builder()
        .preset(Preset::control(1000)) // 1 kHz control loop: fills memory and drop limits
        .network_output("live", NetworkOutput::new(server)) // no file output: memory only
        .channel::<Pose>("robot/pose")
        .writer("control")
        .start()?;
    println!("http://{}", logger.remote_addr().ok_or("no listener")?);
    let pose = logger.channel::<Pose>("robot/pose")?;
    let mut writer = logger.take_writer("control")?;
    let rt = std::thread::spawn(move || {
        for x in (0..1000).map(|i| i as f32) {
            // Never waits or allocates; a full queue is a counted rejection.
            let _ = writer.try_log(pose, &Pose { x, y: 0.0 });
        }
    });
    rt.join().map_err(|_| "control thread panicked")?;
    match logger.shutdown(Duration::from_secs(5))? {
        // Copies no subscriber received are counted, not hidden.
        Shutdown::Closed(r) if r.is_success() => println!("lost: {:?}", r.network_loss()),
        shutdown => return Err(format!("not closed cleanly: {shutdown:?}").into()),
    }
    Ok(())
}
