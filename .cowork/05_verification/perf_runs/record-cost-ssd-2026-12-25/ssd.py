#!/usr/bin/env python3
"""The file cases of record-cost-2026-12-24 on an SSD (/data/db, ext4).

  ssd.py plan                         expected bytes written, nothing starts
  ssd.py run BEFORE AFTER [ROUNDS]    alternate both binaries, append to runs.jsonl
  ssd.py table                        print the table of runs.jsonl

The bytes are read from the device's sector counter. A run that would pass CAP
together with everything written since the first run does not start, and a
watcher kills a run that passes it anyway.
"""
import hashlib, json, os, pathlib, re, signal, statistics, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
RUNS = HERE / "runs.jsonl"
LOCK = "/tmp/dot-logger-measure.lock"
MOUNT = "/data/db"
CAP = 14_500_000_000
H6_PER_K = 5000 * 256 + 10 * 65536
OVERHEAD = 90  # bytes per record in the file, for the estimate only
# name: (profile, load flag, load before, load after, seconds, expected accepted/s before, after)
CASES = {
    "256 B, full load": ("size:256", "--rate", 2_500_000, 2_500_000, 2, 464_000, 2_180_000),
    "256 B, steady": ("size:256", "--rate", 400_000, 1_000_000, 2, 400_000, 1_000_000),
    "h6 mix, 1,002,000/s": ("h6", "--k", 200, 200, 2, 450_000, 1_002_000),
    "h6 mix, 250,500/s": ("h6", "--k", 50, 50, 2, 250_500, 250_500),
}


def expected(case, side):
    profile, _, _, _, seconds, before, after = CASES[case]
    n = (before if side == "before" else after) * seconds
    return n * ((H6_PER_K / 5010 if profile == "h6" else 256) + OVERHEAD)


def device():
    src = subprocess.run(["findmnt", "-no", "SOURCE", MOUNT], capture_output=True, text=True, check=True).stdout.strip()
    root = subprocess.run(["findmnt", "-no", "SOURCE", "/"], capture_output=True, text=True, check=True).stdout.strip()
    if not src or src == root:
        sys.exit(f"{MOUNT} is not a device of its own ({src})")
    name = os.path.basename(src)
    # nvme1n1p1 -> nvme1n1, sda1 -> sda
    dev = re.sub(r"p\d+$", "", name) if name.startswith("nvme") else re.sub(r"\d+$", "", name)
    if not os.path.exists(f"/sys/block/{dev}/stat"):
        sys.exit(f"no sector counter for {src}")
    return dev


def written(dev):
    return int(open(f"/sys/block/{dev}/stat").read().split()[6]) * 512


def one(dev, start, binary, case, side):
    profile, flag, before, after, seconds, *_ = CASES[case]
    subprocess.run(["sync", "-f", MOUNT], check=True)
    time.sleep(3)
    load = before if side == "before" else after
    at = written(dev)
    if at - start + expected(case, side) > CAP:
        sys.exit(f"stop: {case} {side} would pass {CAP / 1e9:.0f} GB ({(at - start) / 1e9:.1f} used)")
    started = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    with tempfile.TemporaryDirectory(prefix="record-cost.", dir=MOUNT) as d:
        cmd = [binary, "--mode", "file", "--profile", profile, flag, str(load), "--seconds", str(seconds), "--dir", d]
        with tempfile.TemporaryFile("w+") as out:
            p = subprocess.Popen(cmd, stdout=out, stderr=subprocess.DEVNULL)
            try:
                while p.poll() is None:
                    if written(dev) - start > CAP:
                        sys.exit("stop: the write budget is used")
                    time.sleep(0.1)
            finally:
                p.kill()
                p.wait()
            if p.returncode != 0:
                sys.exit(f"{case}: exit {p.returncode}")
            out.seek(0)
            r = json.loads(out.read())
    if "error" in r:
        sys.exit(f"{case}: {r['error']}")
    subprocess.run(["sync", "-f", MOUNT], check=True)
    return {
        "started": started, "seconds": seconds, "load": load,
        "generated": r["rt"]["generated"], "accepted": r["rt"]["accepted"], "refused": r["rt"]["refused"],
        "lossless": r["lossless"], "failed": r["failed"], "is_success": (r["file"] or {}).get("is_success"),
        "device_bytes": written(dev) - at,
        "cpu_ms": {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"] if t["thread"].startswith("dot-logger")},
    }


def run(before, after, n):
    # An exception, so the running binary is stopped and its directory removed.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    dev = device()
    sha = {b: hashlib.sha256(open(b, "rb").read()).hexdigest()[:16] for b in (before, after)}
    start, seq = written(dev), 0
    with open(RUNS, "x") as f:
        for i in range(n):
            for case in CASES:
                # Which side goes first changes with each round.
                for side in ("before", "after") if i % 2 == 0 else ("after", "before"):
                    seq += 1
                    b = before if side == "before" else after
                    f.write(json.dumps({"seq": seq, "case": case, "side": side, "sha256": sha[b],
                                        **one(dev, start, b, case, side)}) + "\n")
                    f.flush()
    print(f"written to {dev}: {(written(dev) - start) / 1e9:.1f} GB")


def table():
    rows = [json.loads(line) for line in open(RUNS)]
    cpu = lambda name: lambda r: next(v for k, v in r["cpu_ms"].items() if name in k) * 1e6 / r["accepted"]
    print("| case | value | before | after |\n|---|---|---|---|")
    for case in CASES:
        for name, value in (("requested, 10,000/s", lambda r: r["load"] * (5010 if case[0] == "h" else 1) / 1e4),
                            ("accepted, 10,000/s", lambda r: r["accepted"] / r["seconds"] / 1e4),
                            ("refused", lambda r: r["refused"]),
                            ("IO thread, ns/record", cpu("-io")), ("host thread, ns/record", cpu("-host")),
                            ("device, GB", lambda r: r["device_bytes"] / 1e9)):
            cells = []
            for side in ("before", "after"):
                v = [value(r) for r in rows if r["case"] == case and r["side"] == side]
                cells.append(f"{statistics.mean(v):,.4g} ({min(v):,.4g} - {max(v):,.4g}), n={len(v)}")
            print(f"| {case} | {name} | {cells[0]} | {cells[1]} |")


if len(sys.argv) >= 4 and sys.argv[1] == "run":
    # The whole comparison is one measurement: hold the lock throughout.
    if os.environ.get("SSD_LOCKED") != "1":
        os.execvpe("flock", ["flock", LOCK, sys.executable, *sys.argv], {**os.environ, "SSD_LOCKED": "1"})
    run(sys.argv[2], sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 3)
elif sys.argv[1:] == ["plan"]:
    total = sum(expected(c, s) for c in CASES for s in ("before", "after"))
    print(f"{device()}: {total / 1e9:.2f} GB a round, cap {CAP / 1e9:.0f} GB")
elif sys.argv[1:] == ["table"]:
    table()
else:
    sys.exit(__doc__)
