#!/usr/bin/env python3
"""rss.py BIN KIND PER_MS SECONDS: anonymous memory of outbench every 5 s against files made so far (memory disk)."""
import pathlib, shutil, subprocess, sys, tempfile, time, fcntl
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
d = tempfile.mkdtemp(prefix="rss7.", dir="/dev/shm")
try:
    p = subprocess.Popen([*sys.argv[1:4], sys.argv[4], d], stdout=subprocess.PIPE, text=True); t = time.time(); L = []
    while p.poll() is None:
        time.sleep(5)
        try: s = dict(l.split(":") for l in open(f"/proc/{p.pid}/status") if ":" in l)
        except FileNotFoundError: break
        if "RssAnon" not in s: break
        top = max((int(f.stem) for f in pathlib.Path(d).rglob("*.mcap")), default=0); L.append((round(time.time() - t), int(s["RssAnon"].split()[0]), int(s["RssFile"].split()[0]), top))
    print(p.communicate()[0][:160]); print("s, anon KiB, file KiB, files per output:", L)
finally: shutil.rmtree(d)
