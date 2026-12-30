//! dot-logger beside the log output an application already has: a
//! `tracing_subscriber` layer around the logger's own `TracingSink`.
//!
//! ```sh
//! cargo run -p dot-logger --features tracing-adapter --example tracing_layer
//! ```
//!
//! `Logger::tracing` alone is a whole subscriber and takes the place of any other.
//! As a layer it takes the events next to `fmt`, a filter or whatever is there.
//! Nothing changes about the events themselves: JSON text in the channel, too large
//! or too many ones dropped and counted in `Health::tracing_dropped`, spans ignored.
//! As always with `tracing`, not from real-time threads: those use `Writer::try_log`.
use dot_logger::logger::{Logger, Preset, Retention, TracingSink, WriterQuota};
use std::time::Duration;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};

/// Copy this into your application.
pub struct LoggerLayer(pub TracingSink);

impl<S: Subscriber> Layer<S> for LoggerLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        // Asked here and not in `Layer::enabled`, which would answer for the
        // other layers too.
        if self.0.enabled(event.metadata()) {
            self.0.event(event);
        }
    }
}

#[allow(dead_code)] // The test of this layer includes the file without `main`.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let logger = Logger::builder()
        .preset(Preset::black_box(100))
        .file_output(std::env::temp_dir(), Retention::ring(64 << 20))
        // Warnings and errors only. The slot holds the whole JSON text of an
        // event: its message, names and quotes.
        .tracing("robot/log", Level::WARN, WriterQuota::small(256, 2048))
        .start()?;
    let subscriber = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer()) // what the application had
        .with(LoggerLayer(logger.tracing()?));
    tracing::subscriber::set_global_default(subscriber)?;

    tracing::info!("on the screen only");
    tracing::warn!(motor = 3, "on the screen and in the file");
    println!("dropped: {:?}", logger.health().tracing_dropped);
    println!("files: {:?}", logger.directories());
    match logger.shutdown(Duration::from_secs(3))? {
        shutdown if shutdown.is_success() => Ok(()),
        shutdown => Err(format!("records not all synchronized: {shutdown:?}").into()),
    }
}
