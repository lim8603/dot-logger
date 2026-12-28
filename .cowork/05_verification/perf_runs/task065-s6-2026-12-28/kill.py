#!/usr/bin/env python3
"""kill.py OUT RUNS: SIGKILL a running `soak run` (control records, 64 KiB frames, event marks: the direct path)
and read what is left with `soak inspect --active`."""
import concurrent.futures as cf, fcntl, json, os, signal, subprocess, sys, tempfile, time
sys.path.insert(0, "/data/build/t065/s6"); import shape
S = "/data/build/t065/s6/bin/soak-head"; out, runs = sys.argv[1], int(sys.argv[2])
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def one(i):
    after = 7.5 + (i * 0.7371) % 14
    with tempfile.TemporaryDirectory(prefix="kill.", dir="/dev/shm") as d:
        p = subprocess.Popen([S, "run", d, "60", "5", "64", "--events", "3,5,2"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        time.sleep(after); p.send_signal(signal.SIGKILL); o, e = p.communicate()
        dirs = sorted({os.path.dirname(os.path.join(r, f)) for r, _, fs in os.walk(d) for f in fs if f.endswith((".mcap", ".active"))})
        res = [subprocess.run([S, "inspect", x, "1000000000", "1000000000", "--active"], capture_output=True, text=True) for x in dirs]
        return dict(shape=shape.tree(d), run=i, after_s=round(after, 3), dirs=len(dirs), code=[r.returncode for r in res], err=[r.stderr[-300:] for r in res if r.returncode], found=[json.loads(r.stdout.splitlines()[-1]) for r in res if r.returncode == 0], soak_err=e[-200:])
with cf.ThreadPoolExecutor(4) as x: R = list(x.map(one, range(runs)))
open(out, "w").writelines(json.dumps(r) + "\n" for r in R)
