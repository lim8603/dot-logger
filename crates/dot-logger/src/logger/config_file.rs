//! TOML option files for [`LoggerConfig`] (TASK-051 S2, API §25.3,
//! ADR-018): schema version 1, read in four steps — read (1 MiB), parse,
//! schema, then secrets — so that a document with any schema error, or an
//! output kind this build does not support, never touches a secret.
//!
//! The schema is walked by hand over the spanned document, so the error
//! reported is the first one in the document (REV-089): every table checks
//! all of its keys and the error with the smallest position wins, except
//! that the version comes first (a missing one has no position) and a
//! literal secret key comes first in its table. Any other missing key is
//! placed at the start of its table. An output whose
//! `kind` is wrong or unsupported checks only `name` besides it (its other
//! keys depend on the kind). Reading and parsing come before the schema and
//! the secrets after it; a reading error has no position. A TOML value of
//! the wrong kind (`Type`) is told apart from a string with wrong contents
//! (`InvalidValue`). Secret errors point at the key of the reference.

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
    ///
    /// ```
    /// use dot_logger::logger::{ConfigFileErrorKind, LoggerConfig};
    /// use std::path::Path;
    ///
    /// let text = r#"
    /// version = 1
    /// [[output]]
    /// name = "disk"
    /// kind = "file"
    /// directory = "logs"
    /// retention = { ring = "64 MiB" }
    /// [channel."robot/pose"]
    /// minimum = "info"
    /// "#;
    /// let config = LoggerConfig::from_toml_str(text, Some(Path::new("/srv/robot")))?;
    /// # let _ = config;
    ///
    /// // Errors name a kind and a position, never the text.
    /// let error = LoggerConfig::from_toml_str("version = 1\nmemory = 1\n", None).unwrap_err();
    /// assert_eq!(error.kind, ConfigFileErrorKind::UnknownKey);
    /// assert_eq!((error.line, error.column), (Some(2), Some(1)));
    /// # Ok::<(), dot_logger::logger::ConfigFileError>(())
    /// ```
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

// --- document order (RV-325) ---
//
// The schema step reports the first error in the document: every table
// checks all of its keys, and of the errors found the one with the smallest
// offset wins. Two errors come before that order: the version (a later
// version may have other keys) and a literal secret key in an output or
// token table (that table's error, before its other keys).

fn offset(fail: &Fail) -> usize {
    fail.at.unwrap_or(0)
}

/// Both results, or the earlier of their errors.
fn both<A, B>(a: Result<A>, b: Result<B>) -> Result<(A, B)> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (Err(e), Ok(_)) | (Ok(_), Err(e)) => Err(e),
        (Err(x), Err(y)) => Err(if offset(&y) < offset(&x) { y } else { x }),
    }
}

/// All results as nested pairs `(a, (b, (c, ..)))`, or the earliest error.
macro_rules! all {
    ($a:expr $(,)?) => { $a };
    ($a:expr, $($rest:expr),+ $(,)?) => { both($a, all!($($rest),+)) };
}

/// The earliest error of a table whose keys build one value in turn.
#[derive(Default)]
struct First(Option<Fail>);

impl First {
    fn note(&mut self, fail: Fail) {
        if self.0.as_ref().is_none_or(|e| offset(&fail) < offset(e)) {
            self.0 = Some(fail);
        }
    }
    /// `set(builder, value)` for a valid value; the builder as it was otherwise.
    fn set<B, T>(&mut self, builder: B, value: Result<T>, set: impl FnOnce(B, T) -> B) -> B {
        match value {
            Ok(value) => set(builder, value),
            Err(fail) => {
                self.note(fail);
                builder
            }
        }
    }
    fn finish<T>(self, value: T) -> Result<T> {
        self.0.map_or(Ok(value), Err)
    }
}

/// The keys of one schema table, checked against what it allows.
struct Fields<'t, 'a> {
    list: Vec<(&'t str, usize, &'t Value<'a>)>,
    at: usize,
    /// Offset of the first key the table does not allow.
    unknown: Option<usize>,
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
        let unknown = list
            .iter()
            .find(|(k, ..)| !allowed.contains(k))
            .map(|(_, offset, _)| *offset);
        Ok(Self { list, at, unknown })
    }
    /// The table's value, or its first unknown key if that comes earlier.
    fn done<T>(&self, value: Result<T>) -> Result<T> {
        match self.unknown {
            Some(at) => {
                both(fail::<()>(ConfigFileErrorKind::UnknownKey, at), value).map(|(_, v)| v)
            }
            None => value,
        }
    }
    fn get(&self, key: &str) -> Option<&'t Value<'a>> {
        self.list.iter().find(|(k, ..)| *k == key).map(|(.., v)| *v)
    }
    /// Offset of a key that is present.
    #[cfg(feature = "remote")]
    fn key_at(&self, key: &str) -> usize {
        self.list
            .iter()
            .find(|(k, ..)| *k == key)
            .map_or(self.at, |(_, offset, _)| *offset)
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
        // Array items and table entries are checked one by one, so a later
        // item of `[[output]]` comes after a table written between them.
        let mut first = First::default();
        for (key, _, value) in &fields.list {
            schema = match *key {
                "budget" => first.set(schema, read_budget(value), |mut s, budget| {
                    s.budget = Some(budget);
                    s
                }),
                "output" => match array(value, MAX_OUTPUTS) {
                    Ok(items) => items.iter().fold(schema, |schema, item| {
                        first.set(schema, read_output(item, base), |mut s, output| {
                            s.outputs.push(output);
                            s
                        })
                    }),
                    Err(fail) => {
                        first.note(fail);
                        schema
                    }
                },
                "channel" => match named(value) {
                    Ok(list) => list.into_iter().fold(schema, |schema, (topic, _, policy)| {
                        first.set(schema, read_channel(policy), |mut s, options| {
                            s.channels.push((topic.to_owned(), options));
                            s
                        })
                    }),
                    Err(fail) => {
                        first.note(fail);
                        schema
                    }
                },
                "writer" => match named(value) {
                    Ok(list) => list.into_iter().fold(schema, |schema, (writer, _, item)| {
                        first.set(schema, read_writer(item), |mut s, quota| {
                            s.writers.push((writer.to_owned(), quota));
                            s
                        })
                    }),
                    Err(fail) => {
                        first.note(fail);
                        schema
                    }
                },
                _ => schema,
            };
        }
        fields.done(first.finish(schema))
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
            "sync_ahead",
        ],
        false,
    )?;
    let mut first = First::default();
    let mut budget = Budget::new();
    for (key, _, value) in &fields.list {
        budget = match *key {
            "memory" => first.set(budget, size_usize(value), Budget::memory_bytes),
            "sync_every" => first.set(budget, duration(value), Budget::sync_every),
            "drop_deadline" => first.set(budget, duration(value), Budget::drop_deadline),
            "idle_wait" => first.set(budget, duration(value), Budget::idle_wait),
            "io_threads" => first.set(budget, count(value), Budget::io_threads),
            "batching" => first.set(budget, read_batching(value), |b, (records, wait)| {
                b.batching(records, wait)
            }),
            "worker_cpus" => first.set(budget, read_cpus(value), |b, (cpus, requirement)| {
                b.worker_cpus(&cpus, requirement)
            }),
            "writer_quota" => first.set(budget, read_quota(value), Budget::writer_quota),
            "sync_ahead" => first.set(budget, boolean(value), Budget::sync_ahead),
            _ => budget,
        };
    }
    fields.done(first.finish(budget))
}

fn read_batching(value: &Value<'_>) -> Result<(usize, Duration)> {
    let fields = Fields::read(table(value)?, at(value), &["records", "wait"], false)?;
    fields.done(both(
        fields.need("records").and_then(count),
        fields.need("wait").and_then(duration),
    ))
}

fn read_cpus(value: &Value<'_>) -> Result<(Vec<usize>, Requirement)> {
    let fields = Fields::read(table(value)?, at(value), &["cpus", "requirement"], false)?;
    let cpus = fields.need("cpus").and_then(|list| {
        array(list, MAX_CPUS)?
            .iter()
            .map(count)
            .collect::<Result<Vec<_>>>()
    });
    let requirement = fields
        .need("requirement")
        .and_then(|value| match string(value)? {
            "required" => Ok(Requirement::Required),
            "optional" => Ok(Requirement::Optional),
            _ => fail(ConfigFileErrorKind::InvalidValue, at(value)),
        });
    fields.done(both(cpus, requirement))
}

/// A table of user-named entries (channels, writers), at most 4,096.
fn named<'t, 'a>(value: &'t Value<'a>) -> Result<Vec<(&'t str, usize, &'t Value<'a>)>> {
    let list = entries(table(value)?);
    if list.len() > MAX_ENTRIES {
        return fail(ConfigFileErrorKind::InvalidValue, at(value));
    }
    Ok(list)
}

fn read_writer(value: &Value<'_>) -> Result<WriterQuota> {
    let fields = Fields::read(table(value)?, at(value), &["quota"], false)?;
    fields.done(fields.need("quota").and_then(read_quota))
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
    let (small, (raw, important)) = fields.done(all!(
        both(
            fields.need("small_slots").and_then(count),
            fields.need("small_slot_bytes").and_then(size_usize),
        ),
        fields
            .pair("raw_slots", "raw_slot_bytes")
            .and_then(|pair| pair.map(|(s, b)| both(count(s), size_usize(b))).transpose()),
        fields.get("important_slots").map(count).transpose(),
    ))?;
    let mut quota = WriterQuota::small(small.0, small.1);
    if let Some((slots, bytes)) = raw {
        quota = quota.with_raw(slots, bytes);
    }
    if let Some(important) = important {
        quota = quota.important(important);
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
    let mut first = First::default();
    let mut options = ChannelOptions::new();
    for (key, _, value) in &fields.list {
        options = match *key {
            "outputs" => first.set(options, read_names(value), |o, names| {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                o.outputs_named(&names)
            }),
            "minimum" => first.set(options, level(value), ChannelOptions::minimum),
            "important_from" => first.set(options, level(value), ChannelOptions::important_from),
            _ => options,
        };
    }
    fields.done(first.finish(options))
}

/// A channel's output names: not empty, at most 64.
fn read_names(value: &Value<'_>) -> Result<Vec<String>> {
    let names = array(value, MAX_NAMES)?;
    if names.is_empty() {
        return fail(ConfigFileErrorKind::InvalidValue, at(value));
    }
    names.iter().map(name).collect()
}

const FILE_KEYS: [&str; 4] = ["name", "kind", "directory", "retention"];
#[cfg(feature = "remote")]
const NETWORK_KEYS: [&str; 13] = [
    "name",
    "kind",
    "bind",
    "anonymous_loopback_read",
    "tls_cert_path",
    "tls_key_path",
    "tokens",
    "limits",
    "window",
    "ring",
    "copy_bytes_per_turn",
    "loss_file",
    "enabled",
];

fn read_output(value: &Value<'_>, base: Option<&Path>) -> Result<Output> {
    let output = table(value)?;
    // Literal secrets first, then the kind decides the other keys.
    let any = Fields::read(output, at(value), &[], true)?;
    let kind = any.need("kind")?;
    // Without a known kind only `name` is checked with it: the other keys
    // depend on the kind.
    // The common `name` is checked like in any kind: missing is
    // `MissingKey` at the table start, so it comes before the kind's error.
    let decided = |fail: Fail| -> Result<Output> {
        Err(match any.need("name").and_then(name) {
            Err(earlier) if offset(&earlier) < offset(&fail) => earlier,
            _ => fail,
        })
    };
    match string(kind) {
        Ok("file") => {
            let fields = Fields::read(output, at(value), &FILE_KEYS, false)?;
            let (name, (directory, retention)) = fields.done(all!(
                fields.need("name").and_then(name),
                fields.need("directory").and_then(|d| path(d, base)),
                fields.need("retention").and_then(read_retention),
            ))?;
            Ok(Output::File {
                name,
                directory,
                retention,
            })
        }
        #[cfg(feature = "remote")]
        Ok("network") => {
            let fields = Fields::read(output, at(value), &NETWORK_KEYS, false)?;
            let (name, network) = fields.done(both(
                fields.need("name").and_then(name),
                network::Network::read(&fields, base),
            ))?;
            Ok(Output::Network {
                name,
                network: Box::new(network),
            })
        }
        #[cfg(not(feature = "remote"))]
        Ok("network") => decided(Fail {
            kind: ConfigFileErrorKind::Unsupported,
            at: Some(at(kind)),
        }),
        Ok(_) => decided(Fail {
            kind: ConfigFileErrorKind::InvalidValue,
            at: Some(at(kind)),
        }),
        Err(fail) => decided(fail),
    }
}

fn read_retention(value: &Value<'_>) -> Result<Retention> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &["ring", "continuous", "reserve", "events"],
        false,
    )?;
    let mode = match (fields.get("ring"), fields.get("continuous")) {
        // Both values are still checked: an earlier bad value comes first.
        (Some(ring), Some(continuous)) => all!(
            size(ring),
            size(continuous),
            fail::<()>(
                ConfigFileErrorKind::InvalidValue,
                at(ring).max(at(continuous))
            ),
        )
        .map(|_| Retention::ring(0)),
        (Some(ring), None) => size(ring).map(Retention::ring),
        (None, Some(continuous)) => size(continuous).map(Retention::continuous),
        (None, None) => fail(ConfigFileErrorKind::MissingKey, at(value)),
    };
    let (mut retention, (reserve, events)) = fields.done(all!(
        mode,
        fields.get("reserve").map(size).transpose(),
        fields.get("events").map(read_events).transpose(),
    ))?;
    if let Some(reserve) = reserve {
        retention = retention.reserve(reserve);
    }
    if let Some(window) = events {
        retention = retention.events(window);
    }
    Ok(retention)
}

fn read_events(value: &Value<'_>) -> Result<EventWindow> {
    let fields = Fields::read(
        table(value)?,
        at(value),
        &["pre", "post", "hold", "max_events", "protected_bytes"],
        false,
    )?;
    let (pre, (post, (hold, limits))) = fields.done(all!(
        fields.need("pre").and_then(duration),
        fields.need("post").and_then(duration),
        fields.get("hold").map(duration).transpose(),
        fields
            .pair("max_events", "protected_bytes")
            .and_then(|pair| pair.map(|(m, b)| both(count(m), size(b))).transpose()),
    ))?;
    let mut window = EventWindow::new(pre, post);
    if let Some(hold) = hold {
        window = window.hold(hold);
    }
    if let Some((max, bytes)) = limits {
        window = window.limits(max, bytes);
    }
    Ok(window)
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
        /// `NetworkOutput::window` (TASK-058 S1b).
        window: Option<(usize, usize)>,
        ring: Option<(usize, usize)>,
        copy_bytes_per_turn: Option<usize>,
        loss_file: Option<(PathBuf, u64)>,
        /// Initial transmit switch (API §25.4); default on.
        enabled: bool,
    }

    /// A reference whose errors point at its key (`key_at`, RV-326); a
    /// relative path without a base is the value's error.
    fn reference(
        key_at: usize,
        value: &Value<'_>,
        base: Option<&Path>,
        is_path: bool,
    ) -> Result<Reference> {
        let source = if is_path {
            Source::Path(path(value, base)?)
        } else {
            Source::Env(string(value)?.to_owned())
        };
        Ok(Reference { source, at: key_at })
    }

    fn read_token(item: &Value<'_>, base: Option<&Path>) -> Result<(Reference, Permission)> {
        let token = Fields::read(table(item)?, at(item), &["env", "path", "permission"], true)?;
        let source = match (token.get("env"), token.get("path")) {
            // Both: the later of the two keys, after each value's own check
            // (no secret is read here).
            (Some(env), Some(file)) => all!(
                reference(token.key_at("env"), env, base, false),
                reference(token.key_at("path"), file, base, true),
                fail::<()>(
                    ConfigFileErrorKind::InvalidValue,
                    token.key_at("env").max(token.key_at("path")),
                ),
            )
            .map(|(reference, _)| reference),
            (Some(env), None) => reference(token.key_at("env"), env, base, false),
            (None, Some(file)) => reference(token.key_at("path"), file, base, true),
            (None, None) => fail(ConfigFileErrorKind::MissingKey, at(item)),
        };
        let permission = token
            .need("permission")
            .and_then(|value| match string(value)? {
                "read" => Ok(Permission::Read),
                "manage" => Ok(Permission::Manage),
                _ => fail(ConfigFileErrorKind::InvalidValue, at(value)),
            });
        token.done(both(source, permission))
    }

    impl Network {
        pub(super) fn read(fields: &Fields<'_, '_>, base: Option<&Path>) -> Result<Self> {
            let address = fields.need("bind").and_then(|bind| {
                string(bind)?
                    .parse()
                    .or_else(|_| fail(ConfigFileErrorKind::InvalidValue, at(bind)))
            });
            let anonymous_loopback_read = fields
                .get("anonymous_loopback_read")
                .map(boolean)
                .transpose()
                .map(|v| v.unwrap_or(ServerConfig::default().anonymous_loopback_read));
            let tls = fields
                .pair("tls_cert_path", "tls_key_path")
                .and_then(|pair| {
                    pair.map(|(cert, key)| {
                        both(
                            reference(fields.key_at("tls_cert_path"), cert, base, true),
                            reference(fields.key_at("tls_key_path"), key, base, true),
                        )
                    })
                    .transpose()
                });
            let tokens = fields
                .get("tokens")
                .map(|list| {
                    array(list, MAX_TOKENS)?
                        .iter()
                        .map(|item| read_token(item, base))
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()
                .map(Option::unwrap_or_default);
            let window = fields
                .get("window")
                .map(|value| {
                    let window =
                        Fields::read(table(value)?, at(value), &["records", "bytes"], false)?;
                    window.done(both(
                        window.need("records").and_then(count),
                        window.need("bytes").and_then(size_usize),
                    ))
                })
                .transpose();
            let ring = fields
                .get("ring")
                .map(|value| {
                    let ring =
                        Fields::read(table(value)?, at(value), &["records", "bytes"], false)?;
                    ring.done(both(
                        ring.need("records").and_then(count),
                        ring.need("bytes").and_then(size_usize),
                    ))
                })
                .transpose();
            let loss_file = fields
                .get("loss_file")
                .map(|value| {
                    let loss =
                        Fields::read(table(value)?, at(value), &["path", "max_bytes"], false)?;
                    loss.done(both(
                        loss.need("path").and_then(|p| path(p, base)),
                        loss.need("max_bytes").and_then(size),
                    ))
                })
                .transpose();
            let enabled = fields
                .get("enabled")
                .map(boolean)
                .transpose()
                .map(|v| v.unwrap_or(true));
            let (
                address,
                (
                    anonymous_loopback_read,
                    (
                        tls,
                        (
                            tokens,
                            (limits, (window, (ring, (copy_bytes_per_turn, (loss_file, enabled))))),
                        ),
                    ),
                ),
            ) = all!(
                address,
                anonymous_loopback_read,
                tls,
                tokens,
                fields.get("limits").map(read_limits).transpose(),
                window,
                ring,
                fields
                    .get("copy_bytes_per_turn")
                    .map(size_usize)
                    .transpose(),
                loss_file,
                enabled,
            )?;
            Ok(Self {
                address,
                anonymous_loopback_read,
                tls,
                tokens,
                limits,
                window,
                ring,
                copy_bytes_per_turn,
                loss_file,
                enabled,
            })
        }

        /// The secret step: read every reference, then build the output.
        pub(super) fn load(self) -> Result<NetworkOutput> {
            let tls = match self.tls {
                Some((cert, key)) => {
                    // Each file's own key for its errors (RV-326).
                    let certificate = read_secret(&cert, TLS_LIMIT)?;
                    if certificate.is_empty() {
                        return fail(ConfigFileErrorKind::InvalidValue, cert.at);
                    }
                    let private_key = read_secret(&key, TLS_LIMIT)?;
                    if private_key.is_empty() {
                        return fail(ConfigFileErrorKind::InvalidValue, key.at);
                    }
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
            let mut output = NetworkOutput::new(server).enabled(self.enabled);
            if let Some(limits) = self.limits {
                output = output.limits(limits);
            }
            if let Some((records, bytes)) = self.window {
                output = output.window(records, bytes);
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
        let count = |key| fields.need(key).and_then(count);
        let size = |key| fields.need(key).and_then(size_usize);
        let duration = |key| fields.need(key).and_then(duration);
        let (
            connections,
            (
                subscriptions,
                (
                    commands,
                    (
                        message_bytes,
                        (
                            record_bytes,
                            (
                                subscription_records,
                                (subscription_bytes, (max_age, request_timeout)),
                            ),
                        ),
                    ),
                ),
            ),
        ) = fields.done(all!(
            count("connections"),
            count("subscriptions"),
            count("commands"),
            size("message_bytes"),
            size("record_bytes"),
            count("subscription_records"),
            size("subscription_bytes"),
            duration("max_age"),
            duration("request_timeout"),
        ))?;
        Ok(RemoteLimits {
            connections,
            subscriptions,
            commands,
            message_bytes,
            record_bytes,
            subscription_records,
            subscription_bytes,
            max_age,
            request_timeout,
        })
    }
}
