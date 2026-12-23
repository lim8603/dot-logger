//! Optional remote connection owned by the default worker (API §18.11).
//!
//! Subscribers receive best-effort copies of what the first file output wrote;
//! they are not completion targets, so the network never delays or fails file
//! recording. Management answers GetStatus and level/sampling ApplyConfig
//! (API §22.2). Without the `remote` feature every type here is an inert stub
//! so the host code stays free of `cfg`.

use crate::control::config_update::ConfigUpdates;
use crate::routing::Delivery;
use crate::telemetry::Telemetry;

#[cfg(feature = "remote")]
pub(crate) use imp::{Runtime, default_limits};

/// The network output thread (MS-013 §4, TASK-050 S2), or nothing.
#[derive(Default)]
pub(crate) struct Network {
    #[cfg(feature = "remote")]
    imp: Option<imp::NetworkThread>,
}

impl Network {
    /// Wake the thread after a turn that copied records (K11).
    pub(crate) fn wake(&self) {
        #[cfg(feature = "remote")]
        if let Some(n) = &self.imp {
            n.wake();
        }
    }
    /// One host turn of supervision: `true` once the thread ended without
    /// being asked to (panic or a fault). The host then stops copying and
    /// seals the hub (MS-013 §5.4 감독 정산).
    pub(crate) fn failed(&mut self) -> bool {
        #[cfg(feature = "remote")]
        if let Some(n) = self.imp.as_mut() {
            return n.failed();
        }
        false
    }
    /// Settle the hub for a failed thread; `true` once sealed (retry each
    /// turn while the ledger is busy, RV-270).
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn seal(&mut self, copied: crate::routing::Volume) -> bool {
        #[cfg(feature = "remote")]
        if let Some(n) = self.imp.as_mut() {
            return n.seal(copied);
        }
        true
    }
    /// After the last dispatch: drain the ring, wait for the subscribers'
    /// ACKs and end. Does not wait (MS-013 §5.9 2(b)).
    pub(crate) fn request_stop(&self) {
        #[cfg(feature = "remote")]
        if let Some(n) = &self.imp {
            n.request_stop();
        }
    }
    /// The deadline passed: stop waiting for ACKs.
    pub(crate) fn cancel(&self) {
        #[cfg(feature = "remote")]
        if let Some(n) = &self.imp {
            n.cancel();
        }
    }
    /// One host turn after the core closed: join an ended thread, and seal
    /// (settle) once it ended or, past the deadline, regardless (§5.9 3).
    /// Once sealed, the loss file takes its last sample and its writer ends.
    /// `true` when the thread ended by a failure (a panic, a hub or ring
    /// error) rather than by draining or by the deadline's cancel (RV-299).
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn poll(&mut self, l1: crate::routing::ObserverCounts, past: bool) -> bool {
        #[cfg(feature = "remote")]
        if let Some(n) = self.imp.as_mut() {
            return n.poll(l1, past);
        }
        false
    }
    /// One host turn while running: sample the loss counters for the loss
    /// file when due (every 10 ms). `l1` is read only then.
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn sample_loss(
        &mut self,
        now: std::time::Instant,
        l1: impl FnOnce() -> Option<crate::routing::ObserverCounts>,
    ) {
        #[cfg(feature = "remote")]
        if let Some(n) = self.imp.as_mut() {
            n.sample_loss(now, l1);
        }
    }
    /// Test-only: the host's seal attempts and whether the hub is sealed.
    #[cfg(all(test, feature = "remote"))]
    pub(crate) fn seal_state_for_test(&self) -> (u64, bool) {
        self.imp
            .as_ref()
            .map_or((0, false), imp::NetworkThread::seal_state)
    }
    /// Counts final and thread joined; true without a network output.
    pub(crate) fn done(&self) -> bool {
        #[cfg(feature = "remote")]
        if let Some(n) = &self.imp {
            return n.finalized() && n.reclaimed();
        }
        true
    }
    /// The output's report; `None` without a network output. `closing`:
    /// production is closed (the core reported Closed), so a sealed hub's
    /// counts are final.
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn report(
        &self,
        flags: &super::health::Shared,
        closing: bool,
    ) -> Option<NetworkReportOf> {
        #[cfg(feature = "remote")]
        if let Some(n) = &self.imp {
            // `stale` is kept: a deadline report read while a writer kept
            // overlapping says so (RV-296). The final report is read with
            // every writer joined, so it is fresh.
            let counts = flags.network_health()?;
            return Some(super::NetworkReport::new(
                counts,
                closing && n.finalized(),
                n.reclaimed(),
            ));
        }
        None
    }
}

/// The report type of the network output (nothing without `remote`).
#[cfg(feature = "remote")]
pub(crate) type NetworkReportOf = super::NetworkReport;
#[cfg(not(feature = "remote"))]
pub(crate) type NetworkReportOf = ();

/// The running remote server, or nothing.
#[derive(Default)]
pub(crate) struct Remote {
    #[cfg(feature = "remote")]
    pub(crate) runtime: Option<Runtime>,
    /// The listener serves the network output: its subscribers receive the
    /// copy observer's records, never the legacy file tap (MS-013 C5).
    #[cfg(feature = "remote")]
    pub(crate) observed: bool,
    /// The network output's loss file (`NetworkOutput::loss_file`).
    #[cfg(feature = "remote")]
    pub(crate) loss_file: Option<(std::path::PathBuf, u64)>,
}

/// Copies written records to active subscriptions; held by one IO target.
pub(crate) struct Tap {
    #[cfg(feature = "remote")]
    hub: crate::adapters::remote::RemoteHub,
    #[cfg(feature = "remote")]
    ids: Vec<u64>,
}

impl Remote {
    /// The tap's copy totals, when a tap serves this logger. They outlive the
    /// listener: the shutdown report reads them after it stopped.
    #[cfg(feature = "remote")]
    pub(crate) fn tap_tally(
        &self,
    ) -> Option<std::sync::Arc<crate::adapters::remote::ledger::TapTally>> {
        if self.observed {
            return None;
        }
        self.runtime.as_ref().map(|r| r.hub.tap_tally())
    }

    /// A tap for the first file output, when remote is running.
    pub(crate) fn tap(&self) -> Option<Tap> {
        #[cfg(feature = "remote")]
        {
            if self.observed {
                return None;
            }
            self.runtime.as_ref().map(|r| Tap {
                hub: r.hub.clone(),
                ids: vec![0; r.subscriptions],
            })
        }
        #[cfg(not(feature = "remote"))]
        {
            None
        }
    }

    /// Answer queued management commands; one nonwaiting host turn.
    /// `acknowledge` makes the producers the facade holds apply the latest
    /// revision before an ApplyConfig is posted (D1).
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn serve(
        &mut self,
        telemetry: Option<Telemetry<'_>>,
        updates: Option<ConfigUpdates<'_>>,
        acknowledge: &mut dyn FnMut(),
        now_ns: u64,
    ) {
        #[cfg(feature = "remote")]
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.serve(telemetry, updates, acknowledge, now_ns);
        }
    }

    /// Start the network output thread on the reader of the copy ring.
    /// `buffer` fits the largest record.
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn network(
        &self,
        reader: Option<crate::routing::ObserverReader>,
        buffer: usize,
        status: &super::health::Shared,
        origin: std::time::Instant,
    ) -> Result<Network, super::StartError> {
        #[cfg(feature = "remote")]
        if let (Some(reader), Some(runtime)) = (reader, self.runtime.as_ref()) {
            let loss = match &self.loss_file {
                None => None,
                Some((path, max)) => Some(imp::LossFile::start(
                    path.clone(),
                    *max,
                    origin,
                    runtime.session,
                    runtime.subscriptions,
                    runtime.cpus.clone(),
                    status,
                )?),
            };
            return Ok(Network {
                imp: Some(imp::NetworkThread::start(
                    reader,
                    &runtime.ledger,
                    runtime.hub.clone(),
                    runtime.subscriptions,
                    buffer,
                    runtime.cpus.clone(),
                    status,
                    loss,
                )?),
            });
        }
        Ok(Network::default())
    }

    /// Close subscriptions and signal the listener to stop; does not wait.
    pub(crate) fn request_stop(&mut self) {
        #[cfg(feature = "remote")]
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.request_stop();
        }
    }
    /// The listener thread ended and was joined (true without a listener).
    pub(crate) fn poll_stopped(&mut self) -> bool {
        #[cfg(feature = "remote")]
        if let Some(runtime) = self.runtime.as_mut() {
            if !runtime.poll_stopped() {
                return false;
            }
            self.runtime = None;
        }
        true
    }

    /// Close subscriptions, stop the listener and join its thread. Idempotent.
    pub(crate) fn stop(&mut self) {
        #[cfg(feature = "remote")]
        if let Some(runtime) = self.runtime.take() {
            runtime.stop();
        }
    }
}

impl Tap {
    /// Offer a copy of each written record to every active subscription.
    /// Nothing here waits for a subscriber or for an acknowledgement. The hub
    /// counts each copy's fate (`FacadeReport::tap`, `Health::tap`): offered,
    /// dropped on a full window (the subscriber sees that stream's
    /// Gap/Disconnect), cut or unacknowledged when the streams end at
    /// shutdown, acknowledged. A filter mismatch is no copy and no loss.
    #[cfg_attr(not(feature = "remote"), allow(unused_variables))]
    pub(crate) fn offer(&mut self, written: &[&Delivery<'_>]) {
        #[cfg(feature = "remote")]
        {
            let count = self.hub.subscriptions(&mut self.ids);
            for delivery in written {
                for &id in &self.ids[..count] {
                    // Filter mismatch, a closed stream or overflow only affect
                    // that subscriber; the hub counts what is a loss.
                    let _ = self.hub.offer(
                        id,
                        delivery.record(),
                        delivery.payload(),
                        delivery.is_raw(),
                        1,
                    );
                }
            }
        }
    }
}

#[cfg(feature = "remote")]
mod imp {
    use std::net::SocketAddr;
    use std::sync::mpsc;
    use std::thread::JoinHandle;
    use std::time::Duration;

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::routing::{ObservedItem, ObserverReader};

    use super::super::health::Shared;
    use crate::adapters::remote::{
        CommandInbox, ManagementReply, ManagementRequest, RemoteError, RemoteHub, RemoteLimits,
        RemoteServer, ServerConfig,
    };
    use crate::control::config_update::ConfigUpdates;
    use crate::platform::Requirement;
    use crate::query::QueryBudget;
    use crate::telemetry::Telemetry;
    use crate::telemetry::operations::{OperationsHost, parse_patch};

    use super::super::StartError;
    use super::super::affinity::pin_current;
    use super::super::budget::{STACK_BYTES, WriterQuota};

    /// Receive window every derived subscription admits at least, in records.
    ///
    /// It has to cover the time an ACK takes to come back. The scheduler moving
    /// the serving thread to another core slows it for about 1.5 ms; at 73,500
    /// records/s, 128 records last 1.74 ms and filled up, 256 last 3.5 ms.
    pub(crate) const DEFAULT_RECEIVE_RECORDS: usize = 256;
    /// Largest derived subscription byte window: 256 records of 64 KiB.
    pub(crate) const DEFAULT_SUBSCRIPTION_BYTES: usize = 16 * 1024 * 1024;

    /// Deterministic limits from the writer quotas (API §18.11): four
    /// connections/subscriptions/commands, one record = the largest slot,
    /// 32 KiB messages. A subscription admits
    /// `subscription_records` = max(every slot, [`DEFAULT_RECEIVE_RECORDS`])
    /// and `subscription_bytes` = min(max(every slot's bytes,
    /// [`DEFAULT_RECEIVE_RECORDS`] x record), [`DEFAULT_SUBSCRIPTION_BYTES`]),
    /// never below one record.
    pub(crate) fn default_limits(quotas: &[WriterQuota]) -> RemoteLimits {
        let record = quotas
            .iter()
            .map(|q| q.small_slot_bytes.max(q.raw_slot_bytes))
            .max()
            .unwrap_or(1)
            .max(1);
        // Saturating: these run before the quota check rejects an overflowing
        // quota as an invalid budget (RV-123).
        let records = quotas.iter().fold(0usize, |sum, q| {
            sum.saturating_add(q.small_slots.saturating_add(q.raw_slots))
        });
        let bytes = quotas.iter().fold(0usize, |sum, q| {
            sum.saturating_add(
                q.small_slots
                    .saturating_mul(q.small_slot_bytes)
                    .saturating_add(q.raw_slots.saturating_mul(q.raw_slot_bytes)),
            )
        });
        RemoteLimits {
            connections: 4,
            subscriptions: 4,
            commands: 4,
            message_bytes: 32 * 1024,
            record_bytes: record,
            subscription_records: records.max(DEFAULT_RECEIVE_RECORDS),
            subscription_bytes: bytes
                .max(DEFAULT_RECEIVE_RECORDS.saturating_mul(record))
                .min(DEFAULT_SUBSCRIPTION_BYTES)
                .max(record),
            max_age: Duration::from_secs(10),
            request_timeout: Duration::from_secs(5),
        }
    }

    /// Fallback wait of the network thread; the host's wake is the signal.
    const NETWORK_IDLE: Duration = Duration::from_secs(1);
    /// Poll period while waiting for the subscribers' final ACKs.
    const ACK_POLL: Duration = Duration::from_millis(1);

    /// Owner of the network output thread.
    pub(crate) struct NetworkThread {
        pub(crate) hub: RemoteHub,
        /// The thread returns whether it ended cleanly (drained, sealed or
        /// cancelled) rather than by a hub or ring error.
        thread: Option<JoinHandle<bool>>,
        handle: std::thread::Thread,
        stop: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
        failed: bool,
        sealed: bool,
        /// Test-only: seal attempts (REV-094 RV-376).
        #[cfg(test)]
        seal_tries: u64,
        loss: Option<LossFile>,
    }

    /// The loss file's host-side sampler and its writer thread.
    pub(crate) struct LossFile {
        sampler: crate::logger::loss_file::Sampler,
        /// One hub publication, read without allocating (RV-296·300).
        snapshot: crate::adapters::remote::ledger::Snapshot,
        thread: Option<JoinHandle<()>>,
        handle: std::thread::Thread,
        stop: Arc<AtomicBool>,
        /// The final sample was taken and the writer asked to stop.
        finished: bool,
    }

    impl LossFile {
        pub(crate) fn start(
            path: std::path::PathBuf,
            max_bytes: u64,
            origin: std::time::Instant,
            session: u128,
            subscriptions: usize,
            cpus: Option<(Vec<usize>, Requirement)>,
            status: &Shared,
        ) -> Result<Self, StartError> {
            use crate::logger::loss_file::{self, Stats, Writer};
            let writer = Writer::open(path, max_bytes, origin, session).map_err(StartError::Io)?;
            let (tx, rx) = rtrb::RingBuffer::new(loss_file::PER_SECOND * loss_file::QUEUE_SECONDS);
            let stats = Arc::new(Stats::default());
            let stop = Arc::new(AtomicBool::new(false));
            #[cfg(test)]
            let hooks = Arc::clone(&status.loss_hooks);
            let thread = std::thread::Builder::new()
                .name("dot-logger-loss".into())
                .stack_size(STACK_BYTES)
                .spawn({
                    let stats = Arc::clone(&stats);
                    let stop = Arc::clone(&stop);
                    move || {
                        if let Some((cpus, _)) = &cpus {
                            // Best effort: the summary is not RT-critical.
                            let _ = pin_current(cpus);
                        }
                        loss_file::run(
                            writer,
                            rx,
                            &stop,
                            &stats,
                            #[cfg(test)]
                            &hooks,
                        );
                    }
                })
                .map_err(StartError::Io)?;
            status.loss_file(Arc::clone(&stats));
            Ok(Self {
                sampler: loss_file::Sampler::new(origin, subscriptions, tx, stats),
                snapshot: crate::adapters::remote::ledger::Snapshot::with_capacity(subscriptions),
                handle: thread.thread().clone(),
                thread: Some(thread),
                stop,
                finished: false,
            })
        }
        /// `false` when every read met a hub writer: the sample is skipped
        /// and the next one covers its growth (RV-296).
        fn sample(
            &mut self,
            now: std::time::Instant,
            l1: &crate::routing::ObserverCounts,
            hub: &RemoteHub,
            last: bool,
        ) -> bool {
            if !hub.counts_into(&mut self.snapshot) {
                return false;
            }
            self.sampler.next_sample().fill(l1, &self.snapshot);
            self.sampler.take(now, last);
            self.handle.unpark();
            true
        }
        /// The final sample after the seal, retried each host turn until a
        /// read gets one publication; then the writer is asked to stop.
        fn finish(
            &mut self,
            now: std::time::Instant,
            l1: &crate::routing::ObserverCounts,
            hub: &RemoteHub,
        ) {
            if !self.finished && self.sample(now, l1, hub, true) {
                self.stop.store(true, Ordering::Release);
                self.handle.unpark();
                self.finished = true;
            }
        }
        fn poll(&mut self) {
            if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
                if let Some(thread) = self.thread.take() {
                    let _ = thread.join();
                }
            }
        }
    }

    impl Drop for LossFile {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            self.handle.unpark();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    impl NetworkThread {
        // One call site; every input is distinct (reader, ledger, hub, sizes,
        // placement, status, the optional loss file).
        #[allow(clippy::too_many_arguments)]
        pub(crate) fn start(
            mut reader: ObserverReader,
            ledger: &QueryBudget,
            hub: RemoteHub,
            subscriptions: usize,
            buffer: usize,
            cpus: Option<(Vec<usize>, Requirement)>,
            status: &Shared,
            loss: Option<LossFile>,
        ) -> Result<Self, StartError> {
            let stop = Arc::new(AtomicBool::new(false));
            let cancel = Arc::new(AtomicBool::new(false));
            let stats = reader.stats();
            #[cfg(test)]
            let fault = Arc::clone(&status.network_fault);
            #[cfg(test)]
            let hold_exit = Arc::clone(&status.hold_network_exit);
            #[cfg(test)]
            let at_exit = Arc::clone(&status.network_at_exit);
            #[cfg(test)]
            let draining = Arc::clone(&status.network_draining);
            #[cfg(test)]
            let no_fallback = Arc::clone(&status.network_no_fallback);
            #[cfg(test)]
            let parked = Arc::clone(&status.network_parked);
            // The record buffer, planned in the external partition.
            let reservation = ledger
                .reserve(buffer)
                .map_err(|_| StartError::InvalidBudget)?;
            let (ready, started) = mpsc::sync_channel(1);
            let thread = std::thread::Builder::new()
                .name("dot-logger-network".into())
                .stack_size(STACK_BYTES)
                .spawn({
                    let hub = hub.clone();
                    let stop = Arc::clone(&stop);
                    let cancel = Arc::clone(&cancel);
                    move || {
                        let placed = match &cpus {
                            None => None,
                            Some((cpus, requirement)) => match pin_current(cpus) {
                                Ok(()) => Some(true),
                                Err(error) if *requirement == Requirement::Required => {
                                    let _ = ready.send(Err(StartError::Io(error)));
                                    return false;
                                }
                                Err(_) => Some(false),
                            },
                        };
                        let mut payload = vec![0u8; buffer];
                        let mut owed = vec![0u64; subscriptions];
                        let _ = ready.send(Ok(placed));
                        let clean = drain(
                            &mut reader,
                            &hub,
                            &stop,
                            &cancel,
                            &mut payload,
                            &mut owed,
                            #[cfg(test)]
                            DrainHooks {
                                fault: &fault,
                                draining: &draining,
                                no_fallback: &no_fallback,
                                parked: &parked,
                            },
                        );
                        drop(payload);
                        drop(reservation);
                        #[cfg(test)]
                        at_exit.store(true, Ordering::Release);
                        #[cfg(test)]
                        while hold_exit.load(Ordering::Acquire) {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        clean.is_ok()
                    }
                })
                .map_err(StartError::Io)?;
            match started.recv() {
                Ok(Ok(placed)) => {
                    status.placed(placed);
                    status.network(stats, hub.clone());
                    Ok(Self {
                        hub,
                        handle: thread.thread().clone(),
                        thread: Some(thread),
                        stop,
                        cancel,
                        failed: false,
                        sealed: false,
                        #[cfg(test)]
                        seal_tries: 0,
                        loss,
                    })
                }
                Ok(Err(error)) => {
                    let _ = thread.join();
                    Err(error)
                }
                Err(_) => {
                    let _ = thread.join();
                    Err(StartError::WorkerFailed)
                }
            }
        }
        /// Join the ended thread; `true` when it ended by a failure.
        fn join(&mut self) -> bool {
            let clean = self
                .thread
                .take()
                .is_some_and(|t| matches!(t.join(), Ok(true)));
            if !clean {
                self.failed = true;
            }
            !clean
        }
        pub(crate) fn wake(&self) {
            crate::profiling::add(crate::profiling::Counter::NetworkWakes, 1);
            self.handle.unpark();
        }
        pub(crate) fn failed(&mut self) -> bool {
            if !self.failed
                && !self.stop.load(Ordering::Acquire)
                && self.thread.as_ref().is_some_and(JoinHandle::is_finished)
            {
                // Ending without being asked to is a failure either way.
                self.join();
                self.failed = true;
            }
            self.failed
        }
        pub(crate) fn request_stop(&self) {
            self.stop.store(true, Ordering::Release);
            self.handle.unpark();
        }
        pub(crate) fn cancel(&self) {
            self.cancel.store(true, Ordering::Release);
            self.handle.unpark();
        }
        #[cfg(test)]
        pub(crate) fn seal_state(&self) -> (u64, bool) {
            (self.seal_tries, self.sealed)
        }
        pub(crate) fn seal(&mut self, copied: crate::routing::Volume) -> bool {
            if !self.sealed {
                #[cfg(test)]
                {
                    self.seal_tries += 1;
                }
                self.sealed = self.hub.try_seal(copied);
            }
            self.sealed
        }
        pub(crate) fn poll(&mut self, l1: crate::routing::ObserverCounts, past: bool) -> bool {
            let failed = self.thread.as_ref().is_some_and(JoinHandle::is_finished) && self.join();
            // Ended (finished its streams, or failed) or out of time: the
            // host settles; a sealed hub also ends a late thread (§5.4).
            if self.thread.is_none() || past {
                self.seal(l1.copied);
            }
            if self.sealed {
                if let Some(loss) = self.loss.as_mut() {
                    loss.finish(std::time::Instant::now(), &l1, &self.hub);
                    loss.poll();
                }
            }
            failed
        }
        pub(crate) fn sample_loss(
            &mut self,
            now: std::time::Instant,
            l1: impl FnOnce() -> Option<crate::routing::ObserverCounts>,
        ) {
            if let Some(loss) = self.loss.as_mut() {
                if !loss.finished && loss.sampler.due(now) {
                    if let Some(l1) = l1() {
                        loss.sample(now, &l1, &self.hub, false);
                    }
                }
            }
        }
        pub(crate) fn finalized(&self) -> bool {
            self.sealed
        }
        /// The network thread and the loss file writer were joined.
        pub(crate) fn reclaimed(&self) -> bool {
            self.thread.is_none() && self.loss.as_ref().is_none_or(|l| l.thread.is_none())
        }
        /// Blocking end for drop paths (start errors, a failed host).
        pub(crate) fn finish(&mut self) {
            self.stop.store(true, Ordering::Release);
            self.cancel.store(true, Ordering::Release);
            self.handle.unpark();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    impl Drop for NetworkThread {
        fn drop(&mut self) {
            self.finish();
        }
    }

    /// Test-only hooks of the thread body: an injected fault, and the signal
    /// that the shutdown drain waits for ACKs (REV-095 RV-379).
    #[cfg(test)]
    struct DrainHooks<'a> {
        fault: &'a AtomicBool,
        draining: &'a AtomicBool,
        /// While set the fallback wait never ends in a test's time.
        no_fallback: &'a AtomicBool,
        /// Set from the empty-ring check until the idle park returns.
        parked: &'a AtomicBool,
    }

    /// The thread body: take each ring item and account it through the hub
    /// (item start, one offer per owed subscription, item end). It ends when
    /// asked to after the ring is empty, or when the hub is sealed: `Ok`.
    /// A hub or ring error ends it with `Err` (RV-299).
    fn drain(
        reader: &mut ObserverReader,
        hub: &RemoteHub,
        stop: &AtomicBool,
        cancel: &AtomicBool,
        payload: &mut [u8],
        owed: &mut [u64],
        #[cfg(test)] hooks: DrainHooks<'_>,
    ) -> Result<(), ()> {
        #[cfg(test)]
        let DrainHooks {
            fault,
            draining,
            no_fallback,
            parked,
        } = hooks;
        // The hub refuses once sealed (`Gone`): the host settled, not a fault.
        let ended = |e: RemoteError| {
            if e == RemoteError::Gone {
                Ok(())
            } else {
                Err(())
            }
        };
        loop {
            // Read the stop request first: the host sets it after its last
            // copy, so an empty ring seen afterwards stays empty.
            let stopping = stop.load(Ordering::Acquire);
            let span = crate::profiling::span(crate::profiling::Section::NetworkItem);
            match reader.try_next(payload) {
                Ok(Some(ObservedItem::Marker(marker))) => {
                    #[cfg(test)]
                    if fault.load(Ordering::Acquire) {
                        panic!("injected network output fault");
                    }
                    let boundary = &payload[..marker.producers * size_of::<u64>()];
                    if let Err(e) =
                        hub.take_marker(marker.epoch, marker.enabled, marker.at_ns, boundary, owed)
                    {
                        return ended(e);
                    }
                    drop(span);
                }
                Ok(Some(ObservedItem::Record(item))) => {
                    #[cfg(test)]
                    if fault.load(Ordering::Acquire) {
                        panic!("injected network output fault");
                    }
                    let bytes = &payload[..item.len];
                    let count = match hub.begin_item(&item.record, item.original, owed) {
                        Ok(count) => count,
                        Err(e) => return ended(e),
                    };
                    for &id in &owed[..count] {
                        if let Err(e) = hub.offer_item(id, item.record, bytes, item.original) {
                            return ended(e);
                        }
                    }
                    if let Err(e) = hub.end_item() {
                        return ended(e);
                    }
                    drop(span);
                }
                Ok(None) if stopping => {
                    // The ring is empty after the last copy: wait for the
                    // subscribers to acknowledge what they hold, until the
                    // host cancels at the deadline or seals the hub.
                    #[cfg(test)]
                    draining.store(true, Ordering::Release);
                    while !cancel.load(Ordering::Acquire) {
                        // Totals only, without allocating (RV-300).
                        match hub.pending() {
                            Some((true, _, _)) | Some((_, 0, 0)) => break,
                            _ => {}
                        }
                        #[cfg(test)]
                        if fault.load(Ordering::Acquire) {
                            panic!("injected network output fault");
                        }
                        std::thread::park_timeout(ACK_POLL);
                    }
                    return Ok(());
                }
                Ok(None) => {
                    span.cancel();
                    crate::profiling::add(crate::profiling::Counter::NetworkParks, 1);
                    #[cfg(test)]
                    let idle = if no_fallback.load(Ordering::Acquire) {
                        Duration::from_secs(3600)
                    } else {
                        NETWORK_IDLE
                    };
                    #[cfg(not(test))]
                    let idle = NETWORK_IDLE;
                    #[cfg(test)]
                    parked.store(true, Ordering::SeqCst);
                    std::thread::park_timeout(idle);
                    #[cfg(test)]
                    parked.store(false, Ordering::SeqCst);
                }
                // The buffer fits the largest record and a marker's boundary
                // (`budget::derive`).
                Err(_) => return Err(()),
            }
        }
    }

    /// Longest wait for clients to close after the stop signal.
    const STOP_GRACE: Duration = Duration::from_secs(2);

    /// Hub, command inbox and the thread running the gRPC listener.
    pub(crate) struct Runtime {
        pub(crate) hub: RemoteHub,
        pub(crate) subscriptions: usize,
        pub(crate) address: SocketAddr,
        pub(crate) cpus: Option<(Vec<usize>, Requirement)>,
        pub(crate) ledger: QueryBudget,
        inbox: Option<CommandInbox>,
        operations: OperationsHost,
        pub(crate) session: u128,
        stop: Option<tokio::sync::oneshot::Sender<()>>,
        thread: Option<JoinHandle<()>>,
        /// `request_stop` could not end the streams yet (ledger busy).
        closing: bool,
    }

    impl Runtime {
        /// Reserve the hub on the session's external ledger, then bind and
        /// serve on a `dot-logger-remote` thread. Nothing runs on error.
        pub(crate) fn start(
            ledger: &QueryBudget,
            server: ServerConfig,
            limits: RemoteLimits,
            session: u128,
            cpus: Option<(Vec<usize>, Requirement)>,
            accounting: bool,
            markers: Option<(usize, bool)>,
        ) -> Result<(Self, Option<bool>), StartError> {
            let subscriptions = limits.subscriptions;
            let (hub, inbox) = if accounting {
                RemoteHub::accounting(ledger, limits, markers)
            } else {
                RemoteHub::new(ledger, limits)
            }
            .map_err(StartError::Remote)?;
            let kept = cpus.clone();
            let (ready, started) = mpsc::sync_channel(1);
            let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
            let serving = hub.clone();
            let thread = std::thread::Builder::new()
                .name("dot-logger-remote".into())
                .stack_size(STACK_BYTES)
                .spawn(move || {
                    let placed = match &cpus {
                        None => None,
                        Some((cpus, requirement)) => match pin_current(cpus) {
                            Ok(()) => Some(true),
                            Err(error) if *requirement == Requirement::Required => {
                                let _ = ready.send(Err(StartError::Io(error)));
                                return;
                            }
                            Err(_) => Some(false),
                        },
                    };
                    let runtime = match crate::adapters::remote::serving_runtime() {
                        Ok(runtime) => runtime,
                        Err(error) => {
                            let _ = ready.send(Err(StartError::Io(error)));
                            return;
                        }
                    };
                    let bound = runtime.block_on(RemoteServer::bind(server, serving));
                    let server = match bound.and_then(|s| Ok((s.local_addr()?, s))) {
                        Ok((address, server)) => {
                            let _ = ready.send(Ok((address, placed)));
                            server
                        }
                        Err(error) => {
                            let _ = ready.send(Err(StartError::Remote(error)));
                            return;
                        }
                    };
                    // Graceful stop waits for clients to close their connections;
                    // a stalled client must not hold logger shutdown, so after
                    // STOP_GRACE the runtime is dropped, aborting what is left.
                    let (signal, signalled) = tokio::sync::oneshot::channel::<()>();
                    let serving = runtime.spawn(server.serve(async {
                        let _ = signalled.await;
                    }));
                    runtime.block_on(async {
                        let _ = stopped.await;
                        let _ = signal.send(());
                        let _ = tokio::time::timeout(STOP_GRACE, serving).await;
                    });
                    drop(runtime);
                })
                .map_err(StartError::Io)?;
            match started.recv() {
                Ok(Ok((address, placed))) => Ok((
                    Self {
                        hub,
                        subscriptions,
                        address,
                        cpus: kept,
                        ledger: ledger.clone(),
                        inbox: Some(inbox),
                        operations: OperationsHost::new(1).map_err(StartError::Remote)?,
                        session,
                        stop: Some(stop),
                        thread: Some(thread),
                        closing: false,
                    },
                    placed,
                )),
                Ok(Err(error)) => {
                    let _ = thread.join();
                    Err(error)
                }
                Err(_) => {
                    let _ = thread.join();
                    Err(StartError::WorkerFailed)
                }
            }
        }

        /// Answer every queued command. ApplyConfig (`dot_logger.config_patch.v1`)
        /// posts level/sampling changes like `Logger::set_channel`, once and
        /// without waiting: a previous change that has not settled is `Busy`.
        /// Route changes are refused as `InvalidInput` and memory changes as
        /// `RestartRequired` (API §22.2). With telemetry the operations backend
        /// serves GetStatus (`dot_logger.status.v1`) and Compare (no
        /// snapshots: Gone). Without it GetStatus carries an empty report,
        /// meaning no metrics backend. Every other request is Unsupported.
        pub(crate) fn serve(
            &mut self,
            telemetry: Option<Telemetry<'_>>,
            updates: Option<ConfigUpdates<'_>>,
            acknowledge: &mut dyn FnMut(),
            now_ns: u64,
        ) {
            let Some(inbox) = self.inbox.as_mut() else {
                return;
            };
            while let Some(command) = inbox.try_next() {
                if let ManagementRequest::ApplyConfig {
                    base_revision,
                    patch,
                } = command.request()
                {
                    let reply = match parse_patch(patch) {
                        Err(error) => Err(error),
                        // Routes are fixed in the facade: `outputs` at start.
                        Ok(parsed) if !parsed.routes.is_empty() => Err(RemoteError::InvalidInput),
                        Ok(_) => {
                            acknowledge();
                            self.operations.apply(updates, *base_revision, patch)
                        }
                    };
                    command.respond(reply.map(ManagementReply::Applied));
                    continue;
                }
                match telemetry {
                    Some(telemetry) => {
                        self.operations
                            .handle_command(command, telemetry, updates, now_ns);
                    }
                    None => {
                        let reply = match command.request() {
                            ManagementRequest::GetStatus => Ok(ManagementReply::Status {
                                session: self.session,
                                revision: updates
                                    .and_then(|u| u.posted_revision().ok())
                                    .unwrap_or(1),
                                report: Vec::new(),
                            }),
                            _ => Err(RemoteError::Unsupported),
                        };
                        command.respond(reply);
                    }
                }
            }
        }

        /// Pending commands are answered Gone, streams end, the listener stops
        /// and its thread is joined before this returns.
        pub(crate) fn stop(self) {
            drop(self);
        }

        /// As `stop`, without waiting: not for the listener thread, and not
        /// for the hub's ledger either — a listener holding it must not keep
        /// the host from its deadline report (RV-294). Streams that could
        /// not be ended now are ended by `poll_stopped`.
        pub(crate) fn request_stop(&mut self) {
            drop(self.inbox.take());
            self.closing = !self.hub.try_close();
            if let Some(stop) = self.stop.take() {
                let _ = stop.send(());
            }
        }

        /// The listener thread ended; joins it. Retries ending the streams.
        pub(crate) fn poll_stopped(&mut self) -> bool {
            if self.closing {
                self.closing = !self.hub.try_close();
            }
            if self.closing || self.thread.as_ref().is_some_and(|t| !t.is_finished()) {
                return false;
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            true
        }
    }

    impl Drop for Runtime {
        fn drop(&mut self) {
            drop(self.inbox.take());
            self.hub.close();
            if let Some(stop) = self.stop.take() {
                let _ = stop.send(());
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}
