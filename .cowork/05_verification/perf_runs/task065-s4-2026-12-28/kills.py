"""kills.py BENCH_DIR OUT: as the kill test of s4.py at 500,000/s, 6 at a time for 35 s. The verdict is that of `rsbench read`. Keeps each
run in OUT and every open file that is bad or torn in BENCH_DIR/../kept. Ends with 1 if a run is bad."""
import concurrent.futures as cf, glob, json, os, shutil, signal, subprocess, sys, tempfile, time
B, OUT = sys.argv[1] + "/", sys.argv[2]; K = B + "../kept"; shutil.rmtree(K, ignore_errors=True); os.mkdir(K); T = time.monotonic()
def one(i):
    if time.monotonic() - T > 35: return None
    b = ("rsbench-e0", "rsbench-s4")[i % 2]; after = .5 + i * 0.0137 % .4
    with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
        os.mkdir(d + "/log"); p = subprocess.Popen([B + b, "pace", "500000", d + "/log", "dot-logger"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=os.environ | {"DUR_S": "10"})
        time.sleep(after); p.send_signal(signal.SIGKILL); p.wait()
        r = json.loads(subprocess.run([B + "rsbench-s4", "read", d + "/log"], capture_output=True, text=True, check=True).stdout)
        if r["bad"] or r["torn_active"]:
            for f in glob.glob(d + "/log/**/*.active", recursive=True): shutil.copy(f, f"{K}/{b[8:]}-{i}-{'bad' if r['bad'] else 'torn'}.active")
        return dict(test="kills", bin=b, run=i, after_s=round(after, 4), **r)
with cf.ThreadPoolExecutor(6) as x: R = [r for r in x.map(one, range(600)) if r]
open(OUT, "w").writelines(json.dumps(r) + "\n" for r in R)
for b in ("rsbench-e0", "rsbench-s4"): g = [r for r in R if r["bin"] == b]; print(b[8:], len(g), "runs", {k: sum(r[k] for r in g) for k in ("bad", "faults", "wrong", "unreadable", "torn_active", "begun")}, "fewest records", min(r["records"] for r in g))
sys.exit(any(r["bad"] for r in R))
