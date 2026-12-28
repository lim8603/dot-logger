#!/usr/bin/env python3
"""killfiles.py OUT RUNS: SIGKILL outbench with several files and check each output by itself: chunk, data and summary
checks (shape.py), and that its record numbers follow each other as they were logged."""
import concurrent.futures as cf, fcntl, json, pathlib, signal, struct, subprocess, sys, tempfile, time
import shape
B = "/data/build/t065/s7/t-bench/release/outbench"
STEP = {"f2": 2, "f4": 4, "b2": 1}
def numbers(b):
    """Numbers of the user records of a file, over its whole chunks."""
    p, N = 8, []
    while p + 9 <= len(b):
        n = struct.unpack_from("<Q", b, p + 1)[0]
        if p + 9 + n > len(b): break
        if b[p] == 6:
            q = p + 9; clen = struct.unpack_from("<I", b, q + 28)[0]; size = struct.unpack_from("<Q", b, q + 32 + clen)[0]
            q += 40 + clen; end = q + size
            while q < end:
                m = struct.unpack_from("<Q", b, q + 1)[0]
                if b[q] == 5 and m == 22 + 256: N.append(struct.unpack_from("<Q", b, q + 9 + 22)[0])
                q += 9 + m
        elif b[p] == 0: break
        p += 9 + n
    return N
def one(i):
    kind, after = ("f2", "f4", "b2")[i % 3], 0.6 + (i * 0.7371) % 2.2
    with tempfile.TemporaryDirectory(prefix="kf.", dir="/dev/shm") as d:
        p = subprocess.Popen([B, kind, "100", "30", d], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        time.sleep(after); p.send_signal(signal.SIGKILL); p.communicate()
        res, last = [], []
        for o in sorted(pathlib.Path(d).iterdir()):
            files = sorted([f for f in o.rglob("*") if f.suffix in (".mcap", ".active")], key=lambda f: int(f.stem))
            N = [n for f in files for n in numbers(f.read_bytes())]
            holes = sum(b - a != STEP[kind] for a, b in zip(N, N[1:]))
            res.append(dict(files=len(files), records=len(N), first=N[0] if N else None, holes=holes)); last.append(N[-1] if N else -1)
        return dict(run=i, kind=kind, after_s=round(after, 3), outputs=res, last=last, shape=shape.tree(d))
if __name__ == "__main__":
    out, runs = sys.argv[1], int(sys.argv[2])
    lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
    with cf.ThreadPoolExecutor(4) as x: R = list(x.map(one, range(runs)))
    open(out, "w").writelines(json.dumps(r) + "\n" for r in R)
    O = [o for r in R for o in r["outputs"]]
    print("runs", len(R), "outputs", len(O), "records", sum(o["records"] for o in O), "fewest", min(o["records"] for o in O), "holes", sum(o["holes"] for o in O), "closed", sum(r["shape"]["closed"] for r in R), "active", sum(r["shape"]["active"] for r in R), "torn tails", sum(r["shape"]["torn"] for r in R), "bad", [r["shape"]["bad"] for r in R if r["shape"]["bad"]])
    print("wrong starts", [r["run"] for r in R if [o["first"] for o in r["outputs"]] != ([0, 0] if r["kind"] == "b2" else list(range(STEP[r["kind"]])))])
