#!/usr/bin/env python3
"""Compare two harness binaries (see mk.sh) and keep every run.

  measure.py run BEFORE AFTER [-n 3]   alternate both binaries, append to runs.jsonl
  measure.py table                     print the table of runs.jsonl (mean, min - max)

Files go to /dev/shm only. One run is one line: sequence, start time, binary
hash, conditions and the counts the table is computed from.
"""
import hashlib, json, pathlib, statistics, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
RUNS = HERE / "runs.jsonl"
LOCK = "/tmp/dot-logger-measure.lock"
# name: (mode, profile, load flag, load before, load after, seconds, window)
CASES = {
    "file 256 B, full load": ("file", "size:256", "--rate", 2_500_000, 2_500_000, 2, None),
    "file 256 B, highest rate with few refusals": ("file", "size:256", "--rate", 400_000, 1_800_000, 3, None),
    "file h6 mix, 1,002,000/s": ("file", "h6", "--k", 200, 200, 2, None),
    "net 4 KiB, full load": ("net", "size:4096", "--rate", 300_000, 300_000, 2, 512),
    "net 256 B, full load": ("net", "size:256", "--rate", 700_000, 700_000, 2, 512),
    "net 64 KiB, full load": ("net", "size:65536", "--rate", 30_000, 30_000, 2, 100),
    "net 4 KiB, 301 MB/s": ("net", "size:4096", "--rate", 73_500, 73_500, 5, 512),
    "net 256 B, 80,000/s": ("net", "size:256", "--rate", 80_000, 80_000, 3, 128),
}


def one(binary, case, side):
    mode, profile, flag, before, after, seconds, window = CASES[case]
    load = before if side == "before" else after
    cmd = ["flock", LOCK, binary, "--mode", mode, "--profile", profile, flag, str(load), "--seconds", str(seconds)]
    if window:
        cmd += ["--ack-window", str(window), "--window-mib", "8"]
    started = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    with tempfile.TemporaryDirectory(prefix="record-cost.", dir="/dev/shm") as d:
        out = subprocess.run(cmd + (["--dir", d] if mode == "file" else []), capture_output=True, text=True)
    r = json.loads(out.stdout)
    if "error" in r:
        sys.exit(f"{case}: {r['error']}")
    client = r["clients"][0] if r["clients"] else {}
    return {
        "started": started, "seconds": seconds, "load": load, "window": window,
        "generated": r["rt"]["generated"], "accepted": r["rt"]["accepted"], "refused": r["rt"]["refused"],
        "received": client.get("unique_total"), "received_bytes": client.get("unique_bytes"),
        "gap": client.get("gap_records"), "is_success": (r["file"] or {}).get("is_success"),
        "cpu_ms": {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"] if t["thread"].startswith("dot-logger")},
    }


def run(before, after, n):
    sha = {b: hashlib.sha256(open(b, "rb").read()).hexdigest()[:16] for b in (before, after)}
    seq = sum(1 for _ in open(RUNS)) if RUNS.exists() else 0
    with open(RUNS, "a") as f:
        for i in range(n):
            for case in CASES:
                # Which side goes first changes with each round.
                for side in ("before", "after") if i % 2 == 0 else ("after", "before"):
                    seq += 1
                    b = before if side == "before" else after
                    f.write(json.dumps({"seq": seq, "case": case, "side": side, "sha256": sha[b], **one(b, case, side)}) + "\n")
                    f.flush()


def table():
    rows = [json.loads(line) for line in open(RUNS)]
    def show(case, name, value):
        cells = []
        for side in ("before", "after"):
            v = [value(r) for r in rows if r["case"] == case and r["side"] == side]
            cells.append(f"{statistics.mean(v):,.4g} ({min(v):,.4g} - {max(v):,.4g}), n={len(v)}")
        print(f"| {case} | {name} | {cells[0]} | {cells[1]} |")
    print("| case | value | before | after |\n|---|---|---|---|")
    cpu = lambda name, count: lambda r: next(v for k, v in r["cpu_ms"].items() if name in k) * 1e6 / r[count]
    for case, (mode, *_ ) in CASES.items():
        if mode == "file":
            show(case, "accepted, 10,000/s", lambda r: r["accepted"] / r["seconds"] / 1e4)
            show(case, "refused", lambda r: r["refused"])
            show(case, "IO thread, ns/record", cpu("-io", "accepted"))
            show(case, "host thread, ns/record", cpu("-host", "accepted"))
        else:
            show(case, "received, 10,000/s", lambda r: r["received"] / r["seconds"] / 1e4)
            show(case, "received, MB/s", lambda r: r["received_bytes"] / r["seconds"] / 1e6)
            show(case, "gap", lambda r: r["gap"])
            show(case, "server thread, ns/record", cpu("-remo", "received"))
            show(case, "network thread, ns/record", cpu("-netw", "received"))


if len(sys.argv) >= 4 and sys.argv[1] == "run":
    run(sys.argv[2], sys.argv[3], int(sys.argv[5]) if len(sys.argv) > 5 else 3)
elif sys.argv[1:] == ["table"]:
    table()
else:
    sys.exit(__doc__)
