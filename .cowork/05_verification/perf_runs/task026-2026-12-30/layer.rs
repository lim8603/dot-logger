//! A `tracing_subscriber::Layer` beside an existing `fmt` output, on the public API of v0.3.0.
use dot_logger::adapters::tracing::tracing_event;
use dot_logger::logger::{Channel, Logger, Preset, Retention, Writer, WriterQuota};
use std::sync::{Mutex, atomic::{AtomicU64, Ordering}};
use tracing_subscriber::{Layer, filter::LevelFilter, layer::{Context, SubscriberExt}};
struct DotLayer { writer: Mutex<(Writer, [u8; 1024])>, channel: Channel<[u8]>, lost: &'static AtomicU64 }
impl<S: tracing::Subscriber> Layer<S> for DotLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        // `try_lock`: an event raised while encoding another one on this thread must not wait for itself.
        let stored = self.writer.try_lock().ok().is_some_and(|mut w| {
            let (writer, scratch) = &mut *w;
            tracing_event(scratch, event).is_ok_and(|log| writer.try_log(self.channel.at(log.level), log.payload).is_ok())
        });
        if !stored { self.lost.fetch_add(1, Ordering::Relaxed); }
    }
}
static LOST: AtomicU64 = AtomicU64::new(0);
fn main() {
    let dir = std::env::temp_dir().join(format!("layer026-{}", std::process::id())); std::fs::create_dir(&dir).unwrap();
    let logger = Logger::builder().preset(Preset::black_box(100)).file_output(&dir, Retention::ring(16 << 20)).channel::<[u8]>("robot/log").writer_with("general", WriterQuota::small(256, 1024)).start().unwrap();
    let layer = DotLayer { writer: Mutex::new((logger.take_writer("general").unwrap(), [0; 1024])), channel: logger.channel("robot/log").unwrap(), lost: &LOST };
    let s = tracing_subscriber::registry().with(tracing_subscriber::fmt::layer()).with(layer.with_filter(LevelFilter::WARN));
    tracing::subscriber::with_default(s, || { tracing::info!("not stored"); tracing::warn!(motor = 3, "hot"); tracing::error!("stopped"); });
    let d = logger.directories()[0].clone(); println!("closed ok={}", logger.shutdown(std::time::Duration::from_secs(3)).unwrap().is_success());
    let file = std::fs::read(std::fs::read_dir(d).unwrap().next().unwrap().unwrap().path()).unwrap();
    for t in ["not stored", "hot", "stopped"] { println!("{t:?} in file: {}", file.windows(t.len()).any(|w| w == t.as_bytes())); }
    println!("lost={}", LOST.load(Ordering::Relaxed)); std::fs::remove_dir_all(dir).unwrap();
}
