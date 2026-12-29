#!/usr/bin/env python3
"""net.py OUT REPS: the lossless/maximum network rate of tests/throughput, base and head in turn (as task062-s4/net.py)."""
import fcntl, json, subprocess, sys
out, reps = sys.argv[1], int(sys.argv[2])
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
C = {"4k": ("size:4096", 300000, 2, 512), "256": ("size:256", 700000, 2, 512), "64k": ("size:65536", 30000, 2, 100), "256-80k": ("size:256", 80000, 3, 128), "4k-w128": ("size:4096", 36000, 3, 128)}
for i in range(reps):
    for c, (p, rate, s, w) in C.items():
        for b in ("base", "head")[:: 1 if i % 2 else -1]:
            o = subprocess.run([f"/data/build/t065/s6/target-{b}-tp/release/dot-logger-throughput", "--mode", "net", "--profile", p, "--rate", str(rate), "--seconds", str(s), "--ack-window", str(w), "--window-mib", "8"], capture_output=True, text=True)
            r = json.loads(o.stdout); assert "error" not in r, r
            k = r["clients"][0]
            open(out, "a").write(json.dumps(dict(case=c, bin=b, round=i, seconds=s, rx=k["unique_total"] / s, gap=k["gap_records"], raw=r)) + "\n")
