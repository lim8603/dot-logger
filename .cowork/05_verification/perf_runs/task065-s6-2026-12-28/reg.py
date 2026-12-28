#!/usr/bin/env python3
"""reg.py OUT: the code before TASK-065 (base) beside develop (head), one run at a time, order turned each round."""
import fcntl, json, os, subprocess, sys, tempfile, time
out = sys.argv[1]; B = "/data/build/t065/s6/bin"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def run(test, kind, seconds, root, rounds, env={}, pause=0.0):
    for i in range(rounds):
        for b in ("base", "head")[:: 1 if i % 2 else -1]:
            with tempfile.TemporaryDirectory(prefix="s6.", dir=root) as d:
                if pause: os.sync(); time.sleep(pause)
                p = subprocess.run([f"{B}/rawbench-{b}", kind, seconds, d], capture_output=True, text=True, env=os.environ | env)
                if p.returncode: sys.exit(f"{test} {kind} {b}: {p.stderr}")
                open(out, "a").write(json.dumps(json.loads(p.stdout) | dict(test=test, bin=b, round=i)) + "\n")
KINDS = ["small", "small5", "raw4k", "raw64k", "mixed", "events"]
for k in KINDS: run("lat", k, "2", "/dev/shm", 10)
for k in KINDS: run("cpu", k, "2", "/data/db", 6)
for k in ["mixed", "events", "small"]: run("rt", k, "2", "/dev/shm", 12, {"RT": "1"})
for k in ["max-small", "max-raw4k", "max-raw64k", "max-events"]:
    run("max-ram", k, "0.7", "/dev/shm", 6)
    run("max-ssd", k, "1", "/data/db", 6, pause=4.0)
