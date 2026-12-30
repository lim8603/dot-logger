//! Several loggers in one process, e.g. one for each robot of a simulator: a
//! `tracing_subscriber` layer that picks the logger by a field of the span.
//!
//! ```sh
//! cargo run -p dot-logger --features tracing-adapter --example tracing_layer_robots
//! ```
//!
//! With a single logger, `examples/tracing_layer.rs` is enough. What it says about
//! filters, the `log` crate and real-time threads holds here too.
//!
//! An event goes to the logger of the nearest span around it that has the field
//! `robot`, a number from 0 up. The field picks the logger and is not written to the
//! file. The other outputs get every event as before, but no logger does, and
//! [`RobotLayer::unassigned`] counts it, when
//! - no span around it has the field, or its robot has no logger,
//! - the field of the nearest one is empty, negative or not a number,
//! - the event names its span itself (`parent: &span`) and that span lacks the field.
//!
//! Open these spans at `INFO` or above ([`SPANS`]). The layer does not see a lower one:
//! its events go where the spans around it say, which can be another robot.
use dot_logger::logger::{Logger, Preset, Retention, TracingSink, WriterQuota};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::dynamic_filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;

/// The level given to `LoggerBuilder::tracing` of every robot's logger.
const EVENTS: Level = Level::WARN;
/// The least severe level at which a span with the field `robot` is opened.
const SPANS: Level = Level::INFO;
/// The span field with the number of the robot.
const ROBOT: &str = "robot";

/// Copy this and what it uses into your application. Clones share the loggers, so
/// the subscriber can be installed first and each robot added when its logger starts.
#[derive(Clone, Default)]
pub struct RobotLayer {
    sinks: Arc<RwLock<HashMap<u64, TracingSink>>>,
    unassigned: Arc<AtomicU64>,
}

impl RobotLayer {
    /// Send the events of `robot` to this logger from now on.
    pub fn insert(&self, robot: u64, sink: TracingSink) {
        let mut sinks = self.sinks.write().unwrap_or_else(PoisonError::into_inner);
        sinks.insert(robot, sink);
    }

    /// Call it before the logger of `robot` is shut down. A logger that is closed
    /// but still here takes its events and loses them, and nobody counts them.
    /// So does an event that another thread raises at this very moment.
    pub fn remove(&self, robot: u64) {
        let mut sinks = self.sinks.write().unwrap_or_else(PoisonError::into_inner);
        sinks.remove(&robot);
    }

    /// Events of the wanted level that belonged to no logger.
    pub fn unassigned(&self) -> u64 {
        self.unassigned.load(Ordering::Relaxed)
    }

    /// The layer with its filter, for `.with(..)`.
    pub fn layer<S>(&self) -> impl Layer<S> + use<S>
    where
        S: Subscriber + for<'a> LookupSpan<'a>,
    {
        let filter = dynamic_filter_fn(|metadata, _| wanted(metadata))
            .with_max_level_hint(LevelFilter::from_level(EVENTS.max(SPANS)));
        self.clone().with_filter(filter)
    }
}

fn wanted(metadata: &Metadata<'_>) -> bool {
    if metadata.is_span() {
        *metadata.level() <= SPANS && metadata.fields().field(ROBOT).is_some()
    } else {
        *metadata.level() <= EVENTS
    }
}

/// Kept with each span that has the field; `None` while it holds no number. Such a
/// span must not pass its events on to the robot of a span around it.
struct Robot(Option<u64>);

struct FindRobot(Option<u64>);
impl Visit for FindRobot {
    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == ROBOT {
            self.0 = Some(value);
        }
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        if let Ok(value) = u64::try_from(value) {
            self.record_u64(field, value);
        }
    }
    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for RobotLayer {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let mut found = FindRobot(None);
        attributes.record(&mut found);
        if let Some(span) = context.span(id) {
            span.extensions_mut().insert(Robot(found.0));
        }
    }

    /// The field was empty at first and gets its value now.
    fn on_record(&self, id: &Id, values: &Record<'_>, context: Context<'_, S>) {
        let mut found = FindRobot(None);
        values.record(&mut found);
        if let (Some(_), Some(span)) = (found.0, context.span(id)) {
            span.extensions_mut().replace(Robot(found.0));
        }
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        // Asked again: an event raised while another output formats this one
        // overwrites what the filter had answered.
        if !wanted(event.metadata()) {
            return;
        }
        let robot = context
            .event_scope(event)
            .into_iter()
            .flatten()
            .find_map(|span| span.extensions().get::<Robot>().map(|robot| robot.0))
            .flatten();
        // Taken out of the lock: formatting the event can raise another one.
        let sink = robot.and_then(|robot| {
            let sinks = self.sinks.read().unwrap_or_else(PoisonError::into_inner);
            sinks.get(&robot).cloned()
        });
        match sink {
            // This logger may want less than `EVENTS`.
            Some(sink) if sink.enabled(event.metadata()) => sink.event(event),
            Some(_) => {}
            None => {
                self.unassigned.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[allow(dead_code)] // The test of this layer includes the file without `main`.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let robots = RobotLayer::default();
    let subscriber = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer()) // what the application had
        .with(robots.layer());
    tracing::subscriber::set_global_default(subscriber)?;

    let mut loggers = Vec::new();
    for robot in 1..=2 {
        let logger = Logger::builder()
            .preset(Preset::black_box(100))
            .file_output(std::env::temp_dir(), Retention::ring(64 << 20))
            .tracing("robot/log", EVENTS, WriterQuota::small(256, 2048))
            .start()?;
        robots.insert(robot, logger.tracing()?);
        println!("robot {robot}: {:?}", logger.directories());
        loggers.push(logger);
    }

    std::thread::scope(|scope| {
        for robot in 1..=2_u64 {
            scope.spawn(move || {
                let _span = tracing::info_span!("simulate", robot).entered();
                tracing::warn!(motor = 3, "in the file of this robot");
            });
        }
    });
    tracing::warn!("on the screen only");
    println!("without a logger: {}", robots.unassigned());

    for (robot, logger) in (1..=2).zip(loggers) {
        robots.remove(robot);
        let shutdown = logger.shutdown(Duration::from_secs(3))?;
        if !shutdown.is_success() {
            return Err(format!("records not all synchronized: {shutdown:?}").into());
        }
    }
    Ok(())
}
