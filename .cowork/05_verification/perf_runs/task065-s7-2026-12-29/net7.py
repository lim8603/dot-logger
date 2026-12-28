#!/usr/bin/env python3
"""net7.py SET ROUNDS OUT: received rate and gaps of tests/throughput, base and new in turn."""
import fcntl, json, subprocess, sys
S, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]; T = "/data/build/t065/s7"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
C = {"256-max": ("size:256", 700000, 512), "4k-max": ("size:4096", 300000, 512), "64k-max": ("size:65536", 30000, 100), "256-140k": ("size:256", 140000, 512), "256-180k": ("size:256", 180000, 512), "4k-36k-w128": ("size:4096", 36000, 128)}
for i in range(rounds):
    for c, (p, rate, w) in C.items():
        for b, t in (("base", "t-tpbase"), ("new", "t-tp"))[:: 1 if (i + (S == "b")) % 2 == 0 else -1]:
            o = subprocess.run([f"{T}/{t}/release/dot-logger-throughput", "--mode", "net", "--profile", p, "--rate", str(rate), "--seconds", "2", "--ack-window", str(w), "--window-mib", "8"], capture_output=True, text=True, timeout=60)
            r = json.loads(o.stdout); k = r["clients"][0]
            open(out, "a").write(json.dumps(dict(set=S, round=i, case=c, bin=b, rx=k["unique_total"] / 2, gap=k["gap_records"], dup=k["duplicates"])) + "\n")
