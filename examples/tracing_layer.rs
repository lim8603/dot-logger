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
//!
//! A filter for the whole subscriber (`.with(LevelFilter::ERROR)`, an `EnvFilter`)
//! also decides for the logger: what it turns off never gets to the file. Give such a
//! filter to the one output it is meant for, with `with_filter`.
//!
//! Records of the `log` crate reach a `tracing` subscriber only through the
//! `tracing-log` crate: call `tracing_log::LogTracer::init()` once. In the file their
//! target is then `log`, and their own target is the field `log.target`.
use dot_logger::logger::{Logger, Preset, Retention, TracingSink, WriterQuota};
use std::time::Duration;
use tracing::level_filters::LevelFilter;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::dynamic_filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;

/// Copy this and [`LoggerLayer`] into your application.
///
/// The filter is for the logger alone and turns nothing off for the other outputs.
/// Without it, and with filters on the other outputs, every `debug!` in the program
/// would cost time again although nobody wants it.
pub fn logger_layer<S>(sink: TracingSink) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    let level = sink.max_level_hint().unwrap_or(LevelFilter::TRACE);
    // Not `with_filter(level)`: that answer is remembered for each place in the
    // program and not asked again, and an error raised while another output formats
    // an `info!` would be lost without being counted.
    let filter = dynamic_filter_fn(move |event, _| *event.level() <= level);
    LoggerLayer(sink).with_filter(filter.with_max_level_hint(level))
}

struct LoggerLayer(TracingSink);

impl<S: Subscriber> Layer<S> for LoggerLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        // Asked again: an event raised while another output formats this one
        // overwrites what the filter had answered.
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
        .with(logger_layer(logger.tracing()?));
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
