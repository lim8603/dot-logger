#!/usr/bin/env python3
"""soakfiles.py SECONDS OUT: outbench b2 (each record to two files, 20,000 a second) on the memory disk with a 4 GiB ring each,
memory and open files sampled every minute, then every file checked by itself (killfiles.numbers, shape.py)."""
import json, pathlib, shutil, subprocess, sys, tempfile, time
import shape; from killfiles import numbers
secs, out = int(sys.argv[1]), sys.argv[2]; d = tempfile.mkdtemp(prefix="soak7.", dir="/dev/shm")
try:
    p = subprocess.Popen(["/data/build/t065/s7/t-soak/release/outbench", "b2", "20", str(secs), d], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    S, begun = [], time.time()
    while p.poll() is None:
        try:
            rss = int(next(l for l in open(f"/proc/{p.pid}/status") if l.startswith("VmRSS")).split()[1]); fds = len(list(pathlib.Path(f"/proc/{p.pid}/fd").iterdir()))
            S.append((round(time.time() - begun), rss, fds, len(list(pathlib.Path(d).rglob("*.mcap")))))
        except (StopIteration, FileNotFoundError, ProcessLookupError): break
        for _ in range(60 if len(S) > 1 else 10):
            if p.poll() is not None: break
            time.sleep(1)
    o, e = p.communicate(); r = json.loads(o) if o.strip() else {"error": e[-500:]}
    O = []
    for x in sorted(pathlib.Path(d).iterdir()):
        files = sorted([f for f in x.rglob("*") if f.suffix in (".mcap", ".active")], key=lambda f: int(f.stem)); first = last = None; n = holes = 0; bad = []
        for f in files:
            b = f.read_bytes(); w = shape.closed(b) if f.suffix == ".mcap" else "active left"
            if w: bad.append(f"{f.name}: {w}")
            for v in numbers(b):
                holes += last is not None and v != last + 1; first = v if first is None else first; last = v; n += 1
        O.append(dict(files=len(files), first_file=files[0].name, records=n, first=first, last=last, holes=holes, bad=bad))
    json.dump(dict(result=r, outputs=O, samples=S), open(out, "w"))
finally: shutil.rmtree(d)
