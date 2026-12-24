#!/usr/bin/env python3
"""Every logger in turn, order rotated each round; files on tmpfs, removed after each run.
The number of records in the file is checked for every throughput run."""
import json, os, pathlib, subprocess, sys, tempfile, time
B = pathlib.Path("/data/build/logcmp"); OUT = B / "out" / "runs.jsonl"
L = {n: [str(B / "bin" / n)] for n in ("quill", "fmtlog", "nanolog", "spdlog")} | {n: [str(B / "bin/rsbench")] for n in ("dot-logger", "tracing")}
def one(name, mode, arg):
    with tempfile.TemporaryDirectory(prefix="logcmp.", dir="/dev/shm") as d:
        f = f"{d}/log"
        if name == "dot-logger": os.mkdir(f)
        cmd = L[name] + [mode, str(arg), f] + ([name] if "rsbench" in L[name][0] else [])
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=100)
        out = json.loads([l for l in r.stdout.splitlines() if l.startswith("{")][-1])
        if r.returncode: sys.exit(f"{name}: {r.returncode} {r.stderr[-300:]}")
        if name != "dot-logger":  # dot-logger checks its own completion count
            if name == "nanolog":
                n = int(subprocess.run(f"{B}/bin/nanodec {f} | grep -c mnopq", shell=True, capture_output=True, text=True).stdout)
            else:
                n = sum(b.count(b"\n") for b in iter(lambda h=open(f, "rb"): h.read(1 << 24), b""))
            out["found"] = n
        out["file_bytes"] = sum(p.stat().st_size for p in ([pathlib.Path(f)] if os.path.isfile(f) else pathlib.Path(f).rglob("*")) if p.is_file())
        out["at"] = time.strftime("%Y-%m-%dT%H:%M:%S%z"); return out
names = list(L)
with open(OUT, "a") as o:
    for i in range(5):
        for n in names[i:] + names[:i]:
            jobs = [("thr", 2_000_000)] + ([("lat", 10), ("lat", 1000)] if i < 3 else [])
            for mode, arg in jobs:
                o.write(json.dumps({"round": i, **one(n, mode, arg)}) + "\n"); o.flush()
