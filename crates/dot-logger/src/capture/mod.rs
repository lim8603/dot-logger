//! Preallocated small/raw ingress, independent of storage and completion.
//!
//! The owner retains both rtrb endpoints. RT handles only borrow them, so even
//! the last handle's Drop cannot free queue memory. No worker is started here.
//! A receipt acknowledges admission. Tracked construction reserves completion
//! metadata before admission; neither form acknowledges dispatch/write/durability.
//!
//! `CaptureOwner::new_tracked` preallocates the raw pool and completion windows;
//! inside `scope` it hands out producer, consumer and management handles that
//! borrow it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use crate::completion::{Completion, CompletionConfig, CompletionError, Registry};
use crate::progress::{Follow, Progress};
use crate::routing::RoutingConfig;

use crate::config::{ConfigError, ImportancePolicy, MemoryBudget, Resource, ValidatedConfig};
use crate::pool::{
    Loan, PoolSnapshot, RawPool, RawRecord, RawRecordError, RawRecordOutcome, ReclaimReport,
    SlotIdentity,
};

pub(crate) mod clock;
mod types;

#[cfg(test)]
mod tests;

pub use types::{
    CaptureBuildError, CaptureError, CaptureReceipt, CapturedRecord, ChannelConfig, Importance,
    ImportanceMapping, Level, ReadError, RecordMetadata, RecordOutcome, SourceTime,
};

#[derive(Clone, Copy)]
struct QueuedRecord {
    record: CapturedRecord,
    raw: Option<SlotIdentity>,
}

pub(crate) struct WriteState {
    records: rtrb::Producer<QueuedRecord>,
    bytes: rtrb::Producer<u8>,
    sequence: u64,
    /// Small records queued so far, Normal ones and all, wrapping.
    normal_accepted: usize,
    small_accepted: usize,
    raw_cursor: usize,
    sampling: Box<[u32]>,
}

pub(crate) struct ReadState {
    records: rtrb::Consumer<QueuedRecord>,
    bytes: rtrb::Consumer<u8>,
    normal_consumed: usize,
    small_consumed: usize,
    reclaim_cursor: usize,
    last_sequence: u64,
}

/// Small records the consumer took so far, wrapping. Raw records are not
/// counted: the slots of their own pool bound them.
struct Consumed {
    normal: AtomicUsize,
    small: AtomicUsize,
}

/// Producer state shared by its RT writer and management consumer.
struct Entry {
    consumed: Consumed,
    slot_bytes: usize,
    small_slots: usize,
    normal_limit: usize,
    raw: Option<RawPool>,
}

/// Records read from a ring where they lie. They stay there, and keep their
/// room and their originals, until [`CaptureConsumer::release_batch`].
#[derive(Clone, Copy)]
pub(crate) struct Taken {
    pub(crate) records: usize,
    bytes: usize,
    normal: usize,
    last: u64,
}

/// What one batch may still take; [`CaptureConsumer::read_batch`] counts it down.
pub(crate) struct Room {
    pub(crate) records: usize,
    /// Payload bytes. The record that uses up the last one is taken whole.
    pub(crate) bytes: usize,
    /// Originals of the ring that is read.
    pub(crate) raw: usize,
}

/// Unique per-producer queue endpoints. Kept apart from [`CaptureCore`] so an
/// owning facade can move one writer endpoint to an application thread while
/// the shared registration stays behind one management-held `Arc`.
struct Endpoint {
    write: WriteState,
    read: ReadState,
}

/// Immutable-after-start registration and shared producer state. Every borrowed
/// handle is a view over this core plus exactly one endpoint.
pub(crate) struct CaptureCore {
    entries: Box<[Entry]>,
    channels: Box<[ChannelConfig]>,
    closing: AtomicBool,
    session_id: u128,
    revision: u64,
    input_reserved_bytes: usize,
    raw_reserved_bytes: usize,
    control_reserved_bytes: usize,
    follow: Option<Box<Follow>>,
    memory: MemoryBudget,
    telemetry: Option<Box<crate::telemetry::Bank>>,
    telemetry_epoch: u64,
    loss: Option<std::sync::Arc<crate::loss::Bank>>,
    updates: Option<Box<crate::control::config_update::State>>,
    wall: clock::WallClock,
}

/// Owns preallocated small/raw ingress and its fixed registration metadata.
///
/// Allocate and drop on a management thread. The application must supply a new
/// session ID on restart. Targets, completion windows, workers, and
/// durability are not instantiated by `new`; `new_tracked` adds completion metadata.
pub struct CaptureOwner {
    // Endpoints first: queue endpoints are released before shared registration.
    endpoints: Box<[Endpoint]>,
    core: CaptureCore,
}

impl CaptureOwner {
    /// Validate concrete ingress memory, preallocate, and touch all queue slots.
    ///
    /// The input reservation includes payloads, envelopes, endpoint state, and
    /// rtrb ring descriptors. Owner/channel/raw-slot metadata fits control;
    /// original payload allocations fit the raw partition, counted once.
    /// Allocator bookkeeping and rounding remain in configured worker headroom.
    /// Touching storage does not lock pages into RAM or prove RT latency.
    pub fn new(
        plan: &ValidatedConfig,
        session_id: u128,
        revision: u64,
        channels: &[ChannelConfig],
    ) -> Result<Self, CaptureBuildError> {
        let config = plan.config();
        if channels.is_empty()
            || channels.iter().enumerate().any(|(i, channel)| {
                channels[..i]
                    .iter()
                    .any(|other| other.channel_id == channel.channel_id)
            })
        {
            return Err(CaptureBuildError::InvalidChannels);
        }
        if u32::try_from(config.producers.len() - 1).is_err() {
            return Err(CaptureBuildError::TooManyProducers);
        }
        let overflow = || CaptureBuildError::Config(ConfigError::ArithmeticOverflow);
        let mut input_reserved_bytes = 0usize;
        let mut raw_reserved_bytes = 0usize;
        let mut raw_metadata_bytes = 0usize;
        for producer in &config.producers {
            let entry_bytes = Self::input_entry_bytes(producer).ok_or_else(overflow)?;
            input_reserved_bytes = input_reserved_bytes
                .checked_add(entry_bytes)
                .ok_or_else(overflow)?;
            if let Some(quota) = &producer.raw {
                let metadata = RawPool::metadata_bytes(quota).ok_or_else(overflow)?;
                if quota.slot_bytes > isize::MAX as usize || metadata > isize::MAX as usize {
                    return Err(overflow());
                }
                raw_metadata_bytes = raw_metadata_bytes
                    .checked_add(metadata)
                    .ok_or_else(overflow)?;
                raw_reserved_bytes = raw_reserved_bytes
                    .checked_add(
                        quota
                            .slots
                            .checked_mul(quota.slot_bytes)
                            .ok_or_else(overflow)?,
                    )
                    .ok_or_else(overflow)?;
            }
        }
        if input_reserved_bytes > config.memory.input_bytes {
            return Err(CaptureBuildError::Config(ConfigError::BudgetExceeded {
                resource: Resource::Input,
                required: input_reserved_bytes,
                available: config.memory.input_bytes,
            }));
        }
        let control_bytes =
            Self::registration_bytes(channels.len(), config.producers.len(), raw_metadata_bytes)
                .ok_or_else(overflow)?;
        if control_bytes > config.memory.control_bytes {
            return Err(CaptureBuildError::Config(ConfigError::BudgetExceeded {
                resource: Resource::Control,
                required: control_bytes,
                available: config.memory.control_bytes,
            }));
        }
        let warm_record = CapturedRecord {
            receipt: CaptureReceipt {
                session_id,
                producer_id: 0,
                accepted_seq: 0,
            },
            metadata: RecordMetadata {
                channel_id: channels[0].channel_id,
                schema_id: channels[0].schema_id,
                schema_version: channels[0].schema_version,
                mono_ns: 0,
                real_ns: 0,
                source_time: None,
                level: Level::Trace,
                importance: Some(Importance::Normal),
            },
            revision,
            payload_len: 0,
        };
        let mut entries = Vec::with_capacity(config.producers.len());
        let mut endpoints = Vec::with_capacity(config.producers.len());
        for producer in &config.producers {
            let quota = &producer.small;
            let (record_write, record_read) = warm_ring(
                Self::queue_slots(producer).ok_or_else(overflow)?,
                QueuedRecord {
                    record: warm_record,
                    raw: None,
                },
            )?;
            let (byte_write, byte_read) = warm_ring(quota.slots * quota.slot_bytes, 0u8)?;
            endpoints.push(Endpoint {
                write: WriteState {
                    records: record_write,
                    bytes: byte_write,
                    sequence: 0,
                    normal_accepted: 0,
                    small_accepted: 0,
                    raw_cursor: 0,
                    sampling: vec![0; channels.len()].into_boxed_slice(),
                },
                read: ReadState {
                    records: record_read,
                    bytes: byte_read,
                    normal_consumed: 0,
                    small_consumed: 0,
                    reclaim_cursor: 0,
                    last_sequence: 0,
                },
            });
            entries.push(Entry {
                consumed: Consumed {
                    normal: AtomicUsize::new(0),
                    small: AtomicUsize::new(0),
                },
                slot_bytes: quota.slot_bytes,
                small_slots: quota.slots,
                normal_limit: match config.importance {
                    ImportancePolicy::PrioritizeImportant => quota.slots - quota.important_slots,
                    ImportancePolicy::TreatEqually => quota.slots,
                },
                raw: producer.raw.as_ref().map(RawPool::new),
            });
        }
        let entries = entries.into_boxed_slice();
        Ok(Self {
            endpoints: endpoints.into_boxed_slice(),
            core: CaptureCore {
                entries,
                channels: channels.into(),
                closing: AtomicBool::new(false),
                session_id,
                revision,
                input_reserved_bytes,
                raw_reserved_bytes,
                control_reserved_bytes: control_bytes,
                follow: None,
                memory: config.memory.clone(),
                telemetry: None,
                telemetry_epoch: 0,
                loss: None,
                updates: None,
                wall: clock::WallClock::new(),
            },
        })
    }

    /// Envelope queue length of one producer: every small slot and every raw
    /// slot at once, so neither kind takes queue room from the other.
    fn queue_slots(producer: &crate::config::ProducerQuota) -> Option<usize> {
        let raw = producer.raw.as_ref().map_or(0, |raw| raw.slots);
        producer.small.slots.checked_add(raw)
    }

    /// Concrete input reservation of one producer's ingress: small payload bytes,
    /// envelopes, shared entry, endpoints and rtrb descriptors. `None` on overflow
    /// or a layout rtrb/Vec cannot represent. Shared with the facade sizing rule so
    /// the derived budget and the actual reservation cannot diverge.
    pub(crate) fn input_entry_bytes(producer: &crate::config::ProducerQuota) -> Option<usize> {
        let slots = Self::queue_slots(producer)?;
        let bytes = producer
            .small
            .slots
            .checked_mul(producer.small.slot_bytes)?;
        // rtrb uses positions in 0..2*capacity; Vec uses an isize-sized layout.
        if slots > isize::MAX as usize / size_of::<QueuedRecord>() || bytes > isize::MAX as usize {
            return None;
        }
        slots
            .checked_mul(size_of::<QueuedRecord>())?
            .checked_add(bytes)?
            .checked_add(size_of::<Entry>())?
            .checked_add(size_of::<Endpoint>())?
            .checked_add(size_of::<rtrb::RingBuffer<QueuedRecord>>())?
            .checked_add(size_of::<rtrb::RingBuffer<u8>>())
    }

    /// Construct ingress with preallocated completion admission windows and a
    /// frozen target/route contract. All allocation occurs before producer use.
    /// Completion metadata shares the control partition with capture metadata.
    pub fn new_tracked(
        plan: &ValidatedConfig,
        session_id: u128,
        revision: u64,
        channels: &[ChannelConfig],
        routing: &RoutingConfig,
        config: CompletionConfig,
    ) -> Result<Self, CaptureBuildError> {
        let mut owner = Self::new(plan, session_id, revision, channels)?;
        let available = plan.config().memory.control_bytes - owner.core.control_reserved_bytes;
        let registry = Registry::new(
            session_id,
            revision,
            &plan.config().producers,
            channels,
            routing,
            config,
            available,
        )
        .map_err(|error| match error {
            CompletionError::Config(error) => CaptureBuildError::Config(error),
            _ => CaptureBuildError::InvalidCompletion,
        })?;
        owner.core.control_reserved_bytes += registry.reserved();
        owner.core.follow = Some(Box::new(Follow::Ledger(registry)));
        Ok(owner)
    }

    /// Reserve two runtime policy banks before lending producers. Targets, schemas,
    /// pools and worker placement remain fixed. Requires matching tracked routing.
    pub fn enable_config_updates(
        &mut self,
        routing: &RoutingConfig,
    ) -> Result<(), crate::control::config_update::ConfigUpdateError> {
        use crate::control::config_update::{ConfigUpdateError, State};
        let core = &mut self.core;
        // By number, the writing thread takes `routing` from the same plan.
        let tracked = match core.follow.as_deref() {
            Some(Follow::Ledger(registry)) => registry.matches(routing),
            Some(Follow::Numbers(_)) => true,
            None => false,
        };
        if !tracked {
            return Err(ConfigUpdateError::Untracked);
        }
        if core.updates.is_some() {
            return Ok(());
        }
        let state = State::new(
            &core.channels,
            core.entries.len(),
            routing,
            &core.memory,
            core.revision,
            core.memory.control_bytes - core.control_reserved_bytes,
        )?;
        for (id, endpoint) in self.endpoints.iter().enumerate() {
            state.consumed(id as u32, endpoint.read.last_sequence);
        }
        core.control_reserved_bytes += state.reserved();
        core.updates = Some(Box::new(state));
        Ok(())
    }

    /// Preallocate independent session loss counters before lending producers.
    /// Requires tracked target registration for exact assignment accounting.
    /// Repeated enable is idempotent; telemetry reset never resets these counters.
    pub fn enable_loss_tracking(&mut self) -> Result<(), CaptureBuildError> {
        let Some(Follow::Ledger(registry)) = self.core.follow.as_deref() else {
            return Err(CaptureBuildError::InvalidCompletion);
        };
        let targets = registry.targets.iter().map(|t| t.id).collect();
        self.count_losses(targets)
    }
    /// Follow records by number instead of the ledger, for `targets` that end
    /// them in the order they were accepted, and count their losses. The thread
    /// that writes them keeps the numbers.
    pub(crate) fn enable_numbers(&mut self, targets: Vec<u32>) -> Result<(), CaptureBuildError> {
        let core = &mut self.core;
        if core.follow.is_some() || core.loss.is_some() {
            return Err(CaptureBuildError::InvalidCompletion);
        }
        // Both reservations fit before either is made: a failure changes nothing.
        let producers = core.entries.len();
        let numbers = Progress::required(producers)
            .ok_or(CaptureBuildError::Config(ConfigError::ArithmeticOverflow))?;
        let losses = Self::loss_bytes(core, targets.len())?;
        let required = numbers
            .checked_add(losses)
            .and_then(|bytes| bytes.checked_add(core.control_reserved_bytes))
            .ok_or(CaptureBuildError::Config(ConfigError::ArithmeticOverflow))?;
        if required > core.memory.control_bytes {
            return Err(CaptureBuildError::Config(ConfigError::BudgetExceeded {
                resource: Resource::Control,
                required,
                available: core.memory.control_bytes,
            }));
        }
        core.follow = Some(Box::new(Follow::Numbers(Progress::new(producers))));
        let pools = core.entries.iter_mut().filter_map(|e| e.raw.as_mut());
        pools.for_each(RawPool::lend_returned);
        core.control_reserved_bytes += numbers;
        self.count_losses(targets)
    }
    fn loss_bytes(core: &CaptureCore, targets: usize) -> Result<usize, CaptureBuildError> {
        crate::loss::Bank::required(core.entries.len(), core.channels.len(), targets)
            .ok_or(CaptureBuildError::Config(ConfigError::ArithmeticOverflow))
    }
    fn count_losses(&mut self, targets: Vec<u32>) -> Result<(), CaptureBuildError> {
        let core = &mut self.core;
        if core.loss.is_some() {
            return Ok(());
        }
        let bytes = Self::loss_bytes(core, targets.len())?;
        let required = core
            .control_reserved_bytes
            .checked_add(bytes)
            .ok_or(CaptureBuildError::Config(ConfigError::ArithmeticOverflow))?;
        if required > core.memory.control_bytes {
            return Err(CaptureBuildError::Config(ConfigError::BudgetExceeded {
                resource: Resource::Control,
                required,
                available: core.memory.control_bytes,
            }));
        }
        let bank = std::sync::Arc::new(crate::loss::Bank::new(
            core.session_id,
            core.entries.len(),
            core.channels.iter().map(|c| c.channel_id).collect(),
            targets,
        ));
        if let Some(Follow::Ledger(registry)) = core.follow.as_deref_mut() {
            registry.loss = Some(bank.clone());
        }
        core.loss = Some(bank);
        core.control_reserved_bytes = required;
        Ok(())
    }
    /// Session loss counters, independent of optional telemetry.
    pub fn loss_tracking(&self) -> Option<crate::loss::Counters<'_>> {
        self.core
            .loss
            .as_deref()
            .map(|bank| crate::loss::Counters { bank })
    }

    /// Borrow management completion metadata; absent for untracked ingress.
    pub fn completion(&self) -> Option<Completion<'_>> {
        self.core.completion()
    }

    /// Preallocate fixed counters and 301 one-second samples in the remaining
    /// control budget. Explicit opt-in; call before lending any RT handles.
    pub fn enable_telemetry(&mut self) -> Result<(), CaptureBuildError> {
        let core = &mut self.core;
        if core.telemetry.is_some() {
            return Ok(());
        }
        let overflow = || CaptureBuildError::Config(ConfigError::ArithmeticOverflow);
        let epoch = core.telemetry_epoch.checked_add(1).ok_or_else(overflow)?;
        let bytes = crate::telemetry::Bank::required(core.entries.len()).ok_or_else(overflow)?;
        let required = core
            .control_reserved_bytes
            .checked_add(bytes)
            .ok_or_else(overflow)?;
        if required > core.memory.control_bytes {
            return Err(CaptureBuildError::Config(ConfigError::BudgetExceeded {
                resource: Resource::Control,
                required,
                available: core.memory.control_bytes,
            }));
        }
        core.telemetry = Some(Box::new(crate::telemetry::Bank::new(
            core.entries.len(),
            epoch,
        )));
        core.control_reserved_bytes = required;
        core.telemetry_epoch = epoch;
        Ok(())
    }
    /// Control bytes `new` reserves for channel/producer registration and raw
    /// pool metadata. Shared with the facade sizing so both use one formula.
    pub(crate) fn registration_bytes(
        channels: usize,
        producers: usize,
        raw_metadata: usize,
    ) -> Option<usize> {
        channels
            .checked_mul(size_of::<ChannelConfig>())?
            .checked_add(size_of::<Self>())?
            .checked_add(raw_metadata)?
            .checked_add(
                channels
                    .checked_mul(producers)?
                    .checked_mul(size_of::<u32>())?,
            )
    }
    /// Raw pool metadata bytes of one producer's raw quota (control partition).
    pub(crate) fn raw_metadata_bytes(quota: &crate::config::PoolQuota) -> Option<usize> {
        RawPool::metadata_bytes(quota)
    }
    /// Explicit management reset after capture/telemetry borrows have ended.
    /// Clears counter history without resetting capture receipt sequences.
    pub fn reset_telemetry(&mut self) -> Result<(), crate::telemetry::TelemetryError> {
        use crate::telemetry::TelemetryError;
        let core = &mut self.core;
        let bank = core.telemetry.as_mut().ok_or(TelemetryError::Disabled)?;
        let epoch = core
            .telemetry_epoch
            .checked_add(1)
            .ok_or(TelemetryError::EpochExhausted)?;
        bank.reset(epoch);
        core.telemetry_epoch = epoch;
        Ok(())
    }
    /// Fixed management observations, absent until explicit enable.
    pub fn telemetry(&self) -> Option<crate::telemetry::Telemetry<'_>> {
        self.core.telemetry()
    }

    /// Bytes reserved for concrete input arrays, queue descriptors, and endpoints.
    pub fn input_reserved_bytes(&self) -> usize {
        self.core.input_reserved_bytes
    }

    /// Physical original-payload storage, counted once including unused slots.
    pub fn raw_reserved_bytes(&self) -> usize {
        self.core.raw_reserved_bytes
    }

    /// Concrete owner, channel, and original-slot metadata reservation.
    pub fn control_reserved_bytes(&self) -> usize {
        self.core.control_reserved_bytes
    }

    /// Split into the shared registration and its unique endpoints, in producer
    /// ID order. The caller must keep `core` alive until every endpoint and every
    /// view built from them is gone, and must drop all of them on a management
    /// thread (ADR-012 §3).
    pub(crate) fn into_parts(self) -> (CaptureCore, Vec<WriteState>, Vec<ReadState>) {
        let (writes, reads) = self
            .endpoints
            .into_vec()
            .into_iter()
            .map(|Endpoint { write, read }| (write, read))
            .unzip();
        (self.core, writes, reads)
    }

    /// Lend unique producer/consumer pairs without moving their owning endpoints.
    ///
    /// Allocate/register before this call; create RT threads using scoped threads.
    /// The scope and its handles cannot escape this management borrow.
    ///
    /// ```compile_fail
    /// use dot_logger::capture::CaptureOwner;
    /// fn escape(owner: &mut CaptureOwner) {
    ///     let producer = owner.scope(|mut scope| scope.next().unwrap().0);
    ///     drop(producer);
    /// }
    /// ```
    ///
    /// ```compile_fail
    /// use dot_logger::capture::CaptureOwner;
    /// fn drop_while_borrowed(mut owner: CaptureOwner) {
    ///     owner.scope(|mut scope| {
    ///         let (producer, _) = scope.next().unwrap();
    ///         drop(owner);
    ///         drop(producer);
    ///     });
    /// }
    /// ```
    pub fn scope<R>(&mut self, callback: impl FnOnce(CaptureScope<'_>) -> R) -> R {
        callback(CaptureScope {
            core: &self.core,
            endpoints: self.endpoints.iter_mut().enumerate(),
        })
    }
}

impl CaptureCore {
    /// Offset of the wall clock to the facade's session time.
    pub(crate) fn wall(&self) -> &clock::WallClock {
        &self.wall
    }
    pub(crate) fn loss_before_submit(
        &self,
        producer: usize,
        channel: Option<u32>,
        cause: crate::loss::Cause,
    ) -> Result<(), CaptureError> {
        let _active = match self.follow.as_deref() {
            Some(Follow::Ledger(registry)) => Some(Completion { registry }.enter(producer as u32)),
            Some(Follow::Numbers(numbers)) => Some(numbers.enter(producer as u32)),
            None => None,
        };
        if self.is_closing() {
            return Err(CaptureError::Closing);
        }
        if let Some(bank) = self.loss.as_deref() {
            let index =
                channel.and_then(|id| self.channels.iter().position(|c| c.channel_id == id));
            bank.ingress(producer as u32, index, cause);
        }
        Ok(())
    }
    /// Originals the applications hold, of all producers.
    pub(crate) fn raw_loaned(&self) -> usize {
        let pools = self.entries.iter().filter_map(|e| e.raw.as_ref());
        pools.map(RawPool::loaned).sum()
    }
    pub(crate) fn is_closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }
    /// Test-only: the loss counters of a facade session.
    #[cfg(test)]
    pub(crate) fn loss_tracking(&self) -> Option<crate::loss::Counters<'_>> {
        let bank = self.loss.as_deref()?;
        Some(crate::loss::Counters { bank })
    }
    pub(crate) fn loss_bank(&self) -> Option<&std::sync::Arc<crate::loss::Bank>> {
        self.loss.as_ref()
    }
    /// Index of a registered channel.
    pub(crate) fn channel_index(&self, channel: u32) -> Option<usize> {
        self.channels.iter().position(|c| c.channel_id == channel)
    }
    pub(crate) fn output_bytes(&self) -> usize {
        self.memory.output_bytes
    }
    /// The revision the session began with.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn prove_loss_quiescent(&self) {
        if let Some(bank) = self.loss.as_deref() {
            bank.prove_quiescent();
        }
    }

    /// Number of producers, equal to the endpoint count.
    pub(crate) fn producers(&self) -> usize {
        self.entries.len()
    }

    /// Session identity shared by every receipt of this core.
    pub(crate) fn session_id(&self) -> u128 {
        self.session_id
    }

    /// RT view over one producer endpoint. Copies references only: no
    /// allocation, atomic read-modify-write or reference-count change.
    pub(crate) fn producer<'a>(&'a self, id: usize, write: &'a mut WriteState) -> Producer<'a> {
        let entry = &self.entries[id];
        Producer {
            write,
            consumed: &entry.consumed,
            channels: &self.channels,
            closing: &self.closing,
            slot_bytes: entry.slot_bytes,
            small_slots: entry.small_slots,
            normal_limit: entry.normal_limit,
            session_id: self.session_id,
            producer_id: id as u32,
            revision: self
                .updates
                .as_deref()
                .map_or(self.revision, |u| u.applied(id)),
            raw: entry.raw.as_ref(),
            completion: self.completion(),
            numbers: self.numbers(),
            telemetry: self.telemetry.as_deref().map(|bank| &bank.cells[id]),
            loss: self.loss.as_deref(),
            updates: self.updates.as_deref(),
        }
    }

    /// Management view over one producer's consumer endpoint.
    pub(crate) fn consumer<'a>(
        &'a self,
        id: usize,
        read: &'a mut ReadState,
    ) -> CaptureConsumer<'a> {
        let entry = &self.entries[id];
        CaptureConsumer {
            read,
            consumed: &entry.consumed,
            raw: entry.raw.as_ref(),
            completion: self.completion(),
            memory: &self.memory,
            small_layout: (entry.small_slots, entry.slot_bytes),
            channels: &self.channels,
            session_id: self.session_id,
            producer_id: id as u32,
            revision: self.revision,
            updates: self.updates.as_deref(),
        }
    }

    pub(crate) fn completion(&self) -> Option<Completion<'_>> {
        match self.follow.as_deref() {
            Some(Follow::Ledger(registry)) => Some(Completion { registry }),
            _ => None,
        }
    }

    /// The numbers records are followed by, without a ledger.
    pub(crate) fn numbers(&self) -> Option<&Progress> {
        match self.follow.as_deref() {
            Some(Follow::Numbers(numbers)) => Some(numbers),
            _ => None,
        }
    }

    pub(crate) fn control(&self) -> CaptureControl<'_> {
        CaptureControl {
            closing: &self.closing,
            completion: self.completion(),
            reserved: self.control_reserved_bytes,
            memory: &self.memory,
        }
    }

    pub(crate) fn telemetry(&self) -> Option<crate::telemetry::Telemetry<'_>> {
        self.telemetry
            .as_deref()
            .map(|bank| crate::telemetry::Telemetry {
                bank,
                session: self.session_id,
                revision: self.revision,
                updates: self.config_updates(),
            })
    }

    pub(crate) fn config_updates(
        &self,
    ) -> Option<crate::control::config_update::ConfigUpdates<'_>> {
        Some(crate::control::config_update::ConfigUpdates {
            state: self.updates.as_deref()?,
            registry: self.completion().map(|c| c.registry),
            closing: &self.closing,
        })
    }
}

fn warm_ring<T: Copy>(
    capacity: usize,
    value: T,
) -> Result<(rtrb::Producer<T>, rtrb::Consumer<T>), CaptureBuildError> {
    let (mut writer, mut reader) = rtrb::RingBuffer::new(capacity);
    writer
        .write_chunk_uninit(capacity)
        .map_err(|_| CaptureBuildError::InitializationFailed)?
        .fill_from_iter(std::iter::repeat_n(value, capacity));
    reader
        .read_chunk(capacity)
        .map_err(|_| CaptureBuildError::InitializationFailed)?
        .commit_all();
    Ok((writer, reader))
}

/// Management-created iterator over uniquely borrowed producer/consumer pairs.
pub struct CaptureScope<'owner> {
    core: &'owner CaptureCore,
    endpoints: std::iter::Enumerate<std::slice::IterMut<'owner, Endpoint>>,
}

impl<'owner> CaptureScope<'owner> {
    /// Borrow fixed independent loss counters from this capture session.
    pub fn loss_tracking(&self) -> Option<crate::loss::Counters<'owner>> {
        self.core
            .loss
            .as_deref()
            .map(|bank| crate::loss::Counters { bank })
    }

    /// Management observations sharing this scope's immutable registration.
    pub fn telemetry(&self) -> Option<crate::telemetry::Telemetry<'owner>> {
        self.core.telemetry()
    }
    /// Management publication handle, absent until explicit preallocation.
    pub fn config_updates(&self) -> Option<crate::control::config_update::ConfigUpdates<'owner>> {
        self.core.config_updates()
    }
    /// Management completion handle sharing the fixed capture registration.
    pub fn completion(&self) -> Option<Completion<'owner>> {
        self.core.completion()
    }

    /// Borrow the ingress close flag for a management thread.
    pub fn control(&self) -> CaptureControl<'owner> {
        self.core.control()
    }
}

impl<'owner> Iterator for CaptureScope<'owner> {
    type Item = (Producer<'owner>, CaptureConsumer<'owner>);

    fn next(&mut self) -> Option<Self::Item> {
        let core = self.core;
        self.endpoints.next().map(|(id, Endpoint { write, read })| {
            (core.producer(id, write), core.consumer(id, read))
        })
    }
}

/// Borrowed management control for ingress only, without drain/sync semantics.
#[derive(Clone, Copy)]
pub struct CaptureControl<'owner> {
    closing: &'owner AtomicBool,
    pub(crate) completion: Option<Completion<'owner>>,
    pub(crate) reserved: usize,
    pub(crate) memory: &'owner MemoryBudget,
}

impl CaptureControl<'_> {
    /// Close new admission. An overlapping call may already have been admitted.
    /// Existing records stay readable. Use ControlOwner for tracked drain/sync/closure.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }
}

/// Unique, non-cloneable RT handle. Drop only releases borrows.
///
/// ```compile_fail
/// use dot_logger::capture::Producer;
/// fn clone_handle(producer: Producer<'_>) { let _ = producer.clone(); }
/// ```
///
/// ```compile_fail
/// use dot_logger::capture::Producer;
/// fn require_sync<T: Sync>() {}
/// require_sync::<Producer<'static>>();
/// ```
pub struct Producer<'owner> {
    write: &'owner mut WriteState,
    consumed: &'owner Consumed,
    channels: &'owner [ChannelConfig],
    closing: &'owner AtomicBool,
    slot_bytes: usize,
    small_slots: usize,
    normal_limit: usize,
    session_id: u128,
    producer_id: u32,
    revision: u64,
    raw: Option<&'owner RawPool>,
    /// The ledger, or else the numbers, that follow accepted records.
    completion: Option<Completion<'owner>>,
    numbers: Option<&'owner Progress>,
    telemetry: Option<&'owner crate::telemetry::CounterCell>,
    loss: Option<&'owner crate::loss::Bank>,
    updates: Option<&'owner crate::control::config_update::State>,
}

impl<'owner> Producer<'owner> {
    /// Mark this call as running, for a shutdown that waits for it.
    fn enter(&self) -> Option<crate::completion::ActiveCall<'owner>> {
        match self.completion {
            Some(completion) => Some(completion.enter(self.producer_id)),
            None => self.numbers.map(|numbers| numbers.enter(self.producer_id)),
        }
    }
    /// Adopt a posted policy at this producer boundary. Fixed scans/stores only;
    /// the host must arrange calls on the owning worker even while it is idle.
    /// Without capture or this call, its acknowledgement stays old and later
    /// updates can remain `RevisionBusy`. Polling does not drain old records,
    /// finish completions or release raw/delivery guards. No worker is started
    /// here and no global simultaneous change is implied.
    pub fn apply_pending_config(&mut self) -> u64 {
        if let Some(state) = self.updates {
            let revision = state.boundary(self.producer_id, self.write.sequence, self.revision);
            if revision != self.revision {
                self.write.sampling.fill(0);
                self.revision = revision;
            }
        }
        self.revision
    }
    fn sampled_out(&mut self, index: usize, channel: u32, importance: Importance) -> bool {
        if importance == Importance::Important {
            return false;
        }
        let Some(state) = self.updates else {
            return false;
        };
        let Some((_, every)) = state.policy(self.revision, channel) else {
            return false;
        };
        let remaining = &mut self.write.sampling[index];
        if *remaining == 0 {
            *remaining = every - 1;
            false
        } else {
            *remaining -= 1;
            true
        }
    }
    /// Copy one small record using only preallocated storage.
    ///
    /// No clock reads, I/O, callbacks, allocation, deallocation, or retry loops.
    /// The input slice is no longer borrowed when this function returns.
    pub fn try_record_small(
        &mut self,
        metadata: RecordMetadata,
        payload: &[u8],
    ) -> Result<RecordOutcome, CaptureError> {
        let _active = self.enter();
        self.apply_pending_config();
        let index = self
            .channels
            .iter()
            .position(|c| c.channel_id == metadata.channel_id);
        let result = self.record_small_inner(metadata, payload, index);
        if let Some(bank) = self.loss {
            let cause = match result {
                Ok(RecordOutcome::Accepted(_)) => None,
                Ok(RecordOutcome::Skipped) => Some(crate::loss::Cause::Policy),
                Err(error) => Some(crate::loss::reason(error)),
            };
            if let Some(cause) = cause {
                bank.ingress(
                    self.producer_id,
                    if cause == crate::loss::Cause::InvalidInput {
                        None
                    } else {
                        index
                    },
                    cause,
                );
            }
        }
        if let Some(counter) = self.telemetry {
            match &result {
                Ok(RecordOutcome::Accepted(_)) => counter.record(0, payload.len()),
                Ok(RecordOutcome::Skipped) => counter.record(2, 0),
                Err(error) => counter.reject(*error, false),
            }
        }
        result
    }
    fn record_small_inner(
        &mut self,
        mut metadata: RecordMetadata,
        payload: &[u8],
        index: Option<usize>,
    ) -> Result<RecordOutcome, CaptureError> {
        let (importance, skip) = self.classify(&metadata, payload.len(), self.slot_bytes, index)?;
        if skip || self.sampled_out(index.unwrap_or(0), metadata.channel_id, importance) {
            return Ok(RecordOutcome::Skipped);
        }
        // Only this producer increments accepted and only its consumer
        // increments consumed. Outstanding records never exceed the quota;
        // wrapping subtraction remains valid across usize counter rollover.
        let queued = |accepted: usize, consumed: &AtomicUsize| {
            accepted.wrapping_sub(consumed.load(Ordering::Acquire))
        };
        // The queue also has room for every raw slot, so its capacity does not
        // bound small records: count them, or Important ones would take it.
        if queued(self.write.small_accepted, &self.consumed.small) >= self.small_slots
            || (importance == Importance::Normal
                && queued(self.write.normal_accepted, &self.consumed.normal) >= self.normal_limit)
        {
            return Err(CaptureError::Capacity);
        }
        let sequence = self
            .write
            .sequence
            .checked_add(1)
            .ok_or(CaptureError::SequenceExhausted)?;
        // Reserve both queues without publishing either. A byte reservation
        // failure drops an uncommitted envelope reservation, with no side effect.
        let records = self
            .write
            .records
            .write_chunk_uninit(1)
            .map_err(|_| CaptureError::Capacity)?;
        let bytes = self
            .write
            .bytes
            .write_chunk_uninit(payload.len())
            .map_err(|_| CaptureError::Capacity)?;
        let tracking = self
            .completion
            .map(|completion| {
                completion.reserve(
                    self.producer_id,
                    sequence,
                    metadata.channel_id,
                    importance,
                    self.revision,
                    self.updates,
                )
            })
            .transpose()
            .map_err(|_| CaptureError::CompletionCapacity)?;
        let receipt = CaptureReceipt {
            session_id: self.session_id,
            producer_id: self.producer_id,
            accepted_seq: sequence,
        };
        metadata.importance = Some(importance);
        bytes.fill_from_iter(payload.iter().copied());
        if let Some(tracking) = tracking {
            tracking.commit();
        } else if let Some(numbers) = self.numbers {
            numbers.accept(self.producer_id, sequence);
        }
        self.write.sequence = sequence;
        self.write.small_accepted = self.write.small_accepted.wrapping_add(1);
        if importance == Importance::Normal {
            self.write.normal_accepted = self.write.normal_accepted.wrapping_add(1);
        }
        // rtrb's Release publication of this envelope follows the byte copy.
        // The consumer acquires the envelope before reading the byte queue.
        records.fill_from_iter(std::iter::once(QueuedRecord {
            record: CapturedRecord {
                receipt,
                metadata,
                revision: self.revision,
                payload_len: payload.len(),
            },
            raw: None,
        }));
        Ok(RecordOutcome::Accepted(receipt))
    }

    fn classify(
        &self,
        metadata: &RecordMetadata,
        length: usize,
        maximum: usize,
        index: Option<usize>,
    ) -> Result<(Importance, bool), CaptureError> {
        if self.closing.load(Ordering::SeqCst) {
            return Err(CaptureError::Closing);
        }
        let channel = index
            .and_then(|i| self.channels.get(i))
            .ok_or(CaptureError::InvalidInput)?;
        if metadata.schema_id != channel.schema_id
            || metadata.schema_version != channel.schema_version
        {
            return Err(CaptureError::SchemaMismatch);
        }
        if length > maximum {
            return Err(CaptureError::TooLarge);
        }
        let importance = metadata
            .importance
            .unwrap_or_else(|| channel.importance.resolve(metadata.level));
        let minimum = self
            .updates
            .and_then(|u| u.policy(self.revision, metadata.channel_id))
            .map_or(channel.minimum_level as usize, |(level, _)| level);
        Ok((importance, (metadata.level as usize) < minimum))
    }

    /// Borrow one fixed-class original slot. At most two finite slot scans;
    /// no allocation, free, callback, I/O, waiting, or CAS retry loop.
    pub fn try_acquire(
        &mut self,
        length: usize,
        importance: Importance,
    ) -> Result<Loan<'owner>, CaptureError> {
        let _active = self.enter();
        let result = self.acquire_inner(length, importance);
        if let (Some(bank), Err(error)) = (self.loss, &result) {
            bank.acquire(self.producer_id, *error);
        }
        if let Err(error) = &result {
            if let Some(counter) = self.telemetry {
                counter.reject(*error, true);
            }
        }
        result
    }
    fn acquire_inner(
        &mut self,
        length: usize,
        importance: Importance,
    ) -> Result<Loan<'owner>, CaptureError> {
        // Loan acquisition can overlap closure just like record publication.
        // Quiescent shutdown must observe its final Loaned/return state too.
        if self.closing.load(Ordering::SeqCst) {
            return Err(CaptureError::Closing);
        }
        let pool = self.raw.ok_or(CaptureError::Unsupported)?;
        let result = pool.acquire(length, importance, &mut self.write.raw_cursor);
        #[cfg(feature = "profiling")]
        if let Err(error) = &result {
            count_acquire_refusal(pool, *error);
        }
        result
    }

    /// Submit an original without copying payload bytes. Failure or intentional
    /// omission returns the exact same loan. Pool/producer/importance mismatches
    /// are InvalidInput, checked before a filter can hide invalid ownership.
    pub fn try_record_raw(
        &mut self,
        metadata: RecordMetadata,
        loan: Loan<'owner>,
    ) -> Result<RawRecordOutcome<'owner>, RawRecordError<'owner>> {
        let _active = self.enter();
        self.apply_pending_config();
        let length = loan.len();
        let index = self
            .channels
            .iter()
            .position(|c| c.channel_id == metadata.channel_id);
        let result = self.record_raw_inner(metadata, loan, index);
        if let Some(bank) = self.loss {
            let cause = match &result {
                Ok(RawRecordOutcome::Accepted(_)) => None,
                Ok(RawRecordOutcome::Skipped(_)) => Some(crate::loss::Cause::Policy),
                Err(error) => Some(crate::loss::reason(error.reason)),
            };
            if let Some(cause) = cause {
                bank.ingress(
                    self.producer_id,
                    if cause == crate::loss::Cause::InvalidInput {
                        None
                    } else {
                        index
                    },
                    cause,
                );
            }
        }
        if let Some(counter) = self.telemetry {
            match &result {
                Ok(RawRecordOutcome::Accepted(_)) => counter.record(0, length),
                Ok(RawRecordOutcome::Skipped(_)) => counter.record(2, 0),
                Err(error) => counter.reject(error.reason, false),
            }
        }
        result
    }
    fn record_raw_inner(
        &mut self,
        mut metadata: RecordMetadata,
        loan: Loan<'owner>,
        index: Option<usize>,
    ) -> Result<RawRecordOutcome<'owner>, RawRecordError<'owner>> {
        let classify = (|| {
            let (importance, skip) = self.classify(&metadata, loan.len(), usize::MAX, index)?;
            let pool = self.raw.ok_or(CaptureError::Unsupported)?;
            if !loan.belongs_to(pool) || importance != loan.importance() {
                return Err(CaptureError::InvalidInput);
            }
            Ok((importance, skip))
        })();
        let (importance, skip) = match classify {
            Ok(value) => value,
            Err(reason) => return Err(RawRecordError { reason, loan }),
        };
        if skip || self.sampled_out(index.unwrap_or(0), metadata.channel_id, importance) {
            return Ok(RawRecordOutcome::Skipped(loan));
        }
        let Some(sequence) = self.write.sequence.checked_add(1) else {
            return Err(RawRecordError {
                reason: CaptureError::SequenceExhausted,
                loan,
            });
        };
        // No quota to check: the loan holds one of the raw slots the queue has
        // room for, and that room is free again before the slot is.
        let Ok(records) = self.write.records.write_chunk_uninit(1) else {
            crate::profiling::add(crate::profiling::Counter::RawRefusedQueue, 1);
            return Err(RawRecordError {
                reason: CaptureError::Capacity,
                loan,
            });
        };
        let tracking = match self
            .completion
            .map(|completion| {
                completion.reserve(
                    self.producer_id,
                    sequence,
                    metadata.channel_id,
                    importance,
                    self.revision,
                    self.updates,
                )
            })
            .transpose()
        {
            Ok(tracking) => tracking,
            Err(_) => {
                crate::profiling::add(crate::profiling::Counter::RawRefusedCompletion, 1);
                return Err(RawRecordError {
                    reason: CaptureError::CompletionCapacity,
                    loan,
                });
            }
        };
        let receipt = CaptureReceipt {
            session_id: self.session_id,
            producer_id: self.producer_id,
            accepted_seq: sequence,
        };
        let payload_len = loan.len();
        metadata.importance = Some(importance);
        // All fallible reservations finished. Publish ownership before the FIFO
        // envelope; there is no further failure path or payload copy here.
        let identity = loan.publish();
        if let Some(tracking) = tracking {
            tracking.commit();
        } else if let Some(numbers) = self.numbers {
            numbers.accept(self.producer_id, sequence);
        }
        self.write.sequence = sequence;
        records.fill_from_iter(std::iter::once(QueuedRecord {
            record: CapturedRecord {
                receipt,
                metadata,
                revision: self.revision,
                payload_len,
            },
            raw: Some(identity),
        }));
        Ok(RawRecordOutcome::Accepted(receipt))
    }

    /// Move this borrow into an explicitly general-path handle with deadline waits.
    pub fn into_general(self) -> GeneralProducer<'owner> {
        GeneralProducer { producer: self }
    }
}

/// Count one refused `try_acquire` and, for a full pool, where the slots are.
#[cfg(feature = "profiling")]
fn count_acquire_refusal(pool: &RawPool, error: CaptureError) {
    use crate::profiling::{Counter, add};
    if error != CaptureError::Capacity {
        add(Counter::AcquireRefusedOther, 1);
        return;
    }
    let slots = pool.snapshot();
    add(Counter::AcquireRefusedPool, 1);
    add(Counter::AcquireRefusedLoaned, slots.loaned as u64);
    add(Counter::AcquireRefusedQueued, slots.queued as u64);
    add(Counter::AcquireRefusedInUse, slots.in_use as u64);
    add(
        Counter::AcquireRefusedReturnPending,
        slots.return_pending as u64,
    );
}

/// General-path producer; its waiting API never appears on the RT handle.
pub struct GeneralProducer<'owner> {
    producer: Producer<'owner>,
}

impl GeneralProducer<'_> {
    /// Retry capacity failures until admission, closure, or monotonic deadline.
    /// Checks the deadline before every attempt, including the first.
    pub fn record_until(
        &mut self,
        metadata: RecordMetadata,
        payload: &[u8],
        deadline: Instant,
    ) -> Result<RecordOutcome, CaptureError> {
        loop {
            if self.producer.closing.load(Ordering::Acquire) {
                return Err(CaptureError::Closing);
            }
            if Instant::now() >= deadline {
                let _active = self.producer.enter();
                if self.producer.closing.load(Ordering::SeqCst) {
                    return Err(CaptureError::Closing);
                }
                if let Some(bank) = self.producer.loss {
                    let index = self
                        .producer
                        .channels
                        .iter()
                        .position(|c| c.channel_id == metadata.channel_id);
                    bank.ingress(
                        self.producer.producer_id,
                        index,
                        crate::loss::Cause::Deadline,
                    );
                }
                return Err(CaptureError::DeadlineExceeded);
            }
            match self.producer.try_record_small(metadata, payload) {
                Err(CaptureError::Capacity | CaptureError::CompletionCapacity) => {
                    std::thread::yield_now()
                }
                result => return result,
            }
        }
    }
}

/// Single borrowed management consumer, kept separate from any file I/O.
pub struct CaptureConsumer<'owner> {
    read: &'owner mut ReadState,
    consumed: &'owner Consumed,
    raw: Option<&'owner RawPool>,
    completion: Option<Completion<'owner>>,
    memory: &'owner MemoryBudget,
    small_layout: (usize, usize),
    channels: &'owner [ChannelConfig],
    session_id: u128,
    producer_id: u32,
    revision: u64,
    updates: Option<&'owner crate::control::config_update::State>,
}

pub(crate) struct CaptureRegistration<'owner> {
    pub(crate) session_id: u128,
    pub(crate) producer_id: u32,
    pub(crate) revision: u64,
    pub(crate) channels: &'owner [ChannelConfig],
    pub(crate) small_layout: (usize, usize),
    pub(crate) raw_layout: Option<(usize, usize)>,
    pub(crate) completion: Option<Completion<'owner>>,
    pub(crate) memory: &'owner MemoryBudget,
    pub(crate) updates: Option<&'owner crate::control::config_update::State>,
}

impl<'owner> CaptureConsumer<'owner> {
    /// Inspect the FIFO head without copying payloads or releasing ingress quota.
    /// Used by the management scheduler to check its record and byte budgets.
    pub fn peek(&mut self) -> Result<Option<CapturedRecord>, ReadError> {
        let Ok(records) = self.read.records.read_chunk(1) else {
            return Ok(None);
        };
        Ok(Some(queued_head(&records)?.record))
    }

    pub(crate) fn registration(&self) -> CaptureRegistration<'owner> {
        CaptureRegistration {
            session_id: self.session_id,
            producer_id: self.producer_id,
            revision: self.revision,
            channels: self.channels,
            small_layout: self.small_layout,
            raw_layout: self.raw.map(RawPool::layout),
            completion: self.completion,
            memory: self.memory,
            updates: self.updates,
        }
    }

    pub(crate) fn retain_plan(
        &self,
        revision: u64,
    ) -> Option<crate::control::config_update::PlanGuard<'owner>> {
        self.updates.and_then(|u| u.retain(revision))
    }

    /// Copy the next small or raw payload into caller-owned management storage.
    /// A short destination consumes nothing. For raw no-copy access, use try_take_raw.
    pub fn try_read(
        &mut self,
        destination: &mut [u8],
    ) -> Result<Option<CapturedRecord>, ReadError> {
        let Ok(records) = self.read.records.read_chunk(1) else {
            return Ok(None);
        };
        let queued = queued_head(&records)?;
        let record = queued.record;
        if destination.len() < record.payload_len {
            return Err(ReadError::BufferTooSmall(record.payload_len));
        }
        // Kept until the envelope is returned: a slot freed first could be
        // queued again while this entry still takes its queue room.
        let mut original = None;
        if let Some(identity) = queued.raw {
            let raw = self
                .raw
                .and_then(|pool| pool.take(identity, record))
                .ok_or(ReadError::InconsistentQueue)?;
            destination[..record.payload_len].copy_from_slice(raw.payload());
            original = Some(raw);
        } else {
            let bytes = self
                .read
                .bytes
                .read_chunk(record.payload_len)
                .map_err(|_| ReadError::InconsistentQueue)?;
            let (first, second) = bytes.as_slices();
            destination[..first.len()].copy_from_slice(first);
            destination[first.len()..record.payload_len].copy_from_slice(second);
            bytes.commit_all();
        }
        // Return bytes before the envelope, then release the ingress quota.
        records.commit_all();
        drop(original);
        release(self.read, self.consumed, queued);
        if let Some(u) = self.updates {
            u.consumed(self.producer_id, record.receipt.accepted_seq);
        }
        Ok(Some(record))
    }

    /// Retain the next raw original without copying its bytes. A small record at
    /// the head returns PayloadKindMismatch and remains queued, preserving FIFO.
    pub fn try_take_raw(&mut self) -> Result<Option<RawRecord<'owner>>, ReadError> {
        let Ok(records) = self.read.records.read_chunk(1) else {
            return Ok(None);
        };
        let queued = queued_head(&records)?;
        let identity = queued.raw.ok_or(ReadError::PayloadKindMismatch)?;
        let mut raw = self
            .raw
            .and_then(|pool| pool.take(identity, queued.record))
            .ok_or(ReadError::InconsistentQueue)?;
        raw.plan_guard = self.updates.and_then(|u| u.retain(queued.record.revision));
        records.commit_all();
        release(self.read, self.consumed, queued);
        if let Some(u) = self.updates {
            u.consumed(self.producer_id, queued.record.receipt.accepted_seq);
        }
        Ok(Some(raw))
    }

    /// Show `each` the next records, as many as `room` allows and until it
    /// returns `false`, without moving them; `joined` holds a small payload that wraps around the ring's end.
    pub(crate) fn read_batch(
        &mut self,
        room: &mut Room,
        joined: &mut Vec<u8>,
        mut each: impl FnMut(CapturedRecord, &[u8]) -> bool,
    ) -> Result<Taken, ReadError> {
        let broken = |_| ReadError::InconsistentQueue;
        let count = self.read.records.slots().min(room.records);
        let records = self.read.records.read_chunk(count).map_err(broken)?;
        // Published before the envelopes: at least their payloads are here.
        let available = self.read.bytes.slots();
        let bytes = self.read.bytes.read_chunk(available).map_err(broken)?;
        let (head, tail) = bytes.as_slices();
        let mut taken = Taken {
            records: 0,
            bytes: 0,
            normal: 0,
            last: self.read.last_sequence,
        };
        let (first, second) = records.as_slices();
        for queued in first.iter().chain(second) {
            let record = queued.record;
            if room.bytes == 0 || (queued.raw.is_some() && room.raw == 0) {
                break;
            }
            // The numbers that follow records count on it.
            if Some(record.receipt.accepted_seq) != taken.last.checked_add(1) {
                return Err(ReadError::InconsistentQueue);
            }
            taken.records += 1;
            taken.last = record.receipt.accepted_seq;
            room.records -= 1;
            room.bytes = room.bytes.saturating_sub(record.payload_len);
            if let Some(identity) = queued.raw {
                let original = self
                    .raw
                    .and_then(|pool| pool.take(identity, record))
                    .ok_or(ReadError::InconsistentQueue)?;
                room.raw -= 1;
                let more = each(record, original.payload());
                original.put_back();
                if !more {
                    break;
                }
                continue;
            }
            let (from, to) = (taken.bytes, taken.bytes + record.payload_len);
            if to > available {
                return Err(ReadError::InconsistentQueue);
            }
            let payload = if to <= head.len() {
                &head[from..to]
            } else if from >= head.len() {
                &tail[from - head.len()..to - head.len()]
            } else {
                joined.clear();
                joined.extend_from_slice(&head[from..]);
                joined.extend_from_slice(&tail[..to - head.len()]);
                &joined[..]
            };
            let more = each(record, payload);
            taken.bytes = to;
            taken.normal += usize::from(record.metadata.importance == Some(Importance::Normal));
            if !more {
                break;
            }
        }
        Ok(taken)
    }
    /// Give the room of a read batch back. Call it after its records ended: a
    /// configuration change takes a released record for ended.
    pub(crate) fn release_batch(&mut self, taken: Taken) -> Result<(), ReadError> {
        let broken = |_| ReadError::InconsistentQueue;
        // Bytes before the envelopes, then the ingress quota.
        let bytes = self.read.bytes.read_chunk(taken.bytes).map_err(broken)?;
        bytes.commit_all();
        let mut small = taken.records;
        if let Some(pool) = self.raw {
            // The queue has room for every slot only if a record's room is free
            // before its original can be taken again.
            let mut originals = [None; 32];
            let mut left = taken.records;
            while left > 0 {
                let count = left.min(originals.len());
                let records = self.read.records.read_chunk(count).map_err(broken)?;
                let (first, second) = records.as_slices();
                for (original, queued) in originals.iter_mut().zip(first.iter().chain(second)) {
                    *original = queued.raw;
                }
                records.commit_all();
                for identity in originals[..count].iter().flatten() {
                    if !pool.give_back(*identity) {
                        return Err(ReadError::InconsistentQueue);
                    }
                    small -= 1;
                }
                left -= count;
            }
        } else {
            let records = self.read.records.read_chunk(taken.records);
            records.map_err(broken)?.commit_all();
        }
        let read = &mut *self.read;
        read.last_sequence = taken.last;
        read.normal_consumed = read.normal_consumed.wrapping_add(taken.normal);
        read.small_consumed = read.small_consumed.wrapping_add(small);
        let Consumed { normal, small } = self.consumed;
        normal.store(read.normal_consumed, Ordering::Release);
        small.store(read.small_consumed, Ordering::Release);
        if let Some(u) = self.updates {
            u.consumed(self.producer_id, taken.last);
        }
        Ok(())
    }
    /// The first `count` records in the ring, or as many as wait, without their
    /// payloads.
    pub(crate) fn each_waiting(&mut self, count: usize, mut each: impl FnMut(&CapturedRecord)) {
        let count = self.read.records.slots().min(count);
        if let Ok(records) = self.read.records.read_chunk(count) {
            let (first, second) = records.as_slices();
            for queued in first.iter().chain(second) {
                each(&queued.record);
            }
        }
    }
    /// How many of the records from place `seen` up to `waiting` are originals.
    pub(crate) fn raw_waiting(&mut self, seen: usize, waiting: usize) -> usize {
        let Ok(records) = self.read.records.read_chunk(waiting) else {
            return 0;
        };
        let (first, second) = records.as_slices();
        let tail = second.get(seen.saturating_sub(first.len())..);
        let news = first.get(seen..).unwrap_or_default().iter();
        let news = news.chain(tail.unwrap_or_default());
        news.filter(|queued| queued.raw.is_some()).count()
    }
    /// The last record whose room was given back.
    pub(crate) fn last_released(&self) -> u64 {
        self.read.last_sequence
    }

    pub(crate) fn pending_len(&mut self) -> usize {
        self.read.records.slots()
    }

    /// Sample raw slot lifecycle counts in the management path.
    pub fn raw_snapshot(&self) -> Option<PoolSnapshot> {
        self.raw.map(RawPool::snapshot)
    }

    /// Inspect at most limit raw slots, advancing a fair round-robin cursor.
    /// Notification absence/fullness never prevents the authoritative scan.
    pub fn reclaim_raw(&mut self, limit: usize) -> ReclaimReport {
        self.raw
            .map(|pool| pool.reclaim(limit, &mut self.read.reclaim_cursor))
            .unwrap_or_default()
    }
}

fn queued_head(
    records: &rtrb::chunks::ReadChunk<'_, QueuedRecord>,
) -> Result<QueuedRecord, ReadError> {
    let (first, second) = records.as_slices();
    first
        .iter()
        .chain(second)
        .next()
        .copied()
        .ok_or(ReadError::InconsistentQueue)
}

/// Account one consumed envelope; a small record returns its ingress quota.
fn release(read: &mut ReadState, consumed: &Consumed, queued: QueuedRecord) {
    read.last_sequence = queued.record.receipt.accepted_seq;
    if queued.raw.is_some() {
        return;
    }
    if queued.record.metadata.importance == Some(Importance::Normal) {
        read.normal_consumed = read.normal_consumed.wrapping_add(1);
        consumed
            .normal
            .store(read.normal_consumed, Ordering::Release);
    }
    read.small_consumed = read.small_consumed.wrapping_add(1);
    consumed.small.store(read.small_consumed, Ordering::Release);
}
