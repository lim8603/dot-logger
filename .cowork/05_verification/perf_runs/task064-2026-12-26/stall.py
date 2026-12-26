#!/usr/bin/env python3
"""stall.py BIN_DIR OUT: how long a stopped disk is survived. One sync takes STALL_MS longer (stall.c, LD_PRELOAD) while 256 B records keep
coming in millisecond bursts; a refused record is not tried again. Memory disk, so that nothing else delays. rsbench-*-drop are
built from prototypes.diff."""
import concurrent.futures as cf, json, os, re, subprocess, sys, tempfile
B, OUT = sys.argv[1], sys.argv[2]
def run(j):
    b, rate, ms, i = j
    with tempfile.TemporaryDirectory(prefix="stall.", dir="/dev/shm") as d:
        os.mkdir(d + "/log"); env = os.environ | {"DROP": "1", "STALL_AT_MS": "1000", "STALL_MS": str(ms), "LD_PRELOAD": B + "/stall.so"}
        p = subprocess.run([f"{B}/bin/{b}", "pace", str(rate), d + "/log", "dot-logger"], env=env, capture_output=True, text=True, check=True)
        r = json.loads(p.stdout); done = int(re.search(r"complete: (\d+)", p.stderr).group(1))
        # every record is either in the file or refused to its caller
        assert done + r["retries"] == r["records"], (j, done, r)
        return {"bin": b, "rate": rate, "stall_ms": ms, "round": i, "refused": r["retries"], "sent": r["n"], "burst_max_us": r["burst_max"] / 1e3, "peak_mib": r["peak_mib"]}
jobs = [(b, r, m, i) for i in range(2) for r in (100000, 500000) for m in (0, 25, 50, 100, 200, 400, 800) for b in ("rsbench-e0-drop", "rsbench-e10-drop")]
with cf.ThreadPoolExecutor(3) as x: R = list(x.map(run, jobs))
open(OUT, "w").writelines(json.dumps(r) + "\n" for r in R)
for rate in (100000, 500000):
    print(f"{rate}/s: refused records (two runs), longest burst us")
    for m in (0, 25, 50, 100, 200, 400, 800): print(f"  stall {m:3} ms", "  ".join(f"{b[8:-5]}: {[r['refused'] for r in R if (r['bin'], r['rate'], r['stall_ms']) == (b, rate, m)]} {max(r['burst_max_us'] for r in R if (r['bin'], r['rate'], r['stall_ms']) == (b, rate, m)):.0f}us {max(r['peak_mib'] for r in R if (r['bin'], r['rate'], r['stall_ms']) == (b, rate, m))}MiB" for b in ("rsbench-e0-drop", "rsbench-e10-drop")))
