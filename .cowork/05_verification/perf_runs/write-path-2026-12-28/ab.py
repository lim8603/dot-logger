#!/usr/bin/env python3
"""ab.py OUT SET ROUNDS SECONDS KIND...: arms of rawbench-knobs in turn on the SSD."""
import fcntl, json, os, statistics as st, subprocess, sys, tempfile, time
out, name, rounds, seconds, kinds = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5:]
ARMS = {"base": {}, "buf": {"DL_BUF": "327680"}, "sfr": {"DL_AHEAD": "sfr"}, "fadv": {"DL_AHEAD": "fadv"}, "off": {"DL_AHEAD": "off"}, "buf+sfr": {"DL_BUF": "327680", "DL_AHEAD": "sfr"}}
ARMS = {k: v for k, v in ARMS.items() if k in os.environ.get("ARMS", " ".join(ARMS)).split()}
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def busy(): v = [int(x) for x in open("/proc/stat").readline().split()[1:9]]; return (sum(v) - v[3] - v[4]) / os.sysconf("SC_CLK_TCK")
R = []
for k in kinds:
    for i in range(rounds):
        order = list(ARMS)[i % len(ARMS):] + list(ARMS)[:i % len(ARMS)]
        for a in order[::1 if i % 2 == 0 else -1]:
            with tempfile.TemporaryDirectory(prefix="ab.", dir="/data/db") as d:
                os.sync(); time.sleep(0.3); t, u = time.time(), busy()
                p = subprocess.run(["bin/rawbench-knobs", k, seconds, d], capture_output=True, text=True, env=os.environ | ARMS[a])
                if p.returncode: sys.exit(p.stderr)
                os.sync(); r = json.loads(p.stdout) | dict(arm=a, round=i, set=name, busy=busy() - u, wall=time.time() - t)
                R.append(r); open(out, "a").write(json.dumps(r) + "\n")
