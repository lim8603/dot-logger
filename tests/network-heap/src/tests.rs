//! MS-013 §5.10 ② run-time heap: a network-only logger through 1,000
//! reconnects, then the most subscriptions while the writer saturates them.
//! The managed reservation is fixed at start; what grows beyond it is the
//! Tokio/HTTP/2 runtime and the in-process client, which this test measures
//! and bounds. A leak of a subscription's state would grow with the
//! reconnect count.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use dot_logger::adapters::remote::{OverflowPolicy, RemoteError, ServerConfig, SubscriptionFilter};
use dot_logger::capture::Level;
use dot_logger::config::{
    ImportancePolicy, MemoryBudget, PoolQuota, ProducerQuota, SessionBuilder, SessionConfig,
    WorkerThreadingConfig,
};
use dot_logger::logger::{Budget, Logger, NetworkOutput, Shutdown, WriterQuota};
use dot_logger::platform::{PlatformCapabilities, Requirement};
use dot_logger::query::QueryBudget;
use dot_logger_client::{
    Cancellation, ClientError, ReceiverConfig, RemoteClient, RemoteConfig, RemoteEvent,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[allow(unsafe_code)]
mod counting {
    use super::*;

    pub(super) static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub(super) static PEAK: AtomicUsize = AtomicUsize::new(0);

    fn grow(n: usize) {
        let live = LIVE.fetch_add(n, Relaxed) + n;
        PEAK.fetch_max(live, Relaxed);
    }
    fn shrink(n: usize) {
        LIVE.fetch_sub(n, Relaxed);
    }

    pub(super) struct Counting;

    // SAFETY: every call is forwarded to `System` with the caller's pointer
    // and layout unchanged; the bookkeeping is two relaxed atomics and never
    // allocates, locks or panics.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract.
            let ptr = unsafe { System.alloc(layout) };
            if !ptr.is_null() {
                grow(layout.size());
            }
            ptr
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: as for `alloc`.
            let ptr = unsafe { System.alloc_zeroed(layout) };
            if !ptr.is_null() {
                grow(layout.size());
            }
            ptr
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: `ptr` came from `System` with `layout`.
            unsafe { System.dealloc(ptr, layout) };
            shrink(layout.size());
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            // SAFETY: as for `dealloc`; the caller checked `new_size`.
            let new = unsafe { System.realloc(ptr, layout, new_size) };
            if !new.is_null() {
                if new_size >= layout.size() {
                    grow(new_size - layout.size());
                } else {
                    shrink(layout.size() - new_size);
                }
            }
            new
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;
}

fn live() -> usize {
    counting::LIVE.load(Relaxed)
}

const MIB: usize = 1024 * 1024;
/// Allowed live-heap growth over 900 reconnects after warm-up: a leak of
/// even 1 KiB per subscription would exceed it.
const LEAK_BOUND: usize = 512 * 1024;
/// Run-time allowance beyond the managed reservation for the Tokio runtime,
/// HTTP/2 connection state and the in-process client (measured, EV).
const RUNTIME_BOUND: usize = 16 * MIB;

fn client_budget() -> QueryBudget {
    let plan = SessionBuilder::new(SessionConfig {
        memory: MemoryBudget {
            total_bytes: 36 * MIB,
            input_bytes: MIB,
            raw_bytes: 0,
            output_bytes: MIB,
            external_bytes: 32 * MIB,
            control_bytes: MIB,
            worker_bytes: MIB,
        },
        producers: vec![ProducerQuota {
            small: PoolQuota {
                slots: 8,
                slot_bytes: 256,
                important_slots: 0,
            },
            raw: None,
        }],
        importance: ImportancePolicy::TreatEqually,
        workers: WorkerThreadingConfig {
            count: 1,
            stack_bytes: 4096,
            cpu_ids: vec![],
            affinity: Requirement::Optional,
        },
        capabilities: vec![],
    })
    .validate(&PlatformCapabilities::default())
    .unwrap();
    QueryBudget::new(&plan)
}

fn filter() -> SubscriptionFilter {
    SubscriptionFilter {
        channel: None,
        minimum_level: Level::Trace,
        originals: true,
        overflow: OverflowPolicy::Gap,
    }
}

#[test]
fn reconnects_and_saturated_subscriptions_keep_the_heap_bounded() {
    let before = live();
    let builder = || {
        Logger::builder()
            .budget(
                Budget::new()
                    .memory_bytes(64 * MIB)
                    .drop_deadline(Duration::from_secs(3))
                    .writer_quota(WriterQuota::small(64, 256)),
            )
            .network_output(
                "n",
                NetworkOutput::new(ServerConfig {
                    enabled: true,
                    ..Default::default()
                }),
            )
            .channel::<[u8]>("net")
            .writer("w")
    };
    let plan = builder().plan().unwrap();
    let logger = builder().start().unwrap();
    let started = live();
    let address = logger.remote_addr().unwrap();
    let net = logger.channel::<[u8]>("net").unwrap();
    let mut writer = logger.take_writer("w").unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let budget = client_budget();
    let cancel = Cancellation::new();
    let config = || {
        let mut config = RemoteConfig::new(format!("http://{address}"));
        // One deadline for connect, subscribe and `next`; every `TimedOut` below
        // is retried, none means "nothing arrived", so it is generous.
        config.timeout = Duration::from_secs(5);
        config
    };
    let receiver = ReceiverConfig {
        records: 16,
        record_bytes: 256,
        ttl: Duration::from_secs(10),
    };

    // ① 1,000 reconnects: subscribe, receive one record, go away.
    let mut warm = 0;
    let begun = Instant::now();
    for round in 0..1_000_u32 {
        let (client, mut stream) = loop {
            assert!(begun.elapsed() < Duration::from_secs(120), "round {round}");
            let mut client = match rt.block_on(RemoteClient::connect(config(), &cancel)) {
                Ok(client) => client,
                Err(_) => continue,
            };
            match rt.block_on(client.subscribe(&budget, filter(), receiver, &cancel)) {
                Ok(stream) => break (client, stream),
                // The previous connection's end may not be seen yet.
                Err(ClientError::Remote(RemoteError::Limit)) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("round {round}: {error:?}"),
            }
        };
        // The stream is admitted before the client returns; the record goes
        // to it once the network thread starts the item.
        let payload = round.to_le_bytes();
        while writer.try_log(net, &payload[..]).is_err() {
            std::thread::yield_now();
        }
        loop {
            match rt.block_on(stream.next(&cancel)) {
                Ok(Some(RemoteEvent::Record(record))) => {
                    rt.block_on(stream.handoff(record, |_, _| true, &cancel))
                        .unwrap();
                    break;
                }
                Ok(Some(_)) => {}
                Err(ClientError::Remote(RemoteError::TimedOut)) => {}
                Ok(None) => panic!("round {round}: subscription ended"),
                Err(error) => panic!("round {round}: {error:?}"),
            }
        }
        drop(stream);
        drop(client);
        if round == 99 {
            warm = live();
        }
    }
    let reconnected = live();
    let growth = reconnected.saturating_sub(warm);
    println!(
        "heap: before {before}, started {started} (+{}), after 100 reconnects {warm}, \
         after 1000 {reconnected} (+{growth} over 900), {:?}",
        started - before,
        begun.elapsed()
    );
    assert!(growth <= LEAK_BOUND, "{growth} B over 900 reconnects");

    // ② The most subscriptions, none reading, while the writer saturates
    // their windows (Gap); a fifth is refused.
    counting::PEAK.store(live(), Relaxed);
    let mut held = Vec::new();
    for _ in 0..4 {
        let mut client = rt
            .block_on(RemoteClient::connect(config(), &cancel))
            .unwrap();
        let stream = loop {
            match rt.block_on(client.subscribe(&budget, filter(), receiver, &cancel)) {
                Ok(stream) => break stream,
                Err(ClientError::Remote(RemoteError::Limit)) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("{error:?}"),
            }
        };
        held.push((client, stream));
    }
    let saturate = Instant::now();
    let mut sent = 0_u64;
    while saturate.elapsed() < Duration::from_secs(1) {
        if writer.try_log(net, &[0xA5; 200][..]).is_ok() {
            sent += 1;
        } else {
            std::thread::yield_now();
        }
    }
    // Wait for the dispatcher to see every record and the network thread to
    // drain the ring, in a fresh reading: a stale one can show an empty ring.
    let drain = Instant::now();
    let health = loop {
        let n = logger.health().network.unwrap();
        if !n.stale && n.observed.observed.records >= sent && n.ring.ring_pending.records == 0 {
            break n;
        }
        assert!(drain.elapsed() < Duration::from_secs(10), "{n:?}");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(health.subscriptions.gap.records > 0, "{health:?}");
    assert!(health.subscriptions.is_conserved(), "{health:?}");
    let peak = counting::PEAK.load(Relaxed);
    println!(
        "heap: saturated peak {peak} (+{} over start), {sent} records, gap {}, \
         managed reservation {} B",
        peak - started,
        health.subscriptions.gap.records,
        plan.memory.total_bytes
    );
    assert!(
        peak - before <= plan.memory.total_bytes + RUNTIME_BOUND,
        "peak {} over the reservation {} + {RUNTIME_BOUND}",
        peak - before,
        plan.memory.total_bytes
    );
    // Dropping the clients' runtime closes their sockets; the server then
    // ends the streams instead of waiting for ACKs until the deadline.
    drop(held);
    drop(rt);
    drop(writer);
    let Shutdown::Closed(report) = logger.shutdown(Duration::from_secs(10)).unwrap() else {
        panic!("shutdown must close");
    };
    assert!(report.is_success(), "{report:?}");
}
