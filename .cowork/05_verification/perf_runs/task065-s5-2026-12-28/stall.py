#!/usr/bin/env python3
"""stall.py OUT: one synchronization takes STALL_MS longer; what is refused. The load sleeps most of the time, so four run at a time."""
import concurrent.futures as cf, fcntl, json, os, subprocess, sys, tempfile
B = "/data/build/t065/s5/bin"; lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
def run(j):
    k, ms, b, i = j
    with tempfile.TemporaryDirectory(prefix="s5.", dir="/dev/shm") as d:
        p = subprocess.run([f"{B}/rawbench-{b}", k, "2", d], env=os.environ | dict(LD_PRELOAD="/data/build/t065/s4/bin/stall.so", STALL_AT_MS="800", STALL_MS=str(ms)), capture_output=True, text=True, check=True)
        return json.loads(p.stdout) | dict(stall_ms=ms, bin=b, round=i, set="stall")
jobs = [(k, ms, b, i) for k in ("raw64k", "mixed", "events") for ms in (0, 100, 150, 200, 300, 400) for i in range(3) for b in ("s4", "s5")]
with cf.ThreadPoolExecutor(4) as x: R = list(x.map(run, jobs))
open(sys.argv[1], "a").writelines(json.dumps(r) + "\n" for r in R)
for k in ("raw64k", "mixed", "events"):
    for ms in (0, 100, 150, 200, 300, 400):
        print(k, ms, {b: [(r["refused_small"], r["refused_raw"]) for r in R if (r["kind"], r["stall_ms"], r["bin"]) == (k, ms, b)] for b in ("s4", "s5")})
