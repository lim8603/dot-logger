#!/usr/bin/env python3
"""out.py SET ROUNDS: every kind of outbench on the SSD in turn, one JSON line a run in out.jsonl."""
import fcntl, json, shutil, subprocess, sys, tempfile, time
S, rounds = sys.argv[1], int(sys.argv[2]); T = "/data/build/t065/s7"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
K = [(k, 100) for k in ("f1", "tap0", "p2", "f2", "p4", "f4", "b2", "n0", "n1", "fn1")] + [(k, 500) for k in ("f1", "tap0", "p2", "f2", "b2")]
begun = time.time()
for i in range(rounds):
    for k, r in (K if (i + (S == "b")) % 2 == 0 else K[::-1]):
        d = tempfile.mkdtemp(prefix="s7.", dir="/data/db")
        try:
            p = subprocess.run([f"{T}/t-bench/release/outbench", k, str(r), "1.2", d, f"{T}/t-tp/release/dot-logger-throughput"], capture_output=True, text=True, timeout=60)
            if p.returncode: sys.exit(f"{k} {r}: {p.stderr[-400:]}")
            v = json.loads(p.stdout); c = v.pop("client"); v["client"] = c and {"gap_records": sum(x["gap_records"] for x in c), "duplicates": sum(x["duplicates"] for x in c)}
            open(f"{T}/out.jsonl", "a").write(json.dumps(dict(set=S, round=i) | v) + "\n")
        finally: shutil.rmtree(d)
print(S, "took %.0f s" % (time.time() - begun))
