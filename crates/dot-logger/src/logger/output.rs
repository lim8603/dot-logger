//! Output model (MS-013 §5.2, TASK-049 S2, TASK-050 S1): every declared
//! output is an optional name plus a kind. File outputs are tracked core
//! targets; the network output is the route copy observer (API §25.2).

use super::{Retention, StartError, ValueSource};
use std::path::PathBuf;

/// What an output is and what it needs at start.
pub(crate) enum OutputKind {
    /// A tracked core target writing segments below `directory`.
    File {
        directory: PathBuf,
        retention: Retention,
    },
    /// The copy observer and its server (at most one, H4).
    #[cfg(feature = "remote")]
    Network(Box<NetworkOutput>),
}

/// One declared output, in declaration order.
pub(crate) struct OutputSpec {
    /// Explicit name from `file_output_named`/`network_output`.
    pub(crate) name: Option<String>,
    pub(crate) kind: OutputKind,
    /// Who declared it (API §25.3 `PlanSources`).
    pub(crate) source: ValueSource,
}

impl OutputSpec {
    pub(crate) fn file(name: Option<String>, directory: PathBuf, retention: Retention) -> Self {
        Self {
            name,
            kind: OutputKind::File {
                directory,
                retention,
            },
            source: ValueSource::Code,
        }
    }
    #[cfg(feature = "remote")]
    pub(crate) fn network(name: String, output: NetworkOutput) -> Self {
        Self {
            name: Some(name),
            kind: OutputKind::Network(Box::new(output)),
            source: ValueSource::Code,
        }
    }
}

/// Declared outputs. File outputs keep their own declaration order: their
/// index is the `ChannelOptions::outputs` index and the core target ID − 1.
#[derive(Default)]
pub(crate) struct Outputs(Vec<OutputSpec>);

/// Where one channel's records go: core file target IDs (1-based) and
/// whether the network output observes them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Selection {
    pub(crate) targets: Vec<u32>,
    pub(crate) observe: bool,
}

impl Selection {
    /// File targets only, no observation.
    #[cfg(test)]
    pub(crate) fn files(targets: Vec<u32>) -> Self {
        Self {
            targets,
            observe: false,
        }
    }
}

impl Outputs {
    pub(crate) fn push(&mut self, spec: OutputSpec) {
        self.0.push(spec);
    }
    /// Replace every declared output (a `config()` with outputs, H7).
    pub(crate) fn replace(&mut self, specs: Vec<OutputSpec>) {
        self.0 = specs;
    }
    /// `PlanSources` keys in declaration order: the name, or `file#<N>` with
    /// `N` the file index for an unnamed file output (API §25.3, RV-320).
    pub(crate) fn sources(&self) -> Vec<(String, ValueSource)> {
        let mut file = 0usize;
        self.0
            .iter()
            .map(|o| {
                let is_file = matches!(o.kind, OutputKind::File { .. });
                let key = match &o.name {
                    Some(name) => format!("output.{name}"),
                    None => format!("output.file#{file}"),
                };
                file += usize::from(is_file);
                (key, o.source)
            })
            .collect()
    }
    /// File outputs in their declaration order.
    #[cfg_attr(not(feature = "remote"), allow(clippy::unnecessary_filter_map))]
    pub(crate) fn files(&self) -> impl Iterator<Item = (&PathBuf, Retention)> + '_ {
        self.0.iter().filter_map(|o| match &o.kind {
            OutputKind::File {
                directory,
                retention,
            } => Some((directory, *retention)),
            #[cfg(feature = "remote")]
            OutputKind::Network(_) => None,
        })
    }
    pub(crate) fn file_count(&self) -> usize {
        self.files().count()
    }
    /// Network outputs in declaration order (0.2 accepts at most one).
    #[cfg(feature = "remote")]
    pub(crate) fn networks(&self) -> impl Iterator<Item = &NetworkOutput> + '_ {
        self.0.iter().filter_map(|o| match &o.kind {
            OutputKind::Network(n) => Some(&**n),
            OutputKind::File { .. } => None,
        })
    }
    /// Name and initial switch state of the network output.
    #[cfg(feature = "remote")]
    pub(crate) fn network_switch(&self) -> Option<(String, bool)> {
        self.0.iter().find_map(|o| match (&o.kind, &o.name) {
            (OutputKind::Network(n), Some(name)) => Some((name.clone(), n.enabled)),
            _ => None,
        })
    }
    #[cfg(feature = "remote")]
    pub(crate) fn take_network(&mut self) -> Option<NetworkOutput> {
        let at = self
            .0
            .iter()
            .position(|o| matches!(o.kind, OutputKind::Network(_)))?;
        match self.0.remove(at).kind {
            OutputKind::Network(n) => Some(*n),
            OutputKind::File { .. } => None,
        }
    }
    pub(crate) fn has_network(&self) -> bool {
        #[cfg(feature = "remote")]
        {
            self.networks().next().is_some()
        }
        #[cfg(not(feature = "remote"))]
        {
            false
        }
    }
    /// No output of any kind was declared.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Names are optional, but a given name is non-empty, free of `#` (the
    /// automatic name form, API §25.3) and unique among outputs
    /// (`StartError::Duplicate`).
    pub(crate) fn names_valid(&self) -> bool {
        let names: Vec<&str> = self.0.iter().filter_map(|o| o.name.as_deref()).collect();
        !names
            .iter()
            .enumerate()
            .any(|(i, n)| n.is_empty() || n.contains('#') || names[..i].contains(n))
    }

    /// Route of one channel (API §25.2, H5). Without a selection a channel
    /// goes to every file output, or to every output when there is none.
    /// Indices name file outputs only; names name any kind. A channel uses
    /// one of the two, and the selection is non-empty without repeats.
    pub(crate) fn select(
        &self,
        indices: Option<&[usize]>,
        names: Option<&[String]>,
    ) -> Result<Selection, StartError> {
        let files = u32::try_from(self.file_count()).map_err(|_| StartError::InvalidOutputs)?;
        match (indices, names) {
            (None, None) if files > 0 => Ok(Selection {
                targets: (1..=files).collect(),
                observe: false,
            }),
            (None, None) => Ok(Selection {
                targets: Vec::new(),
                observe: self.has_network(),
            }),
            (Some(indices), None) => {
                if indices.is_empty()
                    || indices
                        .iter()
                        .enumerate()
                        .any(|(i, o)| *o >= files as usize || indices[..i].contains(o))
                {
                    return Err(StartError::InvalidOutputs);
                }
                let targets = indices
                    .iter()
                    .map(|&o| u32::try_from(o + 1).map_err(|_| StartError::InvalidOutputs))
                    .collect::<Result<_, _>>()?;
                Ok(Selection {
                    targets,
                    observe: false,
                })
            }
            (None, Some(names)) => {
                if names.is_empty()
                    || names
                        .iter()
                        .enumerate()
                        .any(|(i, n)| names[..i].contains(n))
                {
                    return Err(StartError::InvalidOutputs);
                }
                let mut selection = Selection::default();
                for name in names {
                    let mut file = 0u32;
                    let mut found = false;
                    for output in &self.0 {
                        let is_file = matches!(output.kind, OutputKind::File { .. });
                        if is_file {
                            file += 1;
                        }
                        if output.name.as_deref() != Some(name.as_str()) {
                            continue;
                        }
                        found = true;
                        if is_file {
                            selection.targets.push(file);
                        } else {
                            selection.observe = true;
                        }
                        break;
                    }
                    if !found {
                        return Err(StartError::InvalidOutputs);
                    }
                }
                Ok(selection)
            }
            (Some(_), Some(_)) => Err(StartError::InvalidOutputs),
        }
    }
}

/// A network output (API §25.2): subscribers of its server receive copies of
/// the records routed to it. It is a copy observer of the routes, never a
/// completion target, so it cannot delay or fail file recording. The server
/// also answers management requests, as [`LoggerBuilder::remote`] does.
///
/// [`LoggerBuilder::remote`]: super::LoggerBuilder::remote
#[cfg(feature = "remote")]
pub struct NetworkOutput {
    pub(crate) server: crate::adapters::remote::ServerConfig,
    pub(crate) limits: Option<crate::adapters::remote::RemoteLimits>,
    pub(crate) window: Option<(usize, usize)>,
    pub(crate) ring: Option<(usize, usize)>,
    pub(crate) copy_bytes_per_turn: Option<usize>,
    pub(crate) enabled: bool,
    pub(crate) loss_file: Option<(std::path::PathBuf, u64)>,
}

#[cfg(feature = "remote")]
impl NetworkOutput {
    /// Serve `server` (`enabled` must be true; loopback-only unless TLS and
    /// tokens are set, as `ServerConfig::validate` requires). Limits, ring and
    /// copy budget default as described on each method.
    pub fn new(server: crate::adapters::remote::ServerConfig) -> Self {
        Self {
            server,
            limits: None,
            window: None,
            ring: None,
            copy_bytes_per_turn: None,
            enabled: true,
            loss_file: None,
        }
    }
    /// Explicit connection and subscription limits. Default: the limits
    /// [`LoggerBuilder::remote`](super::LoggerBuilder::remote) derives from
    /// the writer quotas (API §18.11).
    pub fn limits(mut self, limits: crate::adapters::remote::RemoteLimits) -> Self {
        self.limits = Some(limits);
        self
    }
    /// Subscription window: each subscription may hold at most `records`
    /// records and `bytes` payload bytes not yet acknowledged
    /// (`subscription_records`, `subscription_bytes`). Replaces only these
    /// two values of the limits in use — the derived defaults or
    /// [`limits`](Self::limits), in either call order — and the copy ring
    /// follows unless [`ring`](Self::ring) is set. Use it to trade throughput
    /// for memory: the derived default admits 128 records of up to 64 KiB
    /// (8 MiB) per subscription. A window has to last longer than the pauses
    /// of either side: at 73,500 records/s, 128 records last 1.7 ms and 256
    /// last 3.5 ms. The subscriber must ask for a larger one as well
    /// (`ReceiverConfig::records`). `records` ≥ 1 and `bytes` ≥ the record
    /// limit (`record_bytes`), or [`StartError::InvalidBudget`].
    pub fn window(mut self, records: usize, bytes: usize) -> Self {
        self.window = Some((records, bytes));
        self
    }
    /// Size of the copy ring between the dispatcher and the network thread:
    /// `records` entries and `bytes` payload bytes. A full ring drops the
    /// network copy (`ring_full`), never the file record. Default: one
    /// subscription's window (`subscription_records`, `subscription_bytes`).
    /// `records` ≥ 1 and `bytes` ≥ the largest writer slot, or
    /// [`StartError::InvalidBudget`].
    pub fn ring(mut self, records: usize, bytes: usize) -> Self {
        self.ring = Some((records, bytes));
        self
    }
    /// Payload bytes copied per dispatcher turn; beyond it only the network
    /// copy of a record is dropped (`copy_budget_dropped`). Default: the
    /// routing turn's byte budget. At least the largest writer slot, or
    /// [`StartError::InvalidBudget`].
    pub fn copy_bytes_per_turn(mut self, bytes: usize) -> Self {
        self.copy_bytes_per_turn = Some(bytes);
        self
    }
    /// Initial state of the transmit switch. Default: on.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Also keep a local summary of network losses at `path` (an explicit
    /// disk write; off by default). Each line is one time interval of one
    /// loss cause — `{start_unix_ns, end_unix_ns, cause, subscription,
    /// records, bytes}`, JSON Lines after a header line — sampled every
    /// 10 ms from the same counters as [`Health`](super::Health), each
    /// sample as of one publication of every counter, from zero at the
    /// logger's start. At most 1,024 intervals per second (more are merged
    /// into one of their cause, keeping every count, and counted
    /// `loss_file_coarsened`) wait in a four-second queue for a dedicated
    /// writer thread (a full queue drops them, `loss_file_dropped`). Past
    /// `max_bytes` the file is renamed to `<path>.1` (replacing it) and a
    /// new one starts; an existing file is renamed the same way at start. A
    /// write error stops the summary and reports
    /// `Degradation::OutputLosing`. `max_bytes` ≥ 1,024, or
    /// [`StartError::InvalidBudget`](super::StartError::InvalidBudget); a
    /// file that cannot be created fails `start()` with `StartError::Io`.
    pub fn loss_file(mut self, path: impl Into<std::path::PathBuf>, max_bytes: u64) -> Self {
        self.loss_file = Some((path.into(), max_bytes));
        self
    }
}

#[cfg(feature = "remote")]
impl std::fmt::Debug for NetworkOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The server configuration holds credentials; leave it out.
        f.debug_struct("NetworkOutput")
            .field("limits", &self.limits)
            .field("window", &self.window)
            .field("ring", &self.ring)
            .field("copy_bytes_per_turn", &self.copy_bytes_per_turn)
            .field("enabled", &self.enabled)
            .field("loss_file", &self.loss_file)
            .finish_non_exhaustive()
    }
}
