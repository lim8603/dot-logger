//! TC-013: events raised from inside formatting, with the layer of
//! `examples/tracing_layer_robots.rs` in the subscriber of the whole process.
//!
//! One test, alone in its program: `tracing` hands such events on only while no
//! thread has a scoped subscriber, and the global one can be set once.
#![cfg(all(feature = "tracing-adapter", any(unix, windows)))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../examples/tracing_layer_robots.rs"]
mod example;

use dot_logger::logger::{Logger, Preset, Retention, WriterQuota};
use dot_logger::storage::NativeReader;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;
use tracing::Level;
use tracing_subscriber::layer::SubscriberExt;

/// Owned unique directory, removed on drop even after a failed assertion.
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Logs an error of its own whenever it is formatted.
struct Nested;
impl fmt::Display for Nested {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        tracing::error!("inside");
        f.write_str("outside")
    }
}

/// Raised while the other output formats, the nested event is one like any other.
/// Raised while the logger formats, it is dropped and counted, and the thread does
/// not wait for itself. Neither lets an event through that the logger did not want.
#[test]
fn nested_events_neither_block_nor_open_the_filter() {
    let temp =
        Temp(std::env::temp_dir().join(format!("dot-logger-tc013rg-{}", std::process::id())));
    std::fs::create_dir(&temp.0).unwrap();
    let logger = Logger::builder()
        .preset(Preset::black_box(100))
        .file_output(&temp.0, Retention::ring(16 << 20))
        .tracing("robot/log", Level::WARN, WriterQuota::small(256, 256))
        .start()
        .unwrap();
    let robots = example::RobotLayer::default();
    robots.insert(1, logger.tracing().unwrap());
    let subscriber = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::sink))
        .with(robots.layer());
    tracing::subscriber::set_global_default(subscriber).unwrap();

    let robot = tracing::info_span!("robot", robot = 1_u64).entered();
    tracing::info!(value = %Nested, "low");
    let after_low = logger.health().tracing_dropped;
    tracing::warn!(value = %Nested, "high");
    let after_high = logger.health().tracing_dropped;

    assert_eq!(robots.unassigned(), 0);
    drop(robot);
    // Only the nested error is of a wanted level.
    tracing::info!(value = %Nested, "no robot");
    assert_eq!(robots.unassigned(), 1);

    let directory = logger.directories()[0].clone();
    assert!(
        logger
            .shutdown(Duration::from_secs(10))
            .unwrap()
            .is_success()
    );
    let mut texts = Vec::new();
    for file in std::fs::read_dir(directory).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        for message in NativeReader::new(&bytes, 4096, 8).unwrap() {
            texts.push(String::from_utf8(message.unwrap().payload.to_vec()).unwrap());
        }
    }
    assert_eq!((after_low, after_high), (Some(0), Some(1)), "{texts:?}");
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[0].contains("inside") && texts[1].contains("inside"));
    assert!(texts[2].contains("high") && texts[2].contains("outside"));
}
