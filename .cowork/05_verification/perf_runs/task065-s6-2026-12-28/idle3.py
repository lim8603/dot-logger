#!/usr/bin/env python3
"""idle.py OUT: latency of a sleeping caller, ordinary and SCHED_FIFO, with and without every core kept out of idle."""
import fcntl, json, os, subprocess, sys, tempfile
out = sys.argv[1]; B = "/data/build/t065/s6/bin"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
for awake in (True,):
    spin = [subprocess.Popen(["taskset", "-c", str(i), "chrt", "-i", "0", "sh", "-c", "while :; do :; done"]) for i in range(os.cpu_count())] if awake else []
    try:
        for k in ("small", "small5", "events"):
            for rt in (False, True):
                for i in range(30):
                    for b in ("base", "head")[:: 1 if i % 2 else -1]:
                        with tempfile.TemporaryDirectory(prefix="s6.", dir="/dev/shm") as d:
                            p = subprocess.run([f"{B}/rawbench-{b}", k, "1", d], capture_output=True, text=True, check=True, env=os.environ | ({"RT": "1"} if rt else {}))
                            open(out, "a").write(json.dumps(json.loads(p.stdout) | dict(awake=awake, rt=rt, bin=b, round=i)) + "\n")
    finally:
        for s in spin: s.kill(); s.wait()
