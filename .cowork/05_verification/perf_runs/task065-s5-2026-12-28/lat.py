#!/usr/bin/env python3
"""lat.py OUT ROUNDS SECONDS KIND...: the longest calls on the RAM disk, one run at a time, order turned each round.
`small` takes the direct path in both versions: what differs there is chance."""
import fcntl, json, statistics as st, subprocess, sys, tempfile
out, rounds, seconds, kinds = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4:]
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB); R = []
for i in range(rounds):
    for k in kinds:
        for b in ("s4", "s5") if i % 2 else ("s5", "s4"):
            with tempfile.TemporaryDirectory(prefix="s5.", dir="/dev/shm") as d:
                r = json.loads(subprocess.run([f"/data/build/t065/s5/bin/lat-{b}", k, seconds, d], capture_output=True, text=True, check=True).stdout) | dict(bin=b, round=i, set="lat")
                R.append(r); open(out, "a").write(json.dumps(r) + "\n")
for k in kinds:
    for lat in ("small", "raw", "first", "second"):
        for b in ("s4", "s5"):
            g = [r[lat] for r in R if (r["kind"], r["bin"]) == (k, b) and r[lat]]
            if g: print(f"{k:7} {lat:5} {b} p50 {st.median(v[0] for v in g):.0f} p99 {st.median(v[1] for v in g):.0f} {sorted(round(v[1] / 1000, 1) for v in g)} p99.99 {st.median(v[3] for v in g):.0f} max {[round(v[2] / 1000) for v in g]} median {st.median(v[2] for v in g) / 1000:.1f} us, calls over 10 us {sum(v[4] for v in g)}")
