//! Where the harness may write. A measurement run must never touch the
//! root SSD or the build disk: the output directory has to be on a tmpfs or
//! on the `/data/db` device, with room for the planned write volume plus
//! 4 GiB. The check runs in this process right before the first write, and
//! again on the run directory it creates.

#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
const TMPFS_MAGIC: i64 = 0x0102_1994;
/// The one SSD allowed as an output (Human decision: measurement disk).
#[cfg(target_os = "linux")]
const DB_MOUNT: &str = "/data/db";
#[cfg(target_os = "linux")]
const HEADROOM: u64 = 4 << 30;

/// What the check found.
#[derive(Clone, Debug)]
pub struct DirFacts {
    pub canonical: PathBuf,
    /// `"tmpfs"` or `"data-db"`.
    pub kind: &'static str,
    pub free_bytes: u64,
    pub needed_bytes: u64,
}

/// Refuses every directory: the device rule above is only known for Linux.
#[cfg(not(target_os = "linux"))]
pub fn check(dir: &Path, _footprint: u64) -> Result<DirFacts, String> {
    Err(format!(
        "refused: {}: file output is measured on Linux only, use --mode net",
        dir.display()
    ))
}

// `statfs` field types differ by architecture; the conversions are needed
// elsewhere even where they are identities here.
#[cfg(target_os = "linux")]
#[allow(clippy::useless_conversion)]
/// Check `dir` (it must exist). `footprint` is the most disk the run can hold
/// at once (the smaller of the planned write volume and the ring).
pub fn check(dir: &Path, footprint: u64) -> Result<DirFacts, String> {
    // A missing directory is judged by the filesystem of its nearest existing
    // ancestor first, so the refusal names the real problem.
    let probe = nearest_existing(dir)?;
    let canonical = probe
        .canonicalize()
        .map_err(|e| format!("{}: {e}", probe.display()))?;
    let meta =
        std::fs::metadata(&canonical).map_err(|e| format!("{}: {e}", canonical.display()))?;
    let stat = rustix::fs::statfs(&canonical).map_err(|e| format!("statfs: {e}"))?;
    let tmpfs = i64::from(stat.f_type) == TMPFS_MAGIC;
    let db_dev = std::fs::metadata(DB_MOUNT).ok().map(|m| m.dev());
    let on_db = db_dev == Some(meta.dev());
    let root_dev = std::fs::metadata("/").ok().map(|m| m.dev());
    if !tmpfs && (!on_db || root_dev == Some(meta.dev())) {
        return Err(format!(
            "refused: {} is on device {} (not a tmpfs, not the {DB_MOUNT} device)",
            canonical.display(),
            meta.dev()
        ));
    }
    let free = u64::try_from(stat.f_bavail)
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::try_from(stat.f_bsize).unwrap_or(0));
    let needed = footprint.saturating_add(HEADROOM);
    if free < needed {
        return Err(format!(
            "refused: {} has {} MiB free, the run needs {} MiB (planned {} MiB + 4 GiB)",
            canonical.display(),
            free >> 20,
            needed >> 20,
            footprint >> 20
        ));
    }
    if probe.as_path() != dir {
        return Err(format!("{} does not exist", dir.display()));
    }
    Ok(DirFacts {
        canonical,
        kind: if tmpfs { "tmpfs" } else { "data-db" },
        free_bytes: free,
        needed_bytes: needed,
    })
}

#[cfg(target_os = "linux")]
fn nearest_existing(dir: &Path) -> Result<PathBuf, String> {
    let mut at = dir.to_path_buf();
    loop {
        if at.exists() {
            return Ok(at);
        }
        if !at.pop() {
            return Err(format!("{}: no existing ancestor", dir.display()));
        }
    }
}

/// The run's own directory; everything the run wrote is removed on drop,
/// also when the run failed or panicked.
pub struct RunDir {
    path: PathBuf,
}

impl RunDir {
    /// Create `<parent>/dot-logger-throughput-<pid>-<nanos>` after checking
    /// `parent`, and check the new directory too (the writing context).
    pub fn create(parent: &Path, footprint: u64) -> Result<(Self, DirFacts), String> {
        let facts = check(parent, footprint)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = facts.canonical.join(format!(
            "dot-logger-throughput-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir(&path).map_err(|e| format!("create {}: {e}", path.display()))?;
        let run = Self { path };
        let again = check(&run.path, footprint)?;
        Ok((run, again))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for RunDir {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            eprintln!("cleanup of {} failed: {error}", self.path.display());
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::useless_conversion)]
    fn refuses_a_directory_that_is_not_tmpfs_or_the_db_device() {
        // The build directory of the test run is on a real disk, not /data/db
        // on every machine that runs this; only assert when it is neither.
        let here = std::env::current_dir().unwrap();
        let meta = std::fs::metadata(&here).unwrap();
        let tmpfs = rustix::fs::statfs(&here)
            .map(|s| i64::from(s.f_type) == TMPFS_MAGIC)
            .unwrap_or(false);
        let db = std::fs::metadata(DB_MOUNT).ok().map(|m| m.dev()) == Some(meta.dev());
        if !tmpfs && !db {
            assert!(check(&here, 0).unwrap_err().starts_with("refused"));
        }
    }

    #[test]
    fn a_missing_directory_under_a_bad_filesystem_is_refused_for_the_filesystem() {
        let home = std::env::var("HOME").unwrap_or_default();
        let missing = Path::new(&home).join("tmp-x-does-not-exist");
        let message = check(&missing, 0).unwrap_err();
        // Either refused for the device, or (a home on tmpfs) for not existing.
        assert!(message.starts_with("refused") || message.contains("does not exist"));
    }

    #[test]
    fn the_db_mount_is_accepted_when_it_exists() {
        // Read-only: statfs and stat, nothing is created.
        if Path::new(DB_MOUNT).is_dir() {
            let facts = check(Path::new(DB_MOUNT), 0).unwrap();
            assert!(facts.kind == "data-db" || facts.kind == "tmpfs");
        }
    }

    #[test]
    fn run_dir_is_removed_on_drop() {
        let shm = Path::new("/dev/shm");
        if !shm.is_dir() {
            return;
        }
        let (run, facts) = RunDir::create(shm, 0).unwrap();
        assert_eq!(facts.kind, "tmpfs");
        let path = run.path().to_path_buf();
        std::fs::write(path.join("x"), b"x").unwrap();
        drop(run);
        assert!(!path.exists());
    }
}

#[cfg(all(test, not(target_os = "linux")))]
mod other_target_tests {
    use super::*;

    #[test]
    fn every_directory_is_refused() {
        let refusal = check(&std::env::temp_dir(), 0).err().unwrap_or_default();
        assert!(refusal.starts_with("refused"), "{refusal}");
    }
}
