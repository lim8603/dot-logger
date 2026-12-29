#!/usr/bin/env python3
"""Is this version slower than an earlier one? (TASK-068 S2)

Builds the bench in tests/slowdown against two versions of dot-logger and runs
them in turn on this machine:

  write   CPU of a record (instructions and cycles, of the whole process and
          of the calling thread), for each way records take to a file
  calls   how long one `try_log` takes
  read    a full query and a replay, from memory and from the disk with a cold
          page cache

Each version reads the files it wrote itself. That is the point: in TASK-067 a new
layout of the files made an unchanged reader two to three times slower.

A figure counts as slower when both the median and the best round of a set are above
its limit (LIMITS), and are so again in a second set, which runs only what the first
one found. What disturbs a run only ever adds to it, so the best round has to agree. A
slowdown that comes and goes from one round to the next is therefore not found.

Usage:
  scripts/check-slowdown.py [BASE] [--head REF]

BASE is a commit or tag, by default the newest release tag. HEAD is by default the
working tree with its uncommitted and new files. Run it at the end of a stage against
the commit the stage began with, and before a release against the last release.

Exit code: 0 nothing slower, 1 something slower, 2 the check could not run, 3 other
programs used too much CPU for a verdict.

Linux only, needs `kernel.perf_event_paranoid` of 1 or less. Nothing else should run
meanwhile; a run beside more than half a core of other work is repeated. The builds stay
in $CARGO_TARGET_DIR/slowdown (about 200 MB a version) for the next time.
"""

import argparse
import concurrent.futures
import fcntl
import glob
import json
import os
import pathlib
import platform
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
BENCH = "tests/slowdown"
LOCK = "/tmp/dot-logger-measure.lock"
HZ = os.sysconf("SC_CLK_TCK")
MOST_OUTSIDE = 0.5  # cores
TRIES = 4

# name: (writers, files, io_threads, bytes, records/s of a writer, seconds)
SHAPES = {
    "one writer": (1, 1, 1, 256, 100_000, 0.9),
    "8 writers": (8, 1, 1, 256, 25_000, 0.9),
    "4 KiB": (1, 1, 1, 4096, 20_000, 0.9),
    "4 files": (4, 4, 1, 256, 25_000, 0.9),
    # More than one file thread for several files: over the dispatcher.
    "dispatched": (4, 4, 2, 256, 25_000, 0.9),
    "1,000 a second": (1, 1, 1, 256, 1_000, 2.0),
}
CALLS = {"one writer": 100_000, "dispatched": 100_000}
READS = [("one writer", "warm"), ("one writer", "cold"), ("8 writers", "warm"), ("8 writers", "cold"),
         ("4 KiB", "warm"), ("4 KiB", "cold"), ("4 files", "warm")]

# Slower by more than this share counts. From comparing a version with itself.
LIMITS = {
    "instructions": 0.02,
    "caller_instructions": 0.02,
    "cycles": 0.08,
    "caller_cycles": 0.08,
    "p50": 0.15,
    "p99": 0.25,
    "p999": 0.50,
    "open_ns": 0.10,
    "query_ns": 0.10,
    "replay_ns": 0.10,
    "poll_p99": 0.25,
    "read_cost": 0.10,
}
# A query may read more bytes to make fewer calls. It weighs a call like this many
# bytes (BYTES_PER_READ in query/window.rs), so only the sum has a limit.
BYTES_PER_READ = 8192
# So few records that waking up is all the cost: the cycles vary by a factor of two
# with what sleep does to the caches.
RARE = "1,000 a second"
RARE_LIMITS = {"caller_instructions": 0.03, "instructions": 0.15}


def stop(message):
    print(f"check-slowdown: {message}", file=sys.stderr)
    sys.exit(2)


def git(*args, **kwargs):
    done = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, **kwargs)
    if done.returncode:
        stop(f"git {args[0]}: {done.stderr.decode().strip()}")
    return done.stdout


def sync(files, target):
    """Make `target` hold exactly `files` (path -> bytes). Unchanged files keep their time, changed ones get the
    present: cargo goes by it, and the times git gives would leave a stale build."""
    for old in [p for p in target.rglob("*") if p.is_file() or p.is_symlink()]:
        if str(old.relative_to(target)) not in files:
            old.unlink()
    for name, data in files.items():
        path = target / name
        if not path.is_file() or path.read_bytes() != data:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)


def source(ref):
    """The files of a version but for the hidden folders: path -> bytes."""
    if ref is None:
        names = git("ls-files", "-z", "--cached", "--others", "--exclude-standard").decode().split("\0")
        return {n: (ROOT / n).read_bytes() for n in names if n and n[0] != "." and (ROOT / n).is_file()}
    files = {}
    with tempfile.TemporaryDirectory() as scratch:
        archive = git("archive", ref)
        subprocess.run(["tar", "-x", "-C", scratch], input=archive, check=True)
        for path in pathlib.Path(scratch).rglob("*"):
            name = str(path.relative_to(scratch))
            if path.is_file() and name[0] != ".":
                files[name] = path.read_bytes()
    return files


def build(side, ref, home):
    """Build the bench of the present checkout inside the version `ref` and return the program."""
    files = {n: d for n, d in source(ref).items() if not n.startswith(BENCH + "/")}
    for path in (ROOT / BENCH).rglob("*"):
        if path.is_file() and "target" not in path.relative_to(ROOT / BENCH).parts:
            files[str(path.relative_to(ROOT))] = path.read_bytes()
    # The versions of other crates are those the release was built and tested with.
    files[f"{BENCH}/Cargo.lock"] = files["Cargo.lock"]
    tree = home / side / "src"
    sync(files, tree)
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}
    env["CARGO_TARGET_DIR"] = str(home / side / "target")
    toolchain = "+" + toolchain_channel()
    done = subprocess.run(["cargo", toolchain, "build", "--release", "--quiet"], cwd=tree / BENCH, env=env)
    if done.returncode:
        stop(f"the bench does not build against {side} ({ref or 'working tree'}): does that version have the API it uses?")
    return home / side / "target/release/dot-logger-slowdown"


def toolchain_channel():
    for line in (ROOT / "rust-toolchain.toml").read_text().splitlines():
        if line.startswith("channel"):
            return line.split('"')[1]
    stop("rust-toolchain.toml names no channel")


def cpu_seconds():
    """CPU seconds of every process but this one: pid -> (its own, its own and its waited-for children's)."""
    used = {}
    for stat in glob.glob("/proc/[0-9]*/stat"):
        try:
            with open(stat) as f:
                text = f.read()
        except OSError:
            continue  # gone since the listing
        own, waited = (sum(map(int, text.rsplit(")", 1)[1].split()[i:i + 2])) / HZ for i in (11, 13))
        used[int(text.split()[0])] = (own, own + waited)
    used.pop(os.getpid(), None)
    return used


def outside(before, after):
    """CPU seconds other programs used between two readings. What ran and ended in between has gone to the parent
    that waited for it, so the sums count it; a process nobody waited for lowers them, so what the living used
    is the least it can be."""
    sums = sum(v[1] for v in after.values()) - sum(v[1] for v in before.values())
    living = sum(max(0, v[0] - before.get(pid, (0, 0))[0]) for pid, v in after.items())
    return max(sums, living)


def not_a_number(text):
    raise ValueError(f"the bench reported {text}")


def run(program, *args):
    """One run of the bench: its numbers, and the cores other programs used meanwhile."""
    begun, before = time.monotonic(), cpu_seconds()
    child = subprocess.Popen([program, *map(str, args)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        out, err = child.communicate(timeout=300)
    finally:
        # However this ends, nothing goes on writing to a folder about to be removed.
        child.kill()
        child.wait()
    after, took = cpu_seconds(), time.monotonic() - begun
    if child.returncode:
        stop(f"{' '.join(map(str, args))}: exit {child.returncode}: {err.strip()[-600:]}")
    figures = json.loads(out, parse_constant=not_a_number)
    if figures.pop("refused", 0):
        stop(f"{program}: records refused at a rate this machine should bear ({' '.join(map(str, args))})")
    return figures, outside(before, after) / took


class Check:
    def __init__(self, programs, memory, disk, log):
        self.programs, self.memory, self.disk, self.log = programs, memory, disk, log
        self.noisy = []

    def quiet(self, side, shape, mode, folder, *args):
        """Repeat a run that other programs disturbed; keep the last one and remember it if none was quiet."""
        for left in reversed(range(TRIES)):
            if mode != "read":  # a second log beside the first would be read with it
                for old in pathlib.Path(folder).iterdir():
                    shutil.rmtree(old)
            figures, cores = run(self.programs[side], mode, folder, *args)
            if cores <= MOST_OUTSIDE:
                return figures
            if left:
                time.sleep(5)
        self.noisy.append(f"{mode} {shape} ({side}, {cores:.1f} cores)")
        return figures

    def side(self, side, jobs):
        """Every figure of one version once: (kind, shape, how, figure) -> value."""
        found = {}
        keep = lambda job, figures: found.update({(*job, k): v for k, v in figures.items() if k != "records"})
        for shape, (*form, rate, seconds) in SHAPES.items():
            reads = [j for j in jobs if j[0] == "read" and j[1] == shape]
            if ("write", shape, "") not in jobs and not reads:
                continue
            with tempfile.TemporaryDirectory(prefix="slowdown.", dir=self.memory) as d:
                figures = self.quiet(side, shape, "write", d, *form, rate, seconds)
                keep(("write", shape, ""), figures)
                for job in reads:
                    if job[2] == "cold":
                        with tempfile.TemporaryDirectory(prefix="slowdown.", dir=self.disk) as cold:
                            place = shutil.copytree(d, cold + "/log")
                            back = self.quiet(side, shape, "read", place, form[0], form[1], "cold")
                    else:
                        back = self.quiet(side, shape, "read", d, form[0], form[1], "warm")
                    if back["records"] != figures["records"]:
                        stop(f"{side}, {shape}: {figures['records']} written, {back['records']} read")
                    back["read_cost"] = back["reads"] * BYTES_PER_READ + back["bytes"]
                    keep(job, back)
        for shape, count in CALLS.items():
            if ("calls", shape, "") in jobs:
                with tempfile.TemporaryDirectory(prefix="slowdown.", dir=self.memory) as d:
                    keep(("calls", shape, ""), self.quiet(side, shape, "calls", d, *SHAPES[shape][:4], count))
        return found

    def rounds(self, name, count, jobs):
        """`count` rounds, the versions in turn: figure -> side -> values."""
        values = {}
        for i in range(count):
            for side in ("base", "head") if i % 2 == 0 else ("head", "base"):
                for key, value in self.side(side, jobs).items():
                    values.setdefault(key, {"base": [], "head": []})[side].append(value)
                    self.log.write(json.dumps({"set": name, "round": i, "side": side, "figure": key, "value": value}) + "\n")
            self.log.flush()
            print(f"  set {name}: round {i + 1} of {count} done ({time.strftime('%H:%M:%S')})", flush=True)
        return values


def change(sides, of=statistics.median):
    base, head = (of(sides[s]) for s in ("base", "head"))
    return head / base - 1 if base else 0.0 if head == base else float("inf")


def limit(key):
    return RARE_LIMITS.get(key[3], float("inf")) if key[1] == RARE else LIMITS.get(key[3], float("inf"))


def slower(values):
    return [k for k, sides in values.items() if min(change(sides), change(sides, min)) > limit(k)]


def show(value):
    return f"{value:.4f}" if value < 1 else f"{value:.1f}" if value < 1000 else f"{value:,.0f}"


def table(values, marked):
    print(f"\n{'':2}{'what':34}{'figure':21}{'base':>10}{'head':>10}{'change':>9}   range of base / head")
    for key, sides in sorted(values.items()):
        base, head = (sides[s] for s in ("base", "head"))
        what = " ".join(filter(None, key[:3]))
        span = " / ".join(f"{show(min(v))} - {show(max(v))}" for v in (base, head))
        print(f"{'! ' if key in marked else '  '}{what:34}{key[3]:21}{show(statistics.median(base)):>10}"
              f"{show(statistics.median(head)):>10}{change(sides):+9.1%}   {span}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("base", nargs="?", help="commit or tag to compare with (default: the newest release tag)")
    parser.add_argument("--head", help="commit to check (default: the working tree)")
    parser.add_argument("--rounds", type=int, default=3, help="rounds of a set (default 3)")
    parser.add_argument("--memory", default="/dev/shm", help="folder on a RAM disk, needs 1 GB")
    parser.add_argument("--disk", help="folder on the disk to read from (default: the build folder)")
    parser.add_argument("--out", help="file for every single value, one JSON line each")
    a = parser.parse_args()
    if a.rounds < 1:
        parser.error("--rounds must be at least 1")
    if platform.system() != "Linux":
        stop("Linux only")
    if int(pathlib.Path("/proc/sys/kernel/perf_event_paranoid").read_text()) > 1:
        stop("no hardware counters: set kernel.perf_event_paranoid to 1")
    base = a.base or git("describe", "--tags", "--abbrev=0", "--match", "v*").decode().strip()
    names = {"base": git("rev-parse", "--short", f"{base}^{{commit}}").decode().strip()}
    names["head"] = git("rev-parse", "--short", f"{a.head or 'HEAD'}^{{commit}}").decode().strip()
    if a.head is None and git("status", "--porcelain").strip():
        names["head"] += " with uncommitted changes"
    home = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "slowdown"
    home.mkdir(parents=True, exist_ok=True)
    disk = a.disk or str(home)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(2))  # an exception, so that everything is cleaned up
    lock = open(LOCK, "a")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        stop(f"another measurement holds {LOCK}")

    print(f"base {base} ({names['base']}), head {names['head']}; building", flush=True)
    began = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor() as pool:
        built = {side: pool.submit(build, side, ref, home) for side, ref in (("base", names["base"]), ("head", a.head))}
        programs = {side: b.result() for side, b in built.items()}
    print(f"built in {time.monotonic() - began:.0f} s")
    jobs = [("write", s, "") for s in SHAPES] + [("calls", s, "") for s in CALLS] + [("read", *r) for r in READS]
    cold = sum(w * rate * sec * (size + 60) for s, (w, _, _, size, rate, sec) in SHAPES.items() if (s, "cold") in READS)
    print(f"{a.rounds} rounds, about {a.rounds * 25} s and {2 * a.rounds * cold / 1e9:.0f} GB written to {disk}; "
          "a second set runs only if something looks slower", flush=True)
    out = open(a.out, "a") if a.out else tempfile.NamedTemporaryFile("w", prefix="slowdown-", suffix=".jsonl", dir=home, delete=False)
    out.write(json.dumps({"base": names["base"], "head": names["head"], "kernel": platform.release(),
                          "at": time.strftime("%FT%T%z")}) + "\n")
    check = Check(programs, a.memory, disk, out)
    confirmed = []
    try:
        first = check.rounds("1", a.rounds, jobs)
        suspects = slower(first)
        table(first, suspects)
        if suspects:
            print(f"\n{len(suspects)} above the limit (!); once more, only these", flush=True)
            again = check.rounds("2", a.rounds, {k[:3] for k in suspects})
    except BaseException:
        if not a.out:
            os.unlink(out.name)  # half a measurement
        raise
    if suspects:
        confirmed = [k for k in suspects if k in slower(again)]
        table({k: v for k, v in again.items() if k in suspects}, confirmed)
    print(f"\nevery value: {out.name}")
    if check.noisy:
        print(f"other programs used over {MOST_OUTSIDE} cores in {len(check.noisy)} runs: {', '.join(check.noisy[:5])}")
    for key in confirmed:
        print(f"SLOWER  {' '.join(filter(None, key))}: {change(first[key]):+.1%}, {change(again[key]):+.1%} (limit {limit(key):.0%})")
    if check.noisy:
        print("no verdict: run it again when the machine is quiet")
        return 3
    print("slower than before" if confirmed else "nothing slower")
    return 1 if confirmed else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        stop("interrupted")
    except Exception as e:  # exit code 1 would say "slower"
        stop(f"{type(e).__name__}: {e}")
