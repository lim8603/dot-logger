#!/usr/bin/env python3
"""stall.py OUT: one synchronization takes STALL_MS longer; what is refused. Sleeping load, four at a time."""
import concurrent.futures as cf, fcntl, json, os, subprocess, sys, tempfile
B = "/data/build/t065/s6/bin"; lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def run(j):
    k, ms, b, i = j
    with tempfile.TemporaryDirectory(prefix="s6.", dir="/dev/shm") as d:
        p = subprocess.run([f"{B}/rawbench-{b}", k, "2", d], env=os.environ | dict(LD_PRELOAD="/data/build/t065/s4/bin/stall.so", STALL_AT_MS="800", STALL_MS=str(ms)), capture_output=True, text=True, check=True)
        return json.loads(p.stdout) | dict(stall_ms=ms, bin=b, round=i)
K, M = ("small", "small5", "raw4k", "raw64k", "mixed", "events"), (0, 50, 100, 150, 200, 300, 400, 800)
with cf.ThreadPoolExecutor(4) as x: R = list(x.map(run, [(k, ms, b, i) for k in K for ms in M for i in range(2) for b in ("base", "head")]))
open(sys.argv[1], "a").writelines(json.dumps(r) + "\n" for r in R)
