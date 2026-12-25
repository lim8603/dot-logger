#!/usr/bin/env python3
"""rosbag2 storage path against dot-logger, same protocol as ../run.py, tmpfs; order rotated each round."""
import json, os, subprocess, sys, tempfile, time
OUT = "/data/build/logcmp/out/ros.jsonl"
C = [("default", 0), ("crc", 0), ("fastwrite", 0), ("default", 104857600), ("dot-logger", None)]
def one(p, cache, mode, arg):
    with tempfile.TemporaryDirectory(prefix="logcmp.", dir="/dev/shm") as d:
        if p == "dot-logger":
            os.mkdir(d + "/log"); cmd = ["/data/build/logcmp/bin/rsbench", mode, str(arg), d + "/log", "dot-logger"]
            r = subprocess.run(cmd, capture_output=True, text=True)
        else:
            r = subprocess.run(["./dk.sh", f"/b/build/rb {mode} {arg} /t/log {p} {cache}"], capture_output=True, text=True, env={**os.environ, "T": d})
        out = {}
        for l in r.stdout.splitlines():
            if l.startswith("{"): out |= json.loads(l)
        if r.returncode or not out: sys.exit(f"{p}: {r.returncode} {r.stderr[-400:]}")
        out["at"] = time.strftime("%FT%T%z"); return out
jobs = {"thr": [("thr", 2_000_000)], "lat": [("lat", 10), ("lat", 1000)]}
with open(OUT, "a") as o:
    for i in range(int(sys.argv[2])):
        for p, cache in C[i % 5:] + C[:i % 5]:
            for mode, arg in jobs[sys.argv[1]]: o.write(json.dumps({"round": i, **one(p, cache, mode, arg)}) + "\n"); o.flush()
