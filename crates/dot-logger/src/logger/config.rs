//! The configuration type shared by code and option files (TASK-051, API
//! §25.3, ADR-018): [`LoggerConfig`] carries outputs, channel policies,
//! writer quotas and budget fields; [`LoggerBuilder::config`] merges it with
//! the code declarations in call order, and [`LoggerBuilder::explain`]
//! reports where each value came from.
//!
//! [`LoggerBuilder::config`]: super::LoggerBuilder::config
//! [`LoggerBuilder::explain`]: super::LoggerBuilder::explain

use super::output::{OutputKind, OutputSpec};
use super::{Budget, ChannelOptions, Retention, WriterQuota};
use std::fmt;
use std::path::Path;

/// Outputs, channel policies, writer quotas and budget fields to merge into
/// a [`LoggerBuilder`](super::LoggerBuilder) with
/// [`config`](super::LoggerBuilder::config) (API §25.3).
///
/// Code still registers channel types and writer names; a configuration
/// only assigns values to them. Applied in call order with the code
/// declarations:
///
/// - **Outputs** are replaced as a whole: a configuration with at least one
///   output replaces every output declared before it; one without keeps
///   them. Outputs declared in code afterwards are appended. Once outputs
///   were replaced, a channel whose final selection uses numeric indices
///   ([`ChannelOptions::outputs`]) is rejected; select by name instead.
/// - **Channel policies** assign the output selection, `minimum` and
///   `important_from` separately: a later assignment overrides only the
///   fields it sets. A selection by index inside a configuration is
///   rejected ([`StartError::InvalidOutputs`]).
/// - **Writer quotas** replace the earlier quota of that writer;
///   [`writer`](super::LoggerBuilder::writer) only registers the name.
/// - **Budget** fields a [`Budget`] sets override the earlier ones.
///
/// A topic or writer that code never registers rejects `start()`, `plan()`
/// and `explain()` with [`StartError::Undeclared`]. There is no `Clone`:
/// a network output owns its credentials.
///
/// [`StartError::InvalidOutputs`]: super::StartError::InvalidOutputs
/// [`StartError::Undeclared`]: super::StartError::Undeclared
#[derive(Default)]
pub struct LoggerConfig {
    pub(crate) budget: Option<Budget>,
    pub(crate) outputs: Vec<OutputSpec>,
    pub(crate) channels: Vec<(String, ChannelOptions)>,
    pub(crate) writer_quotas: Vec<(String, WriterQuota)>,
}

impl LoggerConfig {
    /// An empty configuration: merging it changes nothing.
    pub fn new() -> Self {
        Self::default()
    }
    /// Budget fields; only the fields `budget` sets are merged.
    pub fn budget(mut self, budget: Budget) -> Self {
        match &mut self.budget {
            Some(earlier) => earlier.merge(&budget),
            None => self.budget = Some(budget),
        }
        self
    }
    /// A named file output below an existing directory. Names are required
    /// here: unnamed outputs cannot be referenced.
    pub fn file_output(
        mut self,
        name: &str,
        directory: impl AsRef<Path>,
        retention: Retention,
    ) -> Self {
        self.outputs.push(OutputSpec::file(
            Some(name.to_owned()),
            directory.as_ref().to_path_buf(),
            retention,
        ));
        self
    }
    /// The network output `name` (API §25.2).
    #[cfg(feature = "remote")]
    pub fn network_output(mut self, name: &str, output: super::NetworkOutput) -> Self {
        self.outputs
            .push(OutputSpec::network(name.to_owned(), output));
        self
    }
    /// Policy of the channel `topic`: the fields `options` sets. Select
    /// outputs by name only.
    pub fn channel(mut self, topic: &str, options: ChannelOptions) -> Self {
        self.channels.push((topic.to_owned(), options));
        self
    }
    /// Quota of the writer `name`.
    pub fn writer_quota(mut self, name: &str, quota: WriterQuota) -> Self {
        self.writer_quotas.push((name.to_owned(), quota));
        self
    }
}

impl fmt::Debug for LoggerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Credentials stay out (API §25.3): a network output shows its
        // settings, token count and whether TLS is set, never their values.
        struct Outputs<'a>(&'a [OutputSpec]);
        impl fmt::Debug for Outputs<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut list = f.debug_list();
                for output in self.0 {
                    match &output.kind {
                        OutputKind::File {
                            directory,
                            retention,
                        } => list.entry(&(output.name.as_deref(), "file", directory, retention)),
                        #[cfg(feature = "remote")]
                        OutputKind::Network(network) => list.entry(&(
                            output.name.as_deref(),
                            "network",
                            network,
                            ("tokens", network.server.tokens.len()),
                            ("tls", network.server.tls.is_some()),
                        )),
                    };
                }
                list.finish()
            }
        }
        f.debug_struct("LoggerConfig")
            .field("budget", &self.budget)
            .field("outputs", &Outputs(&self.outputs))
            .field("channels", &self.channels)
            .field("writer_quotas", &self.writer_quotas)
            .finish()
    }
}

/// Where a configured value came from, from
/// [`LoggerBuilder::explain`](super::LoggerBuilder::explain).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ValueSource {
    /// A code declaration on the builder.
    Code,
    /// The `call`-th [`config`](super::LoggerBuilder::config) call, from 0.
    Config {
        /// Index of the `config` call.
        call: usize,
    },
    /// Filled by the preset ([`LoggerBuilder::preset`](super::LoggerBuilder::preset)).
    Preset,
    /// Nobody set it: the facade default, or for a writer quota the
    /// budget's default quota.
    Default,
    /// A facade rule decided it: `sync_every` is zero without a file output
    /// (a given value is reported as `PlanWarning::Unused`).
    Derived,
}

/// The source of every configured value (API §25.3), from
/// [`LoggerBuilder::explain`](super::LoggerBuilder::explain).
///
/// Keys, always all present and in this order: `budget.<field>` for
/// `memory`, `sync_every`, `drop_deadline`, `writer_quota`, `io_threads`,
/// `batching`, `idle_wait`, `worker_cpus`, `sync_ahead`; `output.<name>` in final output
/// order (an unnamed file output is `output.file#<N>`, `N` its file index);
/// `channel.<topic>.outputs`, `.minimum`, `.important_from` in channel
/// registration order; `writer.<name>.quota` in writer registration order.
/// Names are joined unescaped.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PlanSources {
    pub(crate) entries: Vec<(String, ValueSource)>,
}

impl PlanSources {
    /// Every key with its source, in the documented order.
    pub fn entries(&self) -> &[(String, ValueSource)] {
        &self.entries
    }
    /// The source of one key, compared as a whole string.
    pub fn get(&self, key: &str) -> Option<ValueSource> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, source)| *source)
    }
}
