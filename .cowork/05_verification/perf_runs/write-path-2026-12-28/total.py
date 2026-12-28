#!/usr/bin/env python3
"""total.py OUT: CPU of the process + every kernel thread + irq time, 20 s runs on the SSD."""
import fcntl, json, os, statistics as st, subprocess, sys, tempfile, time
out = sys.argv[1]; TCK = os.sysconf("SC_CLK_TCK")
ARMS = {"base": {}, "sfr": {"DL_AHEAD": "sfr"}, "off": {"DL_AHEAD": "off"}, "buf+sfr": {"DL_BUF": "327680", "DL_AHEAD": "sfr"}}
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
def kthreads():
    n = 0
    for p in os.listdir("/proc"):
        if not p.isdigit(): continue
        try: f = open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()
        except OSError: continue
        if int(f[6]) & 0x00200000: n += int(f[11]) + int(f[12])
    return n / TCK
def irq(): v = open("/proc/stat").readline().split(); return (int(v[6]) + int(v[7])) / TCK
for k in ["small5", "raw4k", "raw64k"]:
    for s in "ab":
        for i in range(2):
            for a in list(ARMS)[:: 1 if (i + (s == "b")) % 2 == 0 else -1]:
                with tempfile.TemporaryDirectory(prefix="ab.", dir="/data/db") as d:
                    os.sync(); time.sleep(1); kt, q = kthreads(), irq()
                    p = subprocess.Popen(["bin/rawbench-knobs", k, "20", d], stdout=subprocess.PIPE, text=True, env=os.environ | ARMS[a])
                    line = p.stdout.read(); _, status, ru = os.wait4(p.pid, 0); p.returncode = status
                    if status: sys.exit(a)
                    os.sync(); r = json.loads(line) | dict(arm=a, set=s, proc=ru.ru_utime + ru.ru_stime, kthread=kthreads() - kt, irq=irq() - q)
                    open(out, "a").write(json.dumps(r) + "\n")
