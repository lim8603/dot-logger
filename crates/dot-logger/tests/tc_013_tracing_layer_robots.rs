//! TC-013: the `tracing_subscriber` layer of `examples/tracing_layer_robots.rs`,
//! which picks one of several loggers by a span field.
#![cfg(all(feature = "tracing-adapter", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../examples/tracing_layer_robots.rs"]
mod example;

use dot_logger::logger::{Logger, Preset, Retention, WriterQuota};
use dot_logger::storage::NativeReader;
use example::RobotLayer;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tracing::level_filters::LevelFilter;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};

/// Owned unique directory, removed on drop even after a failed assertion.
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "dot-logger-tc013r-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The application's own output: counts what reaches it.
#[derive(Clone, Default)]
struct Own(Arc<AtomicU64>);
impl<S: Subscriber> Layer<S> for Own {
    fn on_event(&self, _: &Event<'_>, _: Context<'_, S>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn logger(temp: &Temp) -> Logger {
    logger_at(temp, Level::WARN)
}

fn logger_at(temp: &Temp, level: Level) -> Logger {
    Logger::builder()
        .preset(Preset::black_box(100))
        .file_output(&temp.0, Retention::ring(16 << 20))
        .tracing("robot/log", level, WriterQuota::small(1024, 256))
        .start()
        .unwrap()
}

/// Close the logger and return every stored payload as text.
fn close(logger: Logger) -> Vec<String> {
    assert_eq!(logger.health().tracing_dropped, Some(0));
    let directory = logger.directories()[0].clone();
    let shutdown = logger.shutdown(Duration::from_secs(10)).unwrap();
    assert!(shutdown.is_success(), "{shutdown:?}");
    let mut texts = Vec::new();
    for file in std::fs::read_dir(directory).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        for message in NativeReader::new(&bytes, 4096, 8).unwrap() {
            texts.push(String::from_utf8(message.unwrap().payload.to_vec()).unwrap());
        }
    }
    texts
}

/// The nearest span with a robot decides, also for a logger added later. An event
/// that belongs to no logger is counted.
#[test]
fn the_nearest_span_with_a_robot_picks_the_logger() {
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let subscriber = tracing_subscriber::registry().with(robots.layer());
    let loggers = tracing::subscriber::with_default(subscriber, || {
        let one = tracing::info_span!("robot", robot = 1_u64);
        one.in_scope(|| tracing::warn!("too early"));
        let loggers = [1, 2].map(|robot| {
            let logger = logger(&temp);
            robots.insert(robot, logger.tracing().unwrap());
            logger
        });
        assert_eq!(robots.unassigned(), 1);

        one.in_scope(|| {
            tracing::info!("not for the file");
            tracing::warn!("first");
            // A span without the field, then one of another robot (as a signed number).
            tracing::info_span!("step", n = 5).in_scope(|| tracing::error!("second"));
            tracing::info_span!("other", robot = 2_i32).in_scope(|| tracing::warn!("third"));
        });
        assert_eq!(robots.unassigned(), 1);
        tracing::info!("not wanted, not counted");
        tracing::warn!("no robot");
        tracing::info_span!("robot", robot = 3_u64).in_scope(|| tracing::warn!("no logger"));
        assert_eq!(robots.unassigned(), 3);
        loggers
    });
    let [one, two] = loggers.map(close);
    assert_eq!(one.len(), 2, "{one:?}");
    assert!(one[0].contains("first") && one[1].contains("second"));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].contains("third"));
}

/// Robots that log at the same time, each on its own thread, stay apart.
#[test]
fn robots_on_their_own_threads_stay_apart() {
    const ROBOTS: u64 = 4;
    const EACH: usize = 100;
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let loggers: Vec<Logger> = (0..ROBOTS)
        .map(|robot| {
            let logger = logger(&temp);
            robots.insert(robot, logger.tracing().unwrap());
            logger
        })
        .collect();
    let subscriber = tracing_subscriber::registry().with(robots.layer());
    let dispatch = tracing::Dispatch::new(subscriber);
    let start = std::sync::Barrier::new(ROBOTS as usize);
    std::thread::scope(|scope| {
        for robot in 0..ROBOTS {
            let (dispatch, start) = (&dispatch, &start);
            scope.spawn(move || {
                tracing::dispatcher::with_default(dispatch, || {
                    let _span = tracing::info_span!("robot", robot).entered();
                    start.wait();
                    for _ in 0..EACH {
                        tracing::warn!(from = robot, "busy");
                    }
                });
            });
        }
    });
    assert_eq!(robots.unassigned(), 0);
    for (robot, logger) in loggers.into_iter().enumerate() {
        let texts = close(logger);
        assert_eq!(texts.len(), EACH);
        let own = format!("\"from\":\"{robot}\"");
        assert!(texts.iter().all(|t| t.contains(&own)), "{:?}", texts[0]);
    }
}

/// A field that holds no number yet, or never does, keeps the events of its span from
/// the robot around it.
#[test]
fn a_span_without_a_usable_number_does_not_borrow_another_robot() {
    struct Name;
    impl fmt::Display for Name {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("2")
        }
    }
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let loggers = [1, 2].map(|robot| {
        let logger = logger(&temp);
        robots.insert(robot, logger.tracing().unwrap());
        logger
    });
    let subscriber = tracing_subscriber::registry().with(robots.layer());
    tracing::subscriber::with_default(subscriber, || {
        let _one = tracing::info_span!("robot", robot = 1_u64).entered();
        tracing::info_span!("text", robot = "2").in_scope(|| tracing::warn!("text"));
        tracing::info_span!("shown", robot = %Name).in_scope(|| tracing::warn!("shown"));
        tracing::info_span!("negative", robot = -2).in_scope(|| tracing::warn!("negative"));
        assert_eq!(robots.unassigned(), 3);

        let late = tracing::info_span!("late", robot = tracing::field::Empty, n = 0);
        late.in_scope(|| tracing::warn!("empty"));
        assert_eq!(robots.unassigned(), 4);
        late.record("robot", 2_u64);
        late.record("n", 7); // Another field leaves the robot as it is.
        late.in_scope(|| tracing::warn!("late"));

        // A span given by the event itself: with the field, and without it.
        let step = tracing::info_span!("step");
        tracing::warn!(parent: &late, "parent");
        tracing::warn!(parent: &step, "no field");
        assert_eq!(robots.unassigned(), 5);
    });
    let [one, two] = loggers.map(close);
    assert!(one.is_empty(), "{one:?}");
    assert_eq!(two.len(), 2, "{two:?}");
    assert!(two[0].contains("late") && two[1].contains("parent"));
}

/// Each logger keeps its own level, and what it does not want is not counted.
#[test]
fn a_stricter_logger_gets_its_own_level_only() {
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let logger = logger_at(&temp, Level::ERROR);
    robots.insert(1, logger.tracing().unwrap());
    let subscriber = tracing_subscriber::registry().with(robots.layer());
    tracing::subscriber::with_default(subscriber, || {
        let _one = tracing::info_span!("robot", robot = 1_u64).entered();
        tracing::warn!("not wanted here");
        tracing::error!("stopped");
    });
    assert_eq!(robots.unassigned(), 0);
    let texts = close(logger);
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].contains("stopped"));
}

/// A robot that is gone has its events counted, and its number can be used again.
#[test]
fn a_robot_can_be_removed_and_started_again() {
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let own = Own::default();
    let subscriber = tracing_subscriber::registry()
        .with(own.clone())
        .with(robots.layer());
    tracing::subscriber::with_default(subscriber, || {
        let _one = tracing::info_span!("robot", robot = 1_u64).entered();
        for run in ["first", "second"] {
            let logger = logger(&temp);
            robots.insert(1, logger.tracing().unwrap());
            tracing::warn!("{run}");
            robots.remove(1);
            let texts = close(logger);
            assert_eq!(texts.len(), 1, "{texts:?}");
            assert!(texts[0].contains(run));
            tracing::warn!("in between");
        }
    });
    assert_eq!(robots.unassigned(), 2);
    assert_eq!(own.0.load(Ordering::Relaxed), 4);
}

/// With an output that has its own filter, each gets its own levels, and what
/// neither wants stays switched off at its source.
#[test]
fn a_filter_of_another_output_keeps_its_effect() {
    let temp = Temp::new();
    let robots = RobotLayer::default();
    let logger = logger(&temp);
    robots.insert(1, logger.tracing().unwrap());
    for (filter, seen) in [(LevelFilter::INFO, 2), (LevelFilter::ERROR, 0)] {
        let own = Own::default();
        let subscriber = tracing_subscriber::registry()
            .with(own.clone().with_filter(filter))
            .with(robots.layer());
        // The spans that name a robot are at the level INFO.
        assert_eq!(subscriber.max_level_hint(), Some(LevelFilter::INFO));
        tracing::subscriber::with_default(subscriber, || {
            let _one = tracing::info_span!("robot", robot = 1_u64).entered();
            tracing::debug!("for nobody");
            tracing::info!("not for the file");
            tracing::warn!("for the file");
        });
        assert_eq!(own.0.load(Ordering::Relaxed), seen);
    }
    assert_eq!(robots.unassigned(), 0);
    let texts = close(logger);
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts.iter().all(|t| t.contains("for the file")));
}
