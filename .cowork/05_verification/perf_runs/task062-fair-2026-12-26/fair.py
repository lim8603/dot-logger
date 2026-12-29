#!/usr/bin/env python3
"""fair.py ROOT RATE ROUNDS OUT: every logger gets the same rate, 256 B, a burst each millisecond for 3 s, far below its limit.
CPU is the whole process until every record is in the file, fdatasync every 100 ms included (dot-logger and
nanolog synchronize themselves). `null` is the same loop without a logger."""
import json, os, pathlib, subprocess, sys, tempfile, time
B = pathlib.Path(__file__).resolve().parent; ROOT, RATE, N, OUT = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
def cmd(n, d):
    if n.startswith("rosbag2-"): return ["docker", "run", "--rm", "--network", "none", "-u", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp", "-e", "ROS_LOG_DIR=/tmp/log", "-v", f"{B}/ros:/b", "-v", f"{d}:/t", "ros:lyrical-ros-base", "bash", "-c", f". /opt/ros/lyrical/setup.bash; /b/build/rb pace {RATE} /t/log {n[8:]} 0"]
    if n in ("dot-logger", "tracing"): return [f"{B}/bin/rsbench", "pace", RATE, f"{d}/log", n]
    return [f"{B}/bin/{n}", "pace", RATE, f"{d}/log"]
names = ["null", "quill", "fmtlog", "nanolog", "spdlog", "tracing", "dot-logger", "rosbag2-default", "rosbag2-crc"]
for i in range(N):
    for n in names[i * 3 % 9:] + names[:i * 3 % 9]:
        with tempfile.TemporaryDirectory(prefix="fair.", dir=ROOT) as d:
            if n == "dot-logger": os.mkdir(d + "/log")
            os.sync(); time.sleep(0.6)
            r = subprocess.run(cmd(n, d), capture_output=True, text=True, timeout=60, env=os.environ | ({"OWN_SYNC": "1"} if n in ("nanolog", "null") else {}))
            if r.returncode: sys.exit(f"{n}: {r.returncode} {r.stderr[-300:]}")
            o = {}
            for l in r.stdout.splitlines():
                if l.startswith("{"): o |= json.loads(l)
            f = f"{d}/log"
            if n in ("quill", "fmtlog", "spdlog", "tracing"): o["found"] = open(f, "rb").read().count(b"\n")
            if n == "nanolog": o["found"] = int(subprocess.run(f"{B}/bin/nanodec {f} | grep -c mnopq", shell=True, capture_output=True, text=True).stdout)
            if o.get("found", o["records"]) != o["records"] and n != "null": sys.exit(f"{n}: records missing {o}")
            open(OUT, "a").write(json.dumps({"round": i, "name": n, "at": time.strftime("%FT%T%z"), **o}) + "\n")
