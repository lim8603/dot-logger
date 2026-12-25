#!/usr/bin/env python3
"""mutants.py WORK_DIR : break one guarantee of the publication path at a time (EV-193) and
run its tests. Every mutant has to fail. Works in copies below WORK_DIR, four at a time."""
import concurrent.futures as cf, pathlib, queue, re, subprocess, sys, time
ROOT = pathlib.Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip())
WORK = pathlib.Path(sys.argv[1]); S = "crates/dot-logger/src/"
R, D, H = S + "storage/retention.rs", S + "logger/deleter.rs", S + "logger/host.rs"
M = [
    ("none (the code as it is)", R, "", ""),
    ("publish_file: no file sync", R, "    file.sync_all()?;\n    drop(file);", "    drop(file);"),
    ("publish_file: sync error ignored", R, "    file.sync_all()?;\n    drop(file);", "    let _ = file.sync_all();\n    drop(file);"),
    ("publish_file: renamed before the sync", R, "    file.sync_all()?;\n    drop(file);\n    rename_new(active, closed)?;", "    rename_new(active, closed)?;\n    file.sync_all()?;\n    drop(file);"),
    ("publish_file: no directory sync", R, "    sync_dir(closed.parent().ok_or(io::ErrorKind::InvalidInput)?)", "    let _ = sync_dir; Ok(())"),
    ("thread always answers Ok", D, "try_send(file.publish())", "try_send(file.publish().or(Ok(())))"),
    ("publication without an answer counts as Ok", D, 'result.unwrap_or_else(|| Err(io::Error::other("publishing a file was interrupted")))', "result.unwrap_or(Ok(()))"),
    ("host does not poll", H, "if target.log.poll_published().is_err() {", "if false {"),
    ("host does not mark the output", H, "if target.log.poll_published().is_err() {\n                flags.io_failed.store(true, Ordering::Release);\n                target.status.fail();", "if target.log.poll_published().is_err() {"),
    ("no 64 MiB limit", R, "pending.sum::<u64>().saturating_add(next) > MAX_PENDING_BYTES", "pending.sum::<u64>().saturating_add(next) == u64::MAX"),
    ("no limit of four files", R, "pending.len() >= MAX_PENDING_FILES", "pending.len() > 1000"),
    ("a ring deletes an unpublished file", R, "self.pending.iter().any(|(pending, _)| *pending == seq)", "self.pending.iter().any(|(pending, _)| *pending == u64::MAX && seq == 0)"),
    ("a failure does not stop the log", R, "Some(Err(e)) => {\n                    self.poisoned = true;", "Some(Err(e)) => {"),
    ("the failed file stays listed", R, "self.catalog.closed.retain(|s| s.sequence < sequence);", "let _ = sequence;"),
    ("a barrier ignores unpublished files", R, "log.pending.front().is_some_and(|(n, _)| *n <= last)", "log.pending.front().is_some_and(|(n, _)| *n < last && *n == u64::MAX)"),
    ("the end does not wait", R, "self.settle(|_| true)?;\n        self.publish(now, false)?;", "self.publish(now, false)?;"),
    ("a waiting sync ahead keeps the file (RV-515)", D, "file: Arc::downgrade(&self.file),", "file: { std::mem::forget(Arc::clone(&self.file)); Arc::downgrade(&self.file) },"),
    ("a full disk does not wait for a running sync ahead (RV-515)", D, "        while self.syncing.load(Ordering::Acquire) {", "        while false {"),
    ("space not read again after a sync ahead (RV-515)", D, "            || self.syncing.load(Ordering::Acquire);", "            || false;"),
]
copies = queue.Queue()
for i in range(4):
    c = WORK / f"copy{i}"; c.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rsync", "-a", "--delete", "--exclude", "/target", "--exclude", ".git", "--exclude", ".cowork", f"{ROOT}/", str(c)], check=True); copies.put(c)
def run(m):
    name, file, old, new = m; c = copies.get()
    try:
        path = c / file; text = path.read_text()
        if old and text.count(old) != 1: return name, f"NOT APPLIED ({text.count(old)} matches)"
        path.write_text(text.replace(old, new) if old else text); t = time.time()
        cargo = ["cargo", "test", "-p", "dot-logger", "--locked", "--no-fail-fast", "--target-dir", str(c / "target"), "--lib", "--test", "tc_005_retention", "--", "deleter", "retention", "publi", "deletion", "barrier", "ring", "unsynced"]
        try: r = subprocess.run(["timeout", "150"] + cargo, cwd=c, capture_output=True, text=True)
        finally: path.write_text(text)
        failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", r.stdout, re.M)))
        passed = sum(int(n) for n in re.findall(r"(\d+) passed", r.stdout))
        if r.returncode == 124: return name, "caught: a test hangs"
        if r.returncode and not failed: return name, "DOES NOT BUILD " + r.stderr[-600:]
        return name, (f"caught by {', '.join(f.split('::')[-1] for f in failed)}" if failed else f"passes ({passed} tests)")
    finally: copies.put(c)
with cf.ThreadPoolExecutor(4) as pool:
    for name, result in pool.map(run, M): print(f"{name}: {result}", flush=True)
