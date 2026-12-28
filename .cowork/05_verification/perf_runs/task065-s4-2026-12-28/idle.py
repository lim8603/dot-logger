"""idle.py BIN PAR SECONDS OUT: CPU of each thread, sampled every 50 ms; 3 s runs at 0/1000/100000 per s, PAR at a time until SECONDS passed; adds sleeps and the clock."""
import concurrent.futures as cf, glob, itertools, json, os, statistics as st, subprocess, sys, tempfile, time
B, PAR, SECS, OUT = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), sys.argv[4]; T0 = time.monotonic()
def run(j):
    b, rate = j
    if time.monotonic() - T0 > SECS: return None
    with tempfile.TemporaryDirectory(prefix="s4.", dir="/dev/shm") as d:
        os.mkdir(d + "/log"); p = subprocess.Popen([f"{B}/rsbench-{b}", "pace", str(rate), d + "/log", "dot-logger"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); t0 = time.monotonic(); S = []
        while p.poll() is None:
            o = {}
            for t in glob.glob(f"/proc/{p.pid}/task/*"):
                try:
                    cpu = open(t + "/stat").read().rsplit(")", 1)[1].split()[36]; ran, _, slices = map(int, open(t + "/schedstat").read().split())
                    o[open(t + "/comm").read().strip()[-9:] + ":" + t[-3:]] = (ran / 1e6, slices, int(cpu), int(open(f"/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_avg_freq").read()) // 1000)
                except (OSError, ValueError, IndexError): pass
            S.append((round(time.monotonic() - t0, 2), o)); time.sleep(0.05)
        r = json.loads(p.stdout.read()); return dict(bin=b, rate=rate, at=round(t0 - T0, 1), ms=(r["cpu_ns"] - r["caller_ns"]) / 1e6, samples=S)
jobs = itertools.islice(itertools.cycle((b, r) for r in (0, 1000, 100000) for b in ("s4", "s4", "s4", "e0")), 600)
with cf.ThreadPoolExecutor(PAR) as x: R = [r for r in x.map(run, jobs) if r]
json.dump(R, open(OUT, "w"))
for rate in (0, 1000, 100000):
    for b in ("e0", "s4"): print(rate, b, sorted(round(r["ms"]) for r in R if (r["bin"], r["rate"]) == (b, rate)), "ms of 3 s")
for r in R:
    med = st.median(x["ms"] for x in R if (x["bin"], x["rate"]) == (r["bin"], r["rate"]))
    if r["ms"] < 1.25 * med: continue
    a, z = r["samples"][1][1], r["samples"][-3][1]
    print(f"\nHIGH {r['bin']} {r['rate']} at {r['at']}s: {r['ms']:.0f} against {med:.0f} ms", {k: dict(ms=round(z[k][0] - a.get(k, (0, 0))[0]), slices=z[k][1] - a.get(k, (0, 0))[1]) for k in z}); prev = a
    for t, o in r["samples"][2:]:
        g = {k: (round(v[0] - prev.get(k, (0,))[0], 1), v[1] - prev.get(k, (0, 0))[1], f"cpu{v[2]}", f"{v[3]}MHz") for k, v in o.items() if v[0] - prev.get(k, (0,))[0] > 3}; prev = o
        if g: print("  ", t, g)
