//! TOML option files for [`LoggerConfig`] (TASK-051 S2, API §25.3,
//! ADR-018): schema version 1, read in four steps — read (1 MiB), parse,
//! schema, then secrets — so that a document with any schema error, or an
//! output kind this build does not support, never touches a secret.
//!
//! The schema is walked by hand over the spanned document: keys are taken in
//! document order, a literal secret is reported before an unknown key of the
//! same table, and a TOML value of the wrong kind (`Type`) is told apart from
//! a string with wrong contents (`InvalidValue`).

use super::config::LoggerConfig;
use super::output::OutputSpec;
use super::{Budget, ChannelOptions, EventWindow, Level, Retention, WriterQuota};
use crate::platform::Requirement;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// Largest option file, in bytes.
const LIMIT: usize = 1024 * 1024;
/// Largest TLS certificate or key file (`TlsIdentity::new`).
#[cfg(feature = "remote")]
const TLS_LIMIT: usize = 64 * 1024;
/// Largest token file: 256 token bytes and a CRLF.
#[cfg(feature = "remote")]
const TOKEN_FILE_LIMIT: usize = 258;
/// File-only counts (API §25.3 「개수 상한」).
const MAX_OUTPUTS: usize = 64;
const MAX_ENTRIES: usize = 4096;
const MAX_CPUS: usize = 1024;
const MAX_NAMES: usize = 64;
#[cfg(feature = "remote")]
const MAX_TOKENS: usize = 16;
/// Keys refused as literal secrets where fixed schema keys live.
const SECRET_KEYS: [&str; 7] = [
    "token",
    "value",
    "secret",
    "password",
    "private_key",
    "tls_key",
    "tls_cert",
];

/// Why an option file was refused (API §25.3): what kind of problem and
/// where, never the text, a value, a path or a variable name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ConfigFileError {
    /// What is wrong.
    pub kind: ConfigFileErrorKind,
    /// 1-based line of the offending key or value, when known.
    pub line: Option<u32>,
    /// 1-based column in characters (Unicode scalar values), when known.
    pub column: Option<u32>,
}

/// What is wrong with an option file (API §25.3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ConfigFileErrorKind {
    /// The file could not be read.
    Io(std::io::ErrorKind),
    /// The document is larger than 1 MiB.
    TooLarge,
    /// Not valid TOML (duplicate keys included) or not UTF-8.
    Syntax,
    /// A key schema version 1 does not have.
    UnknownKey,
    /// `version` is not the integer 1.
    Version,
    /// A required key, or one of a required pair, is absent.
    MissingKey,
    /// A TOML value of the wrong kind (for example a float where a size is
    /// expected, or a bare integer where a duration is).
    Type,
    /// A value of the right kind with wrong contents: size or duration text,
    /// an address, a range, a count above its limit, two exclusive keys, or
    /// the contents of a secret.
    InvalidValue,
    /// A secret written into the file; give an `env` or `path` instead.
    SecretValue,
    /// A secret reference could not be read (variable unset, file unreadable).
    SecretUnavailable,
    /// A relative path without a base directory.
    RelativePath,
    /// An output name, or a name referencing one, contains `#`.
    ReservedName,
    /// An output kind this build does not support (`network` without the
    /// `remote` feature).
    Unsupported,
}

impl fmt::Display for ConfigFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "option file refused: {:?}", self.kind)?;
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(f, " at line {line}, column {column}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ConfigFileError {}

/// An error at a byte offset of the document, before it becomes a position.
struct Fail {
    kind: ConfigFileErrorKind,
    at: Option<usize>,
}

type Result<T> = std::result::Result<T, Fail>;

fn fail<T>(kind: ConfigFileErrorKind, at: usize) -> Result<T> {
    Err(Fail { kind, at: Some(at) })
}

impl Fail {
    /// Line and column (characters) of `at` in `text`.
    fn locate(self, text: &str) -> ConfigFileError {
        let (line, column) = match self.at.and_then(|at| text.get(..at)) {
            Some(before) => {
                let line = before.matches('\n').count() + 1;
                let start = before.rfind('\n').map_or(0, |i| i + 1);
                let column = before[start..].chars().count() + 1;
                (u32::try_from(line).ok(), u32::try_from(column).ok())
            }
            None => (None, None),
        };
        ConfigFileError {
            kind: self.kind,
            line,
            column,
        }
    }
}

impl LoggerConfig {
    /// Read a TOML option file (schema version 1, at most 1 MiB). Relative
    /// paths in it are relative to the file's directory. Errors name a kind
    /// and a position only.
    pub fn from_toml_path(path: impl AsRef<Path>) -> std::result::Result<Self, ConfigFileError> {
        let path = path.as_ref();
        let io = |e: std::io::Error| ConfigFileError {
            kind: ConfigFileErrorKind::Io(e.kind()),
            line: None,
            column: None,
        };
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(io)?
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        if bytes.len() > LIMIT {
            return Err(Fail {
                kind: ConfigFileErrorKind::TooLarge,
                at: None,
            }
            .locate(""));
        }
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(e) => {
                let valid = &bytes[..e.valid_up_to()];
                let prefix = std::str::from_utf8(valid).unwrap_or_default();
                return Err(Fail {
                    kind: ConfigFileErrorKind::Syntax,
                    at: Some(prefix.len()),
                }
                .locate(prefix));
            }
        };
        let base = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        Self::from_toml_str(text, Some(base))
    }

    /// Read a TOML option document (schema version 1, at most 1 MiB).
    /// Relative paths are relative to `base_dir`; without one they are
    /// refused ([`ConfigFileErrorKind::RelativePath`]).
    pub fn from_toml_str(
        text: &str,
        base_dir: Option<&Path>,
    ) -> std::result::Result<Self, ConfigFileError> {
        load(text, base_dir).map_err(|f| f.locate(text))
    }
}

fn load(text: &str, base: Option<&Path>) -> Result<LoggerConfig> {
    if text.len() > LIMIT {
        return Err(Fail {
            kind: ConfigFileErrorKind::TooLarge,
            at: None,
        });
    }
    let root = DeTable::parse(text).map_err(|e| Fail {
        kind: ConfigFileErrorKind::Syntax,
        at: e.span().map(|s| s.start),
    })?;
    let schema = Schema::read(root.get_ref(), base)?;
    schema.into_config()
}

// --- spanned values ---

type Value<'a> = Spanned<DeValue<'a>>;

fn at(value: &Value<'_>) -> usize {
    value.span().start
}

/// Keys of `table` in document order, with the offset of each key.
fn entries<'t, 'a>(table: &'t DeTable<'a>) -> Vec<(&'t str, usize, &'t Value<'a>)> {
    let mut list: Vec<_> = table
        .iter()
        .map(|(key, value)| (key.get_ref().as_ref(), key.span().start, value))
        .collect();
    list.sort_by_key(|(_, offset, _)| *offset);
    list
}

/// The keys of one schema table, checked against what it allows.
struct Fields<'t, 'a> {
    list: Vec<(&'t str, usize, &'t Value<'a>)>,
    at: usize,
}

impl<'t, 'a> Fields<'t, 'a> {
    /// `secrets`: refuse literal secret keys first (output and token tables).
    fn read(table: &'t DeTable<'a>, at: usize, allowed: &[&str], secrets: bool) -> Result<Self> {
        let list = entries(table);
        if secrets {
            if let Some((_, offset, _)) = list.iter().find(|(k, ..)| SECRET_KEYS.contains(k)) {
                return fail(ConfigFileErrorKind::SecretValue, *offset);
            }
        }
        if let Some((_, offset, _)) = list.iter().find(|(k, ..)| !allowed.contains(k)) {
            return fail(ConfigFileErrorKind::UnknownKey, *offset);
        }
        Ok(Self { list, at })
    }
    fn get(&self, key: &str) -> Option<&'t Value<'a>> {
        self.list.iter().find(|(k, ..)| *k == key).map(|(.., v)| *v)
    }
    fn need(&self, key: &str) -> Result<&'t Value<'a>> {
        self.get(key).ok_or(Fail {
            kind: ConfigFileErrorKind::MissingKey,
            at: Some(self.at),
        })
    }
    /// Both keys or neither.
    fn pair(&self, a: &str, b: &str) -> Result<Option<(&'t Value<'a>, &'t Value<'a>)>> {
        match (self.get(a), self.get(b)) {
            (Some(x), Some(y)) => Ok(Some((x, y))),
            (None, None) => Ok(None),
            _ => fail(ConfigFileErrorKind::MissingKey, self.at),
        }
    }
}

fn table<'t, 'a>(value: &'t Value<'a>) -> Result<&'t DeTable<'a>> {
    match value.get_ref() {
        DeValue::Table(table) => Ok(table),
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

fn array<'t, 'a>(value: &'t Value<'a>, max: usize) -> Result<&'t [Value<'a>]> {
    match value.get_ref() {
        DeValue::Array(items) if items.len() > max => {
            fail(ConfigFileErrorKind::InvalidValue, at(value))
        }
        DeValue::Array(items) => Ok(items),
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

fn string<'t>(value: &'t Value<'_>) -> Result<&'t str> {
    match value.get_ref() {
        DeValue::String(text) => Ok(text.as_ref()),
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

#[cfg(feature = "remote")]
fn boolean(value: &Value<'_>) -> Result<bool> {
    match value.get_ref() {
        DeValue::Boolean(b) => Ok(*b),
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

fn integer(value: &Value<'_>) -> Result<i64> {
    match value.get_ref() {
        DeValue::Integer(n) => i64::from_str_radix(n.as_str(), n.radix())
            .or_else(|_| fail(ConfigFileErrorKind::InvalidValue, at(value))),
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

/// A non-negative integer that fits `usize`.
fn count(value: &Value<'_>) -> Result<usize> {
    usize::try_from(integer(value)?).or_else(|_| fail(ConfigFileErrorKind::InvalidValue, at(value)))
}

/// `"<decimal integer> <unit>"`, one space; `None` for any other text.
fn amount(text: &str) -> Option<(u64, &str)> {
    let (digits, unit) = text.split_once(' ')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, unit))
}

/// A size in bytes: a TOML integer, or `"<n> B|KiB|MiB|GiB|TiB"`.
fn size(value: &Value<'_>) -> Result<u64> {
    let invalid = || fail(ConfigFileErrorKind::InvalidValue, at(value));
    match value.get_ref() {
        DeValue::Integer(_) => u64::try_from(integer(value)?).or_else(|_| invalid()),
        DeValue::String(text) => {
            let Some((n, unit)) = amount(text) else {
                return invalid();
            };
            let shift = match unit {
                "B" => 0,
                "KiB" => 10,
                "MiB" => 20,
                "GiB" => 30,
                "TiB" => 40,
                _ => return invalid(),
            };
            n.checked_mul(1 << shift).map_or_else(invalid, Ok)
        }
        _ => fail(ConfigFileErrorKind::Type, at(value)),
    }
}

fn size_usize(value: &Value<'_>) -> Result<usize> {
    usize::try_from(size(value)?).or_else(|_| fail(ConfigFileErrorKind::InvalidValue, at(value)))
}

/// `"<n> ns|us|ms|s|min|h"`; a bare integer has no unit (`Type`).
fn duration(value: &Value<'_>) -> Result<Duration> {
    let invalid = || fail(ConfigFileErrorKind::InvalidValue, at(value));
    let Some((n, unit)) = amount(string(value)?) else {
        return invalid();
    };
    let parsed = match unit {
        "ns" => Some(Duration::from_nanos(n)),
        "us" => Some(Duration::from_micros(n)),
        "ms" => Some(Duration::from_millis(n)),
        "s" => Some(Duration::from_secs(n)),
        "min" => n.checked_mul(60).map(Duration::from_secs),
        "h" => n.checked_mul(3600).map(Duration::from_secs),
        _ => None,
    };
    parsed.map_or_else(invalid, Ok)
}

fn level(value: &Value<'_>) -> Result<Level> {
    Ok(match string(value)? {
        "trace" => Level::Trace,
        "debug" => Level::Debug,
        "info" => Level::Info,
        "warn" => Level::Warn,
        "error" => Level::Error,
        "fatal" => Level::Fatal,
        _ => return fail(ConfigFileErrorKind::InvalidValue, at(value)),
    })
}

/// A non-empty output name without `#`.
fn name(value: &Value<'_>) -> Result<String> {
    let text = string(value)?;
    if text.is_empty() {
        return fail(ConfigFileErrorKind::InvalidValue, at(value));
    }
    if text.contains('#') {
        return fail(ConfigFileErrorKind::ReservedName, at(value));
    }
    Ok(text.to_owned())
}

fn path(value: &Value<'_>, base: Option<&Path>) -> Result<PathBuf> {
    let given = Path::new(string(value)?);
    if given.is_absolute() {
        return Ok(given.to_path_buf());
    }
    match base {
        Some(base) => Ok(base.join(given)),
        None => fail(ConfigFileErrorKind::RelativePath, at(value)),
    }
}

// --- schema version 1 ---

/// The document after the schema step; secrets are still references.
struct Schema {
    budget: Option<Budget>,
    outputs: Vec<Output>,
    channels: Vec<(String, ChannelOptions)>,
    writers: Vec<(String, WriterQuota)>,
}

enum Output {
    File {
        name: String,
        directory: PathBuf,
        retention: Retention,
    },
    #[cfg(feature = "remote")]
    Network {
        name: String,
        network: Box<network::Network>,
    },
}

impl Schema {
    fn read(root: &DeTable<'_>, base: Option<&Path>) -> Result<Self> {
        // The version comes first: a later version may have other keys.
        let version = root
            .iter()
            .find(|(key, _)| key.get_ref().as_ref() == "version")
            .map(|(_, value)| value)
            .ok_or(Fail {
                kind: ConfigFileErrorKind::MissingKey,
                at: None,
            })?;
        if !matches!(version.get_ref(), DeValue::Integer(_))
            || !integer(version).is_ok_and(|v| v == 1)
        {
            return fail(ConfigFileErrorKind::Version, at(version));
        }
        let fields = Fields::read(
            root,
            0,
            &["version", "budget", "output", "channel", "writer"],
            false,
        )?;
        let mut schema = Self {
            budget: None,
            outputs: Vec::new(),
            channels: Vec::new(),
            writers: Vec::new(),
        };
        for (key, _, value) in &fields.list {
            match *key {
                "budget" => schema.budget = Some(read_budget(value)?),
                "output" => {
                    for item in array(value, MAX_OUTPUTS)? {
                        schema.outputs.push(read_output(item, base)?);
                    }
                }
                "channel" => {
                    let list = entries(table(value)?);
                    if list.len() > MAX_ENTRIES {
                        return fail(ConfigFileErrorKind::InvalidValue, at(value));
                    }
                    for (topic, _, policy) in list {
                        schema
                            .channels
                            .push((topic.to_owned(), read_channel(policy)?));
                    }
                }
                "writer" => {
                    let list = entries(table(value)?);
                    if list.len() > MAX_ENTRIES {
                        return fail(ConfigFileErrorKind::InvalidValue, at(value));
                    }
                    for (writer, _, item) in list {
                        let fields = Fields::read(table(item)?, at(item), &["quota"], false)?;
                        schema
                            .writers
                            .push((writer.to_owned(), read_quota(fields.need("quota")?)?));
                    }
                }
                _ => {}
            }
        }
        Ok(schema)
    }

    /// The secret step, then the configuration.
    fn into_config(self) -> Result<LoggerConfig> {
        let mut outputs = Vec::new();
        for output in self.outputs {
            outputs.push(match output {
                Output::File {
                    name,
                    directory,
                    retention,
                } => OutputSpec::file(Some(name), directory, retention),
                #[cfg(feature = "remote")]
                Output::Network { name, network } => OutputSpec::network(name, network.load()?),
            });
        }
        Ok(LoggerConfig {
            budget: self.budget,
            outputs,
            channels: self.channels,
            writer_quotas: self.writers,
        })
    }
}

fn read_budget(value: &Value<'_>) -> Result<Budget> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &[
            "memory",
            "sync_every",
            "drop_deadline",
            "io_threads",
            "batching",
            "idle_wait",
            "worker_cpus",
            "writer_quota",
        ],
        false,
    )?;
    let mut budget = Budget::new();
    for (key, _, value) in &fields.list {
        budget = match *key {
            "memory" => budget.memory_bytes(size_usize(value)?),
            "sync_every" => budget.sync_every(duration(value)?),
            "drop_deadline" => budget.drop_deadline(duration(value)?),
            "idle_wait" => budget.idle_wait(duration(value)?),
            "io_threads" => budget.io_threads(count(value)?),
            "batching" => {
                let batch = Fields::read(table(value)?, at(value), &["records", "wait"], false)?;
                budget.batching(
                    count(batch.need("records")?)?,
                    duration(batch.need("wait")?)?,
                )
            }
            "worker_cpus" => {
                let cpus = Fields::read(table(value)?, at(value), &["cpus", "requirement"], false)?;
                let list = array(cpus.need("cpus")?, MAX_CPUS)?
                    .iter()
                    .map(count)
                    .collect::<Result<Vec<_>>>()?;
                let requirement = cpus.need("requirement")?;
                let requirement = match string(requirement)? {
                    "required" => Requirement::Required,
                    "optional" => Requirement::Optional,
                    _ => return fail(ConfigFileErrorKind::InvalidValue, at(requirement)),
                };
                budget.worker_cpus(&list, requirement)
            }
            "writer_quota" => budget.writer_quota(read_quota(value)?),
            _ => budget,
        };
    }
    Ok(budget)
}

fn read_quota(value: &Value<'_>) -> Result<WriterQuota> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &[
            "small_slots",
            "small_slot_bytes",
            "raw_slots",
            "raw_slot_bytes",
            "important_slots",
        ],
        false,
    )?;
    let mut quota = WriterQuota::small(
        count(fields.need("small_slots")?)?,
        size_usize(fields.need("small_slot_bytes")?)?,
    );
    if let Some((slots, bytes)) = fields.pair("raw_slots", "raw_slot_bytes")? {
        quota = quota.with_raw(count(slots)?, size_usize(bytes)?);
    }
    if let Some(important) = fields.get("important_slots") {
        quota = quota.important(count(important)?);
    }
    Ok(quota)
}

fn read_channel(value: &Value<'_>) -> Result<ChannelOptions> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &["outputs", "minimum", "important_from"],
        false,
    )?;
    let mut options = ChannelOptions::new();
    for (key, _, value) in &fields.list {
        options = match *key {
            "outputs" => {
                let names = array(value, MAX_NAMES)?;
                if names.is_empty() {
                    return fail(ConfigFileErrorKind::InvalidValue, at(value));
                }
                let names = names.iter().map(name).collect::<Result<Vec<_>>>()?;
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                options.outputs_named(&names)
            }
            "minimum" => options.minimum(level(value)?),
            "important_from" => options.important_from(level(value)?),
            _ => options,
        };
    }
    Ok(options)
}

const FILE_KEYS: [&str; 4] = ["name", "kind", "directory", "retention"];
#[cfg(feature = "remote")]
const NETWORK_KEYS: [&str; 11] = [
    "name",
    "kind",
    "bind",
    "anonymous_loopback_read",
    "tls_cert_path",
    "tls_key_path",
    "tokens",
    "limits",
    "ring",
    "copy_bytes_per_turn",
    "loss_file",
];

fn read_output(value: &Value<'_>, base: Option<&Path>) -> Result<Output> {
    let output = table(value)?;
    // Literal secrets first, then the kind decides the other keys.
    let any = Fields::read(output, at(value), &[], true).or_else(|f| match f.kind {
        ConfigFileErrorKind::UnknownKey => Ok(Fields {
            list: entries(output),
            at: at(value),
        }),
        _ => Err(f),
    })?;
    let kind = any.need("kind")?;
    match string(kind)? {
        "file" => {
            let fields = Fields::read(output, at(value), &FILE_KEYS, false)?;
            Ok(Output::File {
                name: name(fields.need("name")?)?,
                directory: path(fields.need("directory")?, base)?,
                retention: read_retention(fields.need("retention")?)?,
            })
        }
        #[cfg(feature = "remote")]
        "network" => {
            let fields = Fields::read(output, at(value), &NETWORK_KEYS, false)?;
            Ok(Output::Network {
                name: name(fields.need("name")?)?,
                network: Box::new(network::Network::read(&fields, base)?),
            })
        }
        #[cfg(not(feature = "remote"))]
        "network" => fail(ConfigFileErrorKind::Unsupported, at(kind)),
        _ => fail(ConfigFileErrorKind::InvalidValue, at(kind)),
    }
}

fn read_retention(value: &Value<'_>) -> Result<Retention> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &["ring", "continuous", "reserve", "events"],
        false,
    )?;
    let mut retention = match (fields.get("ring"), fields.get("continuous")) {
        (Some(_), Some(second)) => return fail(ConfigFileErrorKind::InvalidValue, at(second)),
        (Some(ring), None) => Retention::ring(size(ring)?),
        (None, Some(continuous)) => Retention::continuous(size(continuous)?),
        (None, None) => return fail(ConfigFileErrorKind::MissingKey, at(value)),
    };
    if let Some(reserve) = fields.get("reserve") {
        retention = retention.reserve(size(reserve)?);
    }
    if let Some(events) = fields.get("events") {
        let event = Fields::read(
            table(events)?,
            at(events),
            &["pre", "post", "hold", "max_events", "protected_bytes"],
            false,
        )?;
        let mut window = EventWindow::new(
            duration(event.need("pre")?)?,
            duration(event.need("post")?)?,
        );
        if let Some(hold) = event.get("hold") {
            window = window.hold(duration(hold)?);
        }
        if let Some((max, bytes)) = event.pair("max_events", "protected_bytes")? {
            window = window.limits(count(max)?, size(bytes)?);
        }
        retention = retention.events(window);
    }
    Ok(retention)
}

#[cfg(feature = "remote")]
mod network {
    //! The network output's keys and its secret step.
    use super::*;
    use crate::adapters::remote::{
        AccessToken, Permission, RemoteLimits, ServerConfig, TlsIdentity,
    };
    use crate::logger::NetworkOutput;
    use std::net::SocketAddr;

    enum Source {
        Env(String),
        Path(PathBuf),
    }

    /// A secret reference and the offset of its `env`/`path` key.
    struct Reference {
        source: Source,
        at: usize,
    }

    pub(super) struct Network {
        address: SocketAddr,
        anonymous_loopback_read: bool,
        tls: Option<(Reference, Reference)>,
        tokens: Vec<(Reference, Permission)>,
        limits: Option<RemoteLimits>,
        ring: Option<(usize, usize)>,
        copy_bytes_per_turn: Option<usize>,
        loss_file: Option<(PathBuf, u64)>,
    }

    fn reference(value: &Value<'_>, base: Option<&Path>, is_path: bool) -> Result<Reference> {
        let source = if is_path {
            Source::Path(path(value, base)?)
        } else {
            Source::Env(string(value)?.to_owned())
        };
        Ok(Reference {
            source,
            at: at(value),
        })
    }

    impl Network {
        pub(super) fn read(fields: &Fields<'_, '_>, base: Option<&Path>) -> Result<Self> {
            let bind = fields.need("bind")?;
            let address = string(bind)?
                .parse()
                .or_else(|_| fail(ConfigFileErrorKind::InvalidValue, at(bind)))?;
            let anonymous_loopback_read = match fields.get("anonymous_loopback_read") {
                Some(value) => boolean(value)?,
                None => ServerConfig::default().anonymous_loopback_read,
            };
            let tls = match fields.pair("tls_cert_path", "tls_key_path")? {
                Some((cert, key)) => {
                    Some((reference(cert, base, true)?, reference(key, base, true)?))
                }
                None => None,
            };
            let mut tokens = Vec::new();
            if let Some(list) = fields.get("tokens") {
                for item in array(list, MAX_TOKENS)? {
                    let token =
                        Fields::read(table(item)?, at(item), &["env", "path", "permission"], true)?;
                    let source = match (token.get("env"), token.get("path")) {
                        (Some(_), Some(second)) => {
                            return fail(ConfigFileErrorKind::InvalidValue, at(second));
                        }
                        (Some(env), None) => reference(env, base, false)?,
                        (None, Some(file)) => reference(file, base, true)?,
                        (None, None) => return fail(ConfigFileErrorKind::MissingKey, at(item)),
                    };
                    let permission = token.need("permission")?;
                    let permission = match string(permission)? {
                        "read" => Permission::Read,
                        "manage" => Permission::Manage,
                        _ => return fail(ConfigFileErrorKind::InvalidValue, at(permission)),
                    };
                    tokens.push((source, permission));
                }
            }
            let limits = match fields.get("limits") {
                Some(value) => Some(read_limits(value)?),
                None => None,
            };
            let ring = match fields.get("ring") {
                Some(value) => {
                    let ring =
                        Fields::read(table(value)?, at(value), &["records", "bytes"], false)?;
                    Some((
                        count(ring.need("records")?)?,
                        size_usize(ring.need("bytes")?)?,
                    ))
                }
                None => None,
            };
            let copy_bytes_per_turn = match fields.get("copy_bytes_per_turn") {
                Some(value) => Some(size_usize(value)?),
                None => None,
            };
            let loss_file = match fields.get("loss_file") {
                Some(value) => {
                    let loss =
                        Fields::read(table(value)?, at(value), &["path", "max_bytes"], false)?;
                    Some((
                        path(loss.need("path")?, base)?,
                        size(loss.need("max_bytes")?)?,
                    ))
                }
                None => None,
            };
            Ok(Self {
                address,
                anonymous_loopback_read,
                tls,
                tokens,
                limits,
                ring,
                copy_bytes_per_turn,
                loss_file,
            })
        }

        /// The secret step: read every reference, then build the output.
        pub(super) fn load(self) -> Result<NetworkOutput> {
            let tls = match self.tls {
                Some((cert, key)) => {
                    let certificate = read_secret(&cert, TLS_LIMIT)?;
                    let private_key = read_secret(&key, TLS_LIMIT)?;
                    Some(
                        TlsIdentity::new(certificate, private_key)
                            .or_else(|_| fail(ConfigFileErrorKind::InvalidValue, cert.at))?,
                    )
                }
                None => None,
            };
            let mut seen: Vec<String> = Vec::new();
            let mut tokens = Vec::new();
            for (reference, permission) in self.tokens {
                let invalid = || Fail {
                    kind: ConfigFileErrorKind::InvalidValue,
                    at: Some(reference.at),
                };
                let value = match &reference.source {
                    Source::Env(name) => std::env::var(name)
                        .or_else(|_| fail(ConfigFileErrorKind::SecretUnavailable, reference.at))?,
                    Source::Path(_) => {
                        let mut bytes = read_secret(&reference, TOKEN_FILE_LIMIT)?;
                        if bytes.ends_with(b"\r\n") {
                            bytes.truncate(bytes.len() - 2);
                        } else if bytes.ends_with(b"\n") {
                            bytes.pop();
                        }
                        String::from_utf8(bytes).map_err(|_| invalid())?
                    }
                };
                if seen.contains(&value) {
                    return Err(invalid());
                }
                seen.push(value.clone());
                tokens.push(AccessToken::new(value, permission).map_err(|_| invalid())?);
            }
            let server = ServerConfig {
                enabled: true,
                address: self.address,
                anonymous_loopback_read: self.anonymous_loopback_read,
                tokens,
                tls,
            };
            let mut output = NetworkOutput::new(server);
            if let Some(limits) = self.limits {
                output = output.limits(limits);
            }
            if let Some((records, bytes)) = self.ring {
                output = output.ring(records, bytes);
            }
            if let Some(bytes) = self.copy_bytes_per_turn {
                output = output.copy_bytes_per_turn(bytes);
            }
            if let Some((path, max_bytes)) = self.loss_file {
                output = output.loss_file(path, max_bytes);
            }
            Ok(output)
        }
    }

    /// Read a secret file of at most `limit` bytes (one more byte is read to
    /// tell a longer file); unreadable is `SecretUnavailable`.
    fn read_secret(reference: &Reference, limit: usize) -> Result<Vec<u8>> {
        let Source::Path(file) = &reference.source else {
            return fail(ConfigFileErrorKind::SecretUnavailable, reference.at);
        };
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
            .or_else(|_| fail(ConfigFileErrorKind::SecretUnavailable, reference.at))?;
        if bytes.len() > limit {
            return fail(ConfigFileErrorKind::InvalidValue, reference.at);
        }
        Ok(bytes)
    }

    fn read_limits(value: &Value<'_>) -> Result<RemoteLimits> {
        let fields = Fields::read(
            table(value)?,
            at(value),
            &[
                "connections",
                "subscriptions",
                "commands",
                "message_bytes",
                "record_bytes",
                "subscription_records",
                "subscription_bytes",
                "max_age",
                "request_timeout",
            ],
            false,
        )?;
        Ok(RemoteLimits {
            connections: count(fields.need("connections")?)?,
            subscriptions: count(fields.need("subscriptions")?)?,
            commands: count(fields.need("commands")?)?,
            message_bytes: size_usize(fields.need("message_bytes")?)?,
            record_bytes: size_usize(fields.need("record_bytes")?)?,
            subscription_records: count(fields.need("subscription_records")?)?,
            subscription_bytes: size_usize(fields.need("subscription_bytes")?)?,
            max_age: duration(fields.need("max_age")?)?,
            request_timeout: duration(fields.need("request_timeout")?)?,
        })
    }
}
