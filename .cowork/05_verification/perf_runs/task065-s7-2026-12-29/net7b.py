#!/usr/bin/env python3
"""net7b.py SET ROUNDS OUT (middle rates and three subscribers): received rate and gaps of tests/throughput, base and new in turn."""
import fcntl, json, subprocess, sys
S, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]; T = "/data/build/t065/s7"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
C = {"256-240k": ("size:256", 240000, 512), "256-300k": ("size:256", 300000, 512), "256-400k": ("size:256", 400000, 512), "3sub-256-60k": ("size:256", 60000, 512), "3sub-256-200k": ("size:256", 200000, 512)}
for i in range(rounds):
    for c, (p, rate, w) in C.items():
        for b, t in (("base", "t-tpbase"), ("new", "t-tp"))[:: 1 if (i + (S == "b")) % 2 == 0 else -1]:
            o = subprocess.run([f"{T}/{t}/release/dot-logger-throughput", "--mode", "net", "--profile", p, "--rate", str(rate), "--seconds", "2", "--ack-window", str(w), "--window-mib", "8"] + (["--subscribers", "3"] if c.startswith("3sub") else []), capture_output=True, text=True, timeout=60)
            r = json.loads(o.stdout); k = {n: sum(x[n] for x in r["clients"]) for n in ("unique_total", "gap_records", "duplicates")}
            open(out, "a").write(json.dumps(dict(set=S, round=i, case=c, bin=b, rx=k["unique_total"] / 2, gap=k["gap_records"], dup=k["duplicates"])) + "\n")
