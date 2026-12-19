#!/usr/bin/env python3
"""TASK-053 S1: find the highest lossless rate per record size and mode.

Measurement driver only. For each (mode, profile) cell it runs the harness
`dot-logger-throughput` (tests/throughput) repeatedly, every step a full run:

  1. step up from --start by --factor while the run is lossless,
  2. then bisect between the last lossless and the first lossy rate until
     they differ by --resolution (relative), or --max-bisect runs.

The harness's own verdict (`lossless`, `failed`) decides each step; this
script never re-judges. A run the harness could not execute (refused
directory, start failure) stops the sweep: that is not an overload result.

Prints the estimated total time and bytes written before it starts
(--dry-run prints only that). A plan over 1 h or 200 GB needs --yes.
Each run's JSON line goes to `<out>/throughput-sweep-<utc>.jsonl`, and the
table is printed at the end.

Mode `tap` (the legacy tap baseline) is not searched: it is judged by its
gap ratio (TapReport gap / offered), so it runs --tap-repeats runs at the
fixed load --tap-rate (k for h6, records/s for a size) and prints the ratio's
mean, min and max over the repeats.

Profiles: `h6` (rate is the load factor k of 5,000 + 10 records/s) or a
record size in bytes (rate is records/s of one writer).

Build the harness first:
  cargo +1.96.0 build --release --locked -p dot-logger-throughput

Example (dry run, nothing starts):
  scripts/throughput-sweep.py --dir /dev/shm --out /tmp/sweep \\
      --modes file,file-net,net --profiles h6,64,256,4096,65536,1048576 --dry-run
"""

import argparse
import datetime
import json
import math
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
H6_BYTES_PER_K = 5000 * 256 + 10 * 65536  # nominal payload bytes/s at k = 1
# Setup (children, handshake) plus shutdown and cleanup around the window.
OVERHEAD_S = 10
MODES_WITH_FILE = {"file", "file-net", "tap"}
HOUR = 3600
GB = 10**9


def start_rate(profile):
    """First rate of a profile: about 20 MB/s of payload, bounded."""
    if profile == "h6":
        return 1.0
    return float(min(50000, max(50, int(20e6 / int(profile)))))


def run_bytes(profile, rate, seconds):
    per_s = rate * H6_BYTES_PER_K if profile == "h6" else rate * int(profile)
    return per_s * seconds


def bisect_steps(args):
    """Bisect runs after a bracket of relative width factor - 1."""
    ratio = max(1.0, (args.factor - 1.0) / args.resolution)
    return min(args.max_bisect, max(0, math.ceil(math.log2(ratio))))


def estimate(args):
    """Worst-case runs, seconds and SSD bytes of the whole sweep."""
    bisect = bisect_steps(args)
    # Worst: the first run fails (1), then step down (max_up), then bisect.
    runs_per_cell = 1 + args.max_up + bisect
    cells = len(args.modes) * len(args.profiles)
    tap_cells = args.modes.count("tap") * len(args.profiles)
    searched = cells - tap_cells
    total_s = (searched * runs_per_cell + tap_cells * args.tap_repeats) * (args.seconds + OVERHEAD_S)
    written = 0.0
    cap = args.assume_mbps * 1e6 * args.seconds
    for mode in args.modes:
        if mode not in MODES_WITH_FILE:
            continue
        for profile in args.profiles:
            if mode == "tap":
                rate = args.tap_rate if args.tap_rate else start_rate(profile)
                written += args.tap_repeats * min(run_bytes(profile, rate, args.seconds), cap)
                continue
            rate = start_rate(profile)
            for _ in range(args.max_up):
                written += min(run_bytes(profile, rate, args.seconds), cap)
                rate *= args.factor
            # The step-down run and the bisect runs, each at the cap at worst.
            written += (1 + bisect) * cap
    return cells, runs_per_cell, max(0.0, total_s), max(0.0, written)


def human_time(seconds):
    return f"{seconds / HOUR:.1f} h" if seconds >= HOUR else f"{seconds / 60:.0f} min"


def one_run(args, mode, profile, rate, log):
    cmd = [str(args.bin), "--mode", mode, "--seconds", str(args.seconds), "--seed", str(args.seed),
           "--shutdown-s", str(args.shutdown_s)]
    if profile == "h6":
        cmd += ["--profile", "h6", "--k", repr(rate)]
    else:
        cmd += ["--profile", f"size:{profile}", "--rate", repr(rate)]
    if mode in MODES_WITH_FILE:
        cmd += ["--dir", str(args.dir)]
    cmd += args.harness_args
    started = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")
    try:
        done = subprocess.run(cmd, capture_output=True, text=True,
                              timeout=args.seconds + args.shutdown_s + 180)
    except subprocess.TimeoutExpired:
        sys.exit(f"run timed out: {' '.join(cmd)}")
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("{")]
    if not lines:
        sys.exit(f"no JSON from {' '.join(cmd)} (exit {done.returncode}):\n{done.stderr[-2000:]}")
    result = json.loads(lines[-1])
    log.write(json.dumps({"started": started, "cmd": cmd, "exit": done.returncode, "result": result},
                         separators=(",", ":")) + "\n")
    log.flush()
    if done.returncode != 0 or "error" in result:
        sys.exit(f"harness could not run: {result.get('error', done.stderr[-500:])}")
    return result


def sweep_cell(args, mode, profile, log):
    """Highest lossless rate of one cell; returns (best, first_fail, runs)."""
    runs = []

    def ok(rate):
        result = one_run(args, mode, profile, rate, log)
        runs.append((rate, result))
        verdict = "lossless" if result["lossless"] else "LOSSY: " + "; ".join(result["failed"][:2])
        print(f"  {mode:8} {profile:>8} rate {rate:<12.4g} {verdict}", flush=True)
        return bool(result["lossless"])

    best, fail = None, None
    rate = start_rate(profile)
    for _ in range(args.max_up):
        if ok(rate):
            best = rate
            rate *= args.factor
        else:
            fail = rate
            break
        if rate > args.max_rate:
            break
    if best is None:
        # The first rate was already lossy: step down until one is not.
        rate = fail / args.factor
        for _ in range(args.max_up):
            if rate < args.min_rate:
                break
            if ok(rate):
                best = rate
                break
            fail = rate
            rate /= args.factor
    if best is not None and fail is not None:
        for _ in range(args.max_bisect):
            if (fail - best) / best <= args.resolution:
                break
            mid = (best + fail) / 2
            if ok(mid):
                best = mid
            else:
                fail = mid
    return best, fail, runs


def tap_cell(args, profile, log):
    """Repeat the tap at one fixed load; returns (rate, run results)."""
    rate = args.tap_rate if args.tap_rate else start_rate(profile)
    runs = []
    for i in range(args.tap_repeats):
        result = one_run(args, "tap", profile, rate, log)
        tap = result.get("tap") or {}
        runs.append(result)
        print(f"  tap      {profile:>8} rate {rate:<10.4g} run {i + 1}/{args.tap_repeats} "
              f"{tap.get('verdict_text', 'no tap report')}", flush=True)
    return rate, runs


def describe(profile, rate):
    if rate is None:
        return "-"
    if profile == "h6":
        return f"k={rate:.4g} ({rate * 5010:.0f} rec/s, {rate * H6_BYTES_PER_K / 1e6:.1f} MB/s)"
    return f"{rate:.0f} rec/s ({rate * int(profile) / 1e6:.1f} MB/s)"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--bin", type=pathlib.Path, default=TARGET / "release" / "dot-logger-throughput")
    p.add_argument("--dir", type=pathlib.Path, default=None,
                   help="file output parent, passed to the harness (tmpfs or the /data/db device); "
                        "required unless every mode is net")
    p.add_argument("--out", type=pathlib.Path, default=pathlib.Path("."),
                   help="where the JSONL log goes (default: current directory)")
    p.add_argument("--modes", default="file,file-net,net")
    p.add_argument("--profiles", default="h6,64,256,4096,65536,1048576")
    p.add_argument("--seconds", type=int, default=60)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--factor", type=float, default=2.0, help="step-up multiplier")
    p.add_argument("--resolution", type=float, default=0.05, help="stop bisecting at this relative gap")
    p.add_argument("--max-up", type=int, default=8)
    p.add_argument("--max-bisect", type=int, default=5)
    p.add_argument("--max-rate", type=float, default=1e9, help="never step above this rate")
    p.add_argument("--min-rate", type=float, default=1.0 / 64, help="never step below this rate")
    p.add_argument("--shutdown-s", type=int, default=30)
    p.add_argument("--assume-mbps", type=float, default=300.0,
                   help="payload MB/s a file run is assumed to reach, for the bytes estimate")
    p.add_argument("--tap-repeats", type=int, default=10, help="runs per tap cell")
    p.add_argument("--tap-rate", type=float, default=0.0,
                   help="fixed load of tap runs (k for h6, records/s for a size); default: the start rate")
    p.add_argument("--dry-run", action="store_true", help="print the estimate and stop")
    p.add_argument("--yes", action="store_true", help="accept a plan over 1 h or 200 GB")
    p.add_argument("harness_args", nargs=argparse.REMAINDER,
                   help="after `--`: extra flags for every run (e.g. --subscribers 2)")
    args = p.parse_args()
    args.modes = [m for m in args.modes.split(",") if m]
    args.profiles = [x for x in args.profiles.split(",") if x]
    args.harness_args = [a for a in args.harness_args if a != "--"]
    for m in args.modes:
        if m not in {"file", "file-net", "net", "tap"}:
            p.error(f"unknown mode {m}")
    for x in args.profiles:
        if x != "h6" and not (x.isdigit() and int(x) >= 9):
            p.error(f"profile {x}: h6 or a size in bytes (at least 9)")
    if not args.modes or not args.profiles:
        p.error("--modes and --profiles need at least one entry")
    if not args.factor > 1.0:
        p.error("--factor must be > 1")
    if not args.resolution > 0.0:
        p.error("--resolution must be > 0")
    if args.seconds < 1 or args.max_up < 1 or args.max_bisect < 0 or args.tap_repeats < 1:
        p.error("--seconds, --max-up, --tap-repeats must be >= 1 and --max-bisect >= 0")
    if args.assume_mbps <= 0:
        p.error("--assume-mbps must be > 0")
    # Flags the driver owns: a pass-through value would change the run behind
    # the estimate and the 1 h / 200 GB guard.
    owned = {"--mode", "--profile", "--k", "--rate", "--seconds", "--seed", "--dir", "--shutdown-s"}
    clash = sorted(owned.intersection(args.harness_args))
    if clash:
        p.error(f"{', '.join(clash)} are set by this driver, not passed through")
    if args.dir is None and any(m in MODES_WITH_FILE for m in args.modes):
        p.error("--dir is required for a mode with a file output")

    cells, runs, total_s, written = estimate(args)
    print(f"plan: {cells} cells x up to {runs} runs x ({args.seconds} s + {OVERHEAD_S} s)")
    print(f"estimated total time (worst case): {human_time(total_s)}  ({total_s:.0f} s)")
    print(f"estimated bytes written to {args.dir or '-'} (worst case, file modes, "
          f"{args.assume_mbps:.0f} MB/s cap): {written / GB:.0f} GB")
    if args.dry_run:
        return
    if (total_s > HOUR or written > 200 * GB) and not args.yes:
        sys.exit("over 1 h or 200 GB: ask first, then re-run with --yes")
    if not args.bin.exists():
        sys.exit(f"{args.bin} not built")
    args.out.mkdir(parents=True, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    log_path = args.out / f"throughput-sweep-{stamp}.jsonl"
    rows = []
    tap_rows = []
    with log_path.open("w") as log:
        for mode in args.modes:
            for profile in args.profiles:
                if mode == "tap":
                    rate, runs = tap_cell(args, profile, log)
                    tap_rows.append((profile, rate, runs))
                    continue
                best, fail, cell_runs = sweep_cell(args, mode, profile, log)
                lossy = next((r for rate, r in cell_runs if rate == fail), None)
                rows.append((mode, profile, best, fail, lossy["failed"][0] if lossy and lossy["failed"] else ""))
    print()
    print(f"{'mode':9} {'profile':>8}  {'highest lossless':44} first lossy / why")
    for mode, profile, best, fail, why in rows:
        print(f"{mode:9} {profile:>8}  {describe(profile, best):44} "
              f"{'-' if fail is None else f'{fail:.4g}'}  {why}")
    for profile, rate, runs in tap_rows:
        taps = [r.get("tap") or {} for r in runs]
        valid = [t["gap_ratio"] for t in taps if t.get("valid") and t.get("gap_ratio") is not None]
        no_tap = sum(1 for t in taps if not t)
        nothing = sum(1 for t in taps if t and t.get("offered", 0) == 0)
        unfinal = sum(1 for t in taps if t and not t.get("finalized"))
        cut = [t.get("cut", 0) for t in taps if t]
        unacked = [t.get("unacked", 0) for t in taps if t]
        head = f"tap {profile:>8} at {describe(profile, rate)}: {len(taps)} runs, {len(valid)} valid"
        if valid:
            head += (f", gap ratio mean {sum(valid) / len(valid):.3g} min {min(valid):.3g} "
                     f"max {max(valid):.3g} ({sum(1 for r in valid if r == 0)} with no gap)")
        print(head)
        print(f"    excluded: no tap report {no_tap}, offered==0 {nothing}, not finalized {unfinal}; "
              f"cut sum {sum(cut)} max {max(cut, default=0)} ({sum(1 for c in cut if c > 0)} runs > 0); "
              f"unacked sum {sum(unacked)} max {max(unacked, default=0)}")
    print(f"\nlog: {log_path}")


if __name__ == "__main__":
    main()
