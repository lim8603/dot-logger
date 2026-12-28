#!/usr/bin/env python3
"""s4.py BIN_DIR SSD_ROOT OUT [stall,kill,thr,pace]: TASK-065 S4 (rsbench-s4) beside the code before TASK-065 (rsbench-e0): a stopped disk, the most that
fits, peak memory, CPU at rest, and a kill without warning. 256 B records, 16,384 slots, synchronized every 100 ms."""
PARTS = "stall,kill,thr,pace"
import concurrent.futures as cf, fcntl, glob, json, os, pathlib, re, signal, statistics as st, subprocess, sys, tempfile, time
B, SSD, OUT = sys.argv[1:4]; PARTS = (sys.argv + [PARTS])[4].split(","); RAM = "/dev/shm"
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
out = open(OUT, "a")
def keep(**r): out.write(json.dumps(r) + "\n"); out.flush(); return r
def read(d): return json.loads(subprocess.run([f"{B}/rsbench-s4", "read", d], capture_output=True, text=True, check=True).stdout)
def bench(b, mode, arg, root, env={}, look=False):
    with tempfile.TemporaryDirectory(prefix="s4.", dir=root) as d:
        os.mkdir(d + "/log")
        p = subprocess.run([f"{B}/{b}", mode, str(arg), d + "/log", "dot-logger"], env=os.environ | env, capture_output=True, text=True, check=True)
        return json.loads(p.stdout), p.stderr, read(d + "/log") if look else None
def stall(j):
    b, rate, ms, i = j
    r, err, f = bench(b, "pace", rate, RAM, {"DROP": "1", "STALL_AT_MS": "1000", "STALL_MS": str(ms), "LD_PRELOAD": B + "/stall.so"}, True)
    done = int(re.search(r"complete: (\d+)", err).group(1)); assert done + r["retries"] == r["records"] and f["records"] == done and not (f["unreadable"] or f["torn_closed"] or f["active"]), (j, done, r, f)
    return dict(test="stall", bin=b, rate=rate, stall_ms=ms, round=i, sent=r["records"], complete=done, in_files=f["records"], refused=r["retries"], burst_max_us=r["burst_max"] / 1e3, peak_mib=r["peak_mib"])
def kill(b, rate, after, i):
    """SIGKILL while it records: the product's reader must find the first records, each as it was logged, up to a torn end of the open file."""
    with tempfile.TemporaryDirectory(prefix="s4.", dir=RAM) as d:
        os.mkdir(d + "/log"); p = subprocess.Popen([f"{B}/{b}", "pace", str(rate), d + "/log", "dot-logger"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=os.environ | {"DUR_S": "10"})
        time.sleep(after); p.send_signal(signal.SIGKILL); p.wait(); f = read(d + "/log")
        return dict(test="kill", bin=b, rate=rate, after_s=after, round=i, **f, bad=not f["records"] or bool(f["wrong"] or f["unreadable"] or f["torn_closed"]))
bins = ("rsbench-e0", "rsbench-s4")
jobs = [(b, r, m, i) for i in range(2) for r in (100000, 500000) for m in (0, 50, 100, 200, 300, 400, 800) for b in ("rsbench-e0-drop", "rsbench-s4")]
with cf.ThreadPoolExecutor(4) as x: S = [keep(**r) for r in x.map(stall, jobs)] if "stall" in PARTS else []
for rate in (100000, 500000):
    for m in (0, 50, 100, 200, 300, 400, 800) if S else ():
        print(f"stall {rate} {m:3} ms ", "  ".join(f"{b[8:]}: {[r['refused'] for r in S if (r['bin'], r['rate'], r['stall_ms']) == (b, rate, m)]} burst<{max(r['burst_max_us'] for r in S if (r['bin'], r['rate'], r['stall_ms']) == (b, rate, m)):.0f}us" for b in ("rsbench-e0-drop", "rsbench-s4")), flush=True)
for where, root, n in (("ram", RAM, 10), ("ssd", SSD, 3)) if "thr" in PARTS else ():
    T = [keep(test="thr", where=where, bin=b, round=i, **bench(b, "thr", 2000000, root)[0]) for i in range(n) for b in (bins if i % 2 else bins[::-1])]
    for b in bins: v = sorted(r["records"] / r["file_s"] / 1e4 for r in T if r["bin"] == b); print(f"thr {where} {b[8:]}: {v[0]:.0f} ~ {v[-1]:.0f}, median {st.median(v):.0f} x10k/s, peak {sorted({r['peak_mib'] for r in T if r['bin'] == b})} MiB, refused-then-retried {[r['retries'] for r in T if r['bin'] == b][:3]}", flush=True)
for rate in (0, 1000, 100000, 500000) if "pace" in PARTS else ():
    T = [keep(test="pace", bin=b, round=i, **bench(b, "pace", rate, RAM)[0]) for i in range(4) for b in (bins if i % 2 else bins[::-1])]
    for b in bins: g = [r for r in T if r["bin"] == b]; print(f"pace {rate} {b[8:]}: worker CPU {[round((r['cpu_ns'] - r['caller_ns']) / 3e7, 2) for r in g]} % of a core, peak {[r['peak_mib'] for r in g]} MiB", flush=True)
jobs = [(b, r, a, i) for i, a in enumerate((0.7, 1.1, 1.53, 1.97, 2.42, 2.9, 3.31, 3.78)) for r in (100000, 500000) for b in bins] if "kill" in PARTS else []
with cf.ThreadPoolExecutor(4) as x: K = [keep(**r) for r in x.map(lambda j: kill(*j), jobs)]
print("kill", len(K), "runs, bad:", [r for r in K if r["bad"]])
for b in bins: print(" ", b[8:], [(r["rate"] // 1000, r["records"], r["torn_active"]) for r in K if r["bin"] == b])
