#!/usr/bin/env python3
"""filesmax.py SET ROUNDS OUT DIR NAME=BIN...: 4 million records offered a second to loggers with files only, each binary in turn; one JSON line a run."""
import fcntl, json, shutil, subprocess, sys, tempfile
S, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]; B = [a.split("=") for a in sys.argv[5:]]
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
K = [(k, 4000) for k in ("f1", "f2", "f4", "b2")]
for i in range(rounds):
    for k, r in K:
        for n, b in B if (i + (S == "b")) % 2 == 0 else B[::-1]:
            d = tempfile.mkdtemp(prefix="s7.", dir=sys.argv[4])
            try:
                p = subprocess.run([b, k, str(r), "1.2", d], capture_output=True, text=True, timeout=60)
                if p.returncode: sys.exit(p.stderr[-400:])
                v = json.loads(p.stdout); v["kind"] = f"{k}-{n}"
                open(out, "a").write(json.dumps(dict(set=S, round=i) | v) + "\n")
            finally: shutil.rmtree(d)
