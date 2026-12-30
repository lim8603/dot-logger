//! TC-013: the `tracing_subscriber` layer of `examples/tracing_layer.rs`, which
//! puts the logger beside an application's own log output.
#![cfg(all(feature = "tracing-adapter", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../examples/tracing_layer.rs"]
mod example;

use dot_logger::logger::{Logger, Preset, Retention, Shutdown, WriterQuota};
use dot_logger::storage::NativeReader;
use example::logger_layer;
use std::path::{Path, PathBuf};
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
            "dot-logger-tc013l-{}-{}",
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
    Logger::builder()
        .preset(Preset::black_box(100))
        .file_output(&temp.0, Retention::ring(16 << 20))
        .tracing("robot/log", Level::WARN, WriterQuota::small(1024, 256))
        .start()
        .unwrap()
}

/// Every stored payload as text, in file order.
fn stored(directory: &Path) -> Vec<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let mut texts = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).unwrap();
        for message in NativeReader::new(&bytes, 4096, 8).unwrap() {
            texts.push(String::from_utf8(message.unwrap().payload.to_vec()).unwrap());
        }
    }
    texts
}

/// Run `events` with the layer beside `Own`, close the logger, and return what
/// `Own` saw, what the logger dropped and what the files hold.
fn run(events: impl FnOnce()) -> (u64, u64, Vec<String>) {
    let temp = Temp::new();
    let logger = logger(&temp);
    let own = Own::default();
    let subscriber = tracing_subscriber::registry()
        .with(own.clone())
        .with(logger_layer(logger.tracing().unwrap()));
    tracing::subscriber::with_default(subscriber, events);
    let dropped = logger.health().tracing_dropped.unwrap();
    let directory = logger.directories()[0].clone();
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("closes");
    };
    assert!(report.is_success(), "{report:?}");
    (own.0.load(Ordering::Relaxed), dropped, stored(&directory))
}

/// The logger takes its levels only; the other output still gets all.
#[test]
fn the_layer_filters_for_itself_alone() {
    let (own, dropped, texts) = run(|| {
        tracing::info!("not for the file");
        tracing::warn!(motor = 3, "hot");
        tracing::error!("stopped");
    });
    assert_eq!((own, dropped), (3, 0));
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].contains("hot") && texts[0].contains("motor"));
    assert!(texts[1].contains("stopped"));
}

/// Threads that log at the same time wait for each other: none loses an event.
#[test]
fn threads_that_log_together_lose_nothing() {
    const THREADS: u64 = 8;
    const EACH: u64 = 100;
    let (own, dropped, texts) = run(|| {
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let start = std::sync::Barrier::new(THREADS as usize);
        std::thread::scope(|scope| {
            for thread in 0..THREADS {
                let (dispatch, start) = (&dispatch, &start);
                scope.spawn(move || {
                    tracing::dispatcher::with_default(dispatch, || {
                        start.wait();
                        for n in 0..EACH {
                            tracing::warn!(thread, n, "busy");
                        }
                    });
                });
            }
        });
    });
    assert_eq!((own, dropped), (THREADS * EACH, 0));
    assert_eq!(texts.len() as u64, THREADS * EACH);
}

/// An event that does not fit its slot is dropped whole and counted.
#[test]
fn an_oversized_event_is_counted() {
    let (_, dropped, texts) = run(|| {
        tracing::warn!("{}", "x".repeat(300));
        tracing::warn!("last");
    });
    assert_eq!(dropped, 1, "{texts:?}");
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].contains("last"));
}

/// With an output that has its own filter, each gets its own levels, and what
/// neither wants stays switched off at its source.
#[test]
fn a_filter_of_another_output_keeps_its_effect() {
    let temp = Temp::new();
    let logger = logger(&temp);
    for (filter, seen, hint) in [
        (LevelFilter::INFO, 2, LevelFilter::INFO),
        (LevelFilter::ERROR, 0, LevelFilter::WARN),
    ] {
        let own = Own::default();
        let subscriber = tracing_subscriber::registry()
            .with(own.clone().with_filter(filter))
            .with(logger_layer(logger.tracing().unwrap()));
        assert_eq!(subscriber.max_level_hint(), Some(hint));
        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!("for nobody");
            tracing::info!("not for the file");
            tracing::warn!("for the file");
        });
        assert_eq!(own.0.load(Ordering::Relaxed), seen);
    }
    let directory = logger.directories()[0].clone();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    let texts = stored(&directory);
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts.iter().all(|t| t.contains("for the file")));
}

/// A filter of the whole subscriber decides for the logger too.
#[test]
fn a_filter_of_the_whole_subscriber_comes_first() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let subscriber = tracing_subscriber::registry()
        .with(LevelFilter::ERROR)
        .with(logger_layer(logger.tracing().unwrap()));
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!("turned off");
        tracing::error!("stopped");
    });
    let directory = logger.directories()[0].clone();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    let texts = stored(&directory);
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].contains("stopped"));
}

/// The application's output outlives the logger: later events reach it alone.
#[test]
fn events_after_the_shutdown_only_reach_the_other_output() {
    let temp = Temp::new();
    let logger = logger(&temp);
    let own = Own::default();
    let sink = logger.tracing().unwrap();
    let subscriber = tracing_subscriber::registry()
        .with(own.clone())
        .with(logger_layer(sink));
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!("before");
        let directory = logger.directories()[0].clone();
        assert!(
            logger
                .shutdown(Duration::from_secs(10))
                .unwrap()
                .is_success()
        );
        tracing::warn!("after");
        assert_eq!(stored(&directory).len(), 1);
    });
    assert_eq!(own.0.load(Ordering::Relaxed), 2);
}
