#!/usr/bin/env python3
"""raw.py ROOT OUT SET ROUNDS SECONDS KIND...: rawbench-s4 (dispatched) and -s5 (direct) in turn, one at a time."""
import fcntl, json, os, statistics as st, subprocess, sys, tempfile, time
root, out, name, rounds, seconds, kinds = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5], sys.argv[6:]
B = "/data/build/t065/s5/bin"; lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
def busy(): v = [int(x) for x in open("/proc/stat").readline().split()[1:9]]; return sum(v) - v[3] - v[4]
R = []; BINS = os.environ.get("BINS", "s4 s5").split()
for k in kinds:
    for i in range(rounds):
        for b in BINS[:: 1 if i % 2 else -1]:
            with tempfile.TemporaryDirectory(prefix="s5.", dir=root) as d:
                t, u = time.time(), busy(); p = subprocess.run([f"{B}/rawbench-{b}", k, seconds, d], capture_output=True, text=True)
                if p.returncode: sys.exit(p.stderr)
                own = os.times(); r = json.loads(p.stdout) | dict(bin=b, round=i, set=name, root=root, cores=(busy() - u) / 100 / (time.time() - t)); R.append(r)
                open(out, "a").write(json.dumps(r) + "\n")
    for b in BINS:
        g = [r for r in R if r["kind"] == k and r["bin"] == b]; m = lambda f: st.median(f(r) for r in g)
        lat = lambda n: " ".join(f"{st.median(r[n][j] for r in g):.0f}" for j in range(3)) if g[0][n] else "-"
        print(f"{name} {k:10} {b} {g[0]['path']:10} cycles/rec {sorted(r['cycles'] for r in g)} refused {[r['refused_small'] + r['refused_raw'] for r in g]} small {lat('small')} raw {lat('raw')} rate/s {m(lambda r: r['sent'] / r['done_s']):.0f} peak {sorted(r['peak_mib'] for r in g)} MiB, all cores {m(lambda r: r['cores']):.2f}", flush=True)
