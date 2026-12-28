#!/usr/bin/env python3
"""ab.py SET ROUNDS OUT NAME=BIN...: network kinds with each binary in turn (memory disk), one JSON line a run."""
import fcntl, json, shutil, subprocess, sys, tempfile
S, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]; B = [a.split("=") for a in sys.argv[4:]]
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
for i in range(rounds):
    for n, b in B if (i + (S == "b")) % 2 == 0 else B[::-1]:
        for k in ("n1", "fn1", "n3"):
            d = tempfile.mkdtemp(prefix="s7.", dir="/dev/shm")
            try:
                p = subprocess.run([b, k, "100", "1.2", d, "/data/build/t065/s7/t-tp/release/dot-logger-throughput"], capture_output=True, text=True, timeout=60)
                if p.returncode: sys.exit(p.stderr[-400:])
                v = json.loads(p.stdout); c = v.pop("client"); v["client"] = {"gap_records": sum(x["gap_records"] for x in c), "duplicates": sum(x["duplicates"] for x in c)}; v["kind"] = f"{k}-{n}"
                open(out, "a").write(json.dumps(dict(set=S, round=i) | v) + "\n")
            finally: shutil.rmtree(d)
