#!/usr/bin/env python3
"""more.py SET ROUNDS OUT: what cost.py leaves out, with the same binaries on the SSD: single calls (every 10 us and every 1 ms, the caller
never sleeps) and 1 million records as fast as the logger takes them, until the file has them and until the disk has."""
import fcntl, glob, json, os, pathlib, subprocess, sys, tempfile, time
S, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]; B = "/data/build/t066"; L = ["rosbag2-crc", "rosbag2-crc+cache", "dot-logger"]
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def cmd(n, mode, arg, d):
    if n.startswith("rosbag2-"): return ["docker", "run", "--rm", "--network", "none", "--security-opt", "seccomp=unconfined", "-u", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp", "-e", "ROS_LOG_DIR=/tmp/log", "-v", f"{B}/ros:/b", "-v", f"{d}:/t", "ros:lyrical-ros-base", "bash", "-c", f". /opt/ros/lyrical/setup.bash; exec /b/build/rb {mode} {arg} /t/log {n[8:].removesuffix('+cache')} {104857600 if n.endswith('+cache') else 0}"]
    return [f"{B}/bin/" + ("rsbench" if n in ("dot-logger", "tracing") else n), mode, str(arg), f"{d}/log", n]
for i in range(rounds):
    k = (i * 2 + (S == "b")) % len(L)
    for n in L[k:] + L[:k]:
        for mode, arg in (("lat", 10), ("lat", 1000), ("thr", 1_000_000)):
            with tempfile.TemporaryDirectory(prefix="t066.", dir="/data/db") as d:
                if n == "dot-logger": os.mkdir(d + "/log")
                os.sync(); time.sleep(0.3)
                p = subprocess.run(cmd(n, mode, arg, d), capture_output=True, text=True, timeout=100, cwd=d)
                if p.returncode: sys.exit(f"{n} {mode}: exit {p.returncode}: {p.stderr[-400:]}")
                r = {}
                for l in p.stdout.splitlines():
                    if l.startswith("{"): r |= json.loads(l)
                if n in ("quill", "fmtlog", "spdlog", "tracing"): r["found"] = open(d + "/log", "rb").read().count(b"\n")
                r["lost"] = r["records"] - r.get("found", r["records"])
                if r.get("bad") or r["lost"] and not n.endswith("+cache"): sys.exit(f"{n} {mode}: records missing: {r}")
                open(out, "a").write(json.dumps(dict(set=S, round=i, name=n) | r) + "\n")
