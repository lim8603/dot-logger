//! Internal output model (MS-013 §5.2, TASK-049 S2): every declared output
//! is a name plus a kind. Only file outputs exist today; the network output
//! kind arrives with TASK-050. Nothing here is public.

use super::Retention;
use std::path::PathBuf;

/// What an output is and what it needs at start.
#[derive(Clone, Debug)]
pub(crate) enum OutputKind {
    /// A tracked core target writing segments below `directory`.
    File {
        directory: PathBuf,
        retention: Retention,
    },
}

/// One declared output, in declaration order.
#[derive(Clone, Debug)]
pub(crate) struct OutputSpec {
    /// Explicit name; `None` until named declarations arrive (TASK-050).
    #[allow(dead_code)]
    pub(crate) name: Option<String>,
    pub(crate) kind: OutputKind,
}

/// Declared outputs. File outputs keep their own declaration order: their
/// index is the `ChannelOptions::outputs` index and the core target ID − 1.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outputs(Vec<OutputSpec>);

impl Outputs {
    pub(crate) fn push_file(&mut self, directory: PathBuf, retention: Retention) {
        self.0.push(OutputSpec {
            name: None,
            kind: OutputKind::File {
                directory,
                retention,
            },
        });
    }
    /// File outputs in their declaration order.
    pub(crate) fn files(&self) -> impl Iterator<Item = (&PathBuf, Retention)> + '_ {
        self.0.iter().map(|o| match &o.kind {
            OutputKind::File {
                directory,
                retention,
            } => (directory, *retention),
        })
    }
    pub(crate) fn file_count(&self) -> usize {
        self.files().count()
    }
    /// No output of any kind was declared.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
