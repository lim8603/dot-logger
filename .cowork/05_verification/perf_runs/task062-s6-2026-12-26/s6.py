#!/usr/bin/env python3
"""s6.py OUT [--smoke]: every figure of docs/performance.md, one stage after another, on an idle PC.

  systemd-run --user --unit=dl-s6 -E PATH="$PATH" python3 /data/build/s6/s6.py /data/build/s6/out

It needs a control group of its own, so that CPU used by anything else shows, and takes the
measurement lock itself (do not wrap it in flock).

Stages: A other loggers, C most received, D query and replay, B lossless network rates (see plan.md).
Any tool error stops the whole run. load.jsonl has, every 5 s, the CPU used outside this run (rosbag2
runs in Docker and counts as outside), the bytes written to the SSD and the temperature.
--smoke: the shortest run of every kind, to test the script; its numbers are not for the document."""
import fcntl, glob, hashlib, json, os, pathlib, shutil, subprocess, sys, threading, time
W = pathlib.Path("/data/build/s6"); OUT = pathlib.Path(sys.argv[1]); SMOKE = "--smoke" in sys.argv
REPO = "/home/lim8603/src/dot-logger"; CODE = "2a258622"
H, GEN, Q = W / "hoff", W / "t-q/release/gen", W / "t-q/release/q"
SSD, MEM = "/data/db", "/dev/shm"; stage = "start"
def sh(*c, **k):
    r = subprocess.run([str(x) for x in c], capture_output=True, text=True, timeout=k.pop("timeout", 300), **k)
    if r.returncode: raise SystemExit(f"{c[0]} failed ({r.returncode}): {(r.stderr or r.stdout)[-400:]}")
    return r.stdout
def say(t):
    line = f"{time.strftime('%F %T')} {t}"; print(line, flush=True); open(OUT / "progress.txt", "a").write(line + "\n")
def add(name, row): open(OUT / name, "a").write(json.dumps(row) + "\n")
def written():  # bytes written to the SSD since boot
    d = os.stat(SSD).st_dev; return int(open(f"/sys/dev/block/{os.major(d)}:{os.minor(d)}/stat").read().split()[6]) * 512
def group(): return "/sys/fs/cgroup" + open("/proc/self/cgroup").read().strip().split("::")[1]
def cpu():  # seconds of CPU: all of the PC, this run's control group
    busy = sum(int(x) for i, x in enumerate(open("/proc/stat").readline().split()[1:9]) if i not in (3, 4)) / os.sysconf("SC_CLK_TCK")
    own = int(next(l for l in open(group() + "/cpu.stat") if l.startswith("usage_usec")).split()[1]) / 1e6
    return busy, own
def temperature():
    for h in glob.glob("/sys/class/hwmon/hwmon*"):
        if open(h + "/name").read().strip() == "k10temp": return int(open(h + "/temp1_input").read()) / 1000
def watch():
    b0, o0 = cpu(); t0 = time.time()
    while True:
        time.sleep(5); b, o = cpu(); t = time.time()
        add("load.jsonl", {"at": time.strftime("%FT%T%z"), "stage": stage, "outside_cores": round(((b - b0) - (o - o0)) / (t - t0), 2), "own_cores": round((o - o0) / (t - t0), 2), "load1": os.getloadavg()[0], "ssd_written": written(), "cpu_c": temperature()})
        b0, o0, t0 = b, o, t
def harness(*a):
    r = json.loads(sh(H, *a))
    if "error" in r: raise SystemExit(f"harness {a}: {r['error']}")
    return r
def rest(): os.sync(); time.sleep(0.5 if SMOKE else 4)

def others():
    n = 1 if SMOKE else 5
    sh("python3", W / "cmp/run.py", SSD, n, OUT / "cmp-ssd.jsonl", 35, *(["lat"] if SMOKE else ["sync", "lat"]), timeout=1800)
    if not SMOKE: sh("python3", W / "cmp/run.py", MEM, n, OUT / "cmp-mem.jsonl", 0, "thr", timeout=900)
def most():
    s = "1" if SMOKE else "2"
    for i in range(1 if SMOKE else 3):
        for size, rate, window in ((4096, 300000, 128), (4096, 300000, 512), (1024, 500000, 512), (256, 700000, 512)):
            add("net-most.jsonl", {"size": size, "window": window, "run": harness("--mode", "net", "--profile", f"size:{size}", "--rate", rate, "--seconds", s, "--ack-window", window, "--window-mib", 8)})
        rest(); add("file-most.jsonl", {"run": harness("--mode", "file", "--profile", "size:256", "--rate", 200000 if SMOKE else 2500000, "--seconds", s, "--dir", SSD, "--ring-mib", 2048)})
def read_back():
    m, c = pathlib.Path(MEM, "s6q"), pathlib.Path(SSD, "s6q")
    try:
        # name, producers, files written at once, bytes, records per second and producer, records per producer
        sets = (("p1", 1, 1, 256, 400000, 400000), ("p8", 8, 1, 256, 50000, 50000), ("p32", 32, 16, 256, 6000, 12000), ("k4", 1, 1, 4096, 40000, 40000))
        for name, *a in sets:
            for _ in range(3):  # a refused record is generated again, never read back short
                shutil.rmtree(m / name, ignore_errors=True); o = sh(GEN, m / name, *a)
                if o.startswith("lost 0 of ") and "ok true" in o: break
            else: raise SystemExit(f"gen {name}: {o}")
            shutil.copytree(m / name, c / name)
        os.sync()
        for i in range(1 if SMOKE else 3):
            for name, producers, files, *_ in sets:
                for where, env in ((m, {}), (c, {"EVICT": "1"})):
                    o = sh(Q, where / name, producers, files, env=os.environ | env)
                    open(OUT / "query.txt", "a").write(f"== {name} {'ssd-cold' if env else 'memory'}\n{o}")
    finally: shutil.rmtree(m, ignore_errors=True); shutil.rmtree(c, ignore_errors=True)

# mode, profile, window, start rate, 60 s runs that must pass one after another, SSD budget in GB
CELLS = [("net", "size:256", 128, 68000, 3, 0), ("net", "size:4096", 128, 36000, 3, 0), ("net", "size:65536", 128, 14600, 3, 0), ("net", "h6", 128, 8.75, 3, 0),
         ("net", "size:256", 512, 168000, 3, 0), ("net", "size:4096", 512, 81000, 3, 0),
         ("net", "size:64", 128, 68000, 1, 0), ("net", "size:1024", 128, 50000, 1, 0), ("net", "size:1048576", 8, 640, 1, 0), ("net", "size:1024", 512, 120000, 1, 0),
         ("file-net", "size:256", 128, 47500, 1, 5), ("file-net", "size:4096", 128, 36000, 1, 30), ("file-net", "size:65536", 128, 1935, 1, 25)]
class Budget(Exception): pass
def lossless():
    for cell in CELLS[::6] if SMOKE else CELLS:
        mode, profile, window, start, passes, gb = cell; first = written(); h6 = profile == "h6"
        def run(rate, seconds, step):
            rate = round(rate, 2) if h6 else int(rate)
            if mode != "net":
                rest(); used = written() - first
                if used + rate * (int(profile[5:]) + 121) * seconds * 1.05 > gb * 1e9: raise Budget(f"{used / 1e9:.1f} of {gb} GB used")
            a = ["--mode", mode, "--profile", profile, "--k" if h6 else "--rate", rate, "--seconds", seconds]
            if mode != "net": a += ["--dir", SSD]
            if window == 512: a += ["--ack-window", 512, "--window-mib", 8]
            r = harness(*a)
            if r["verdict_state"] == "unevaluated": raise SystemExit(f"{cell} {rate}: not judged")
            k = r["clients"][0]; ok = r["lossless"]
            add("lossless.jsonl", {"at": time.strftime("%FT%T%z"), "mode": mode, "profile": profile, "window": window, "rate": rate, "seconds": seconds, "step": step, "lossless": ok, "failed": r["failed"], "gap": k["gap_records"], "refused": r["rt"]["refused"], "accepted": r["rt"]["accepted"], "cpu_ms": {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}})
            say(f"  {mode} {profile} {window} {rate} {seconds}s {step} " + ("ok" if ok else f"LOSS gap {k['gap_records']} refused {r['rt']['refused']} {r['failed'][:1]}")); return ok
        short, long = (8, 8) if SMOKE else (20, 60); best = None; result = None
        try:
            rate = start
            if run(rate, short, "search"):
                for _ in range(1 if SMOKE else 10):  # up in 15 % steps until one loses
                    best = rate; rate *= 1.15
                    if not run(rate, short, "search"): break
                else: best = rate
            else:
                for _ in range(6):
                    rate /= 1.15
                    if run(rate, short, "search"): best = rate; break
            for _ in range(6 if best else 0):  # 5 % down after every loss
                if all(run(best, long, f"confirm {i + 1}/{passes}") for i in range(1 if SMOKE else passes)): result = best; break
                best *= 0.95
            state = "ok" if result else "none"
        except Budget as e: state = f"not measured, SSD budget: {e}"
        add("lossless-result.jsonl", {"mode": mode, "profile": profile, "window": window, "passes": passes, "rate": result and (round(result, 2) if h6 else int(result)), "state": state})
        say(f"== {mode} {profile} window {window}: {result and round(result, 2)} {state}")

if __name__ == "__main__":
    others_here = set(open(group() + "/cgroup.procs").read().split()) - {str(os.getpid())}
    if others_here: raise SystemExit(f"{group()} is shared with {len(others_here)} other processes: start this with systemd-run --user (see the top)")
    lock = open("/tmp/dot-logger-measure.lock", "a")
    try: fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError: raise SystemExit("the measurement lock is taken")
    if OUT.exists(): raise SystemExit(f"{OUT} exists: every run gets its own folder")
    if os.stat(SSD).st_dev == os.stat("/").st_dev: raise SystemExit(f"{SSD} is on the root disk")
    OUT.mkdir(parents=True)
    sh("git", "-C", REPO, "diff", "--quiet", CODE, "HEAD", "--", "crates", "vendor", "Cargo.lock", "tests/throughput")
    files = [H, GEN, Q, *sorted((W / "cmp/bin").iterdir()), W / "cmp/ros/build/rb", pathlib.Path(__file__), W / "cmp/run.py"]
    (OUT / "sha.txt").write_text(f"product code {CODE}, harness hoff: profiling counters compiled out\n" + "".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()[:16]}  {f}\n" for f in files))
    cat = lambda p: open(p).read().strip(); f = "/sys/devices/system/cpu/cpu0/cpufreq/"
    (OUT / "env.txt").write_text(sh("bash", "-c", "uname -r; lscpu | grep 'Model name'; free -m | sed -n 2p; findmnt -no SOURCE,FSTYPE,OPTIONS /data/db; docker images --digests ros:lyrical-ros-base | tail -n 1; ps -eo pcpu,comm --sort=-pcpu | head -n 8")
        + f"driver {cat(f + 'scaling_driver')}, governor {cat(f + 'scaling_governor')}, preference {cat(f + 'energy_performance_preference')}, boost {cat('/sys/devices/system/cpu/cpufreq/boost')}\n")
    threading.Thread(target=watch, daemon=True).start(); w0 = written(); t0 = time.time()
    for name, f in (("A others", others), ("C most", most), ("D read back", read_back), ("B lossless", lossless)):
        stage = name; a, w = time.time(), written(); say(f"stage {name} start")
        try: f()
        except BaseException as e: say(f"STOP in {name}: {type(e).__name__} {e}"); raise
        say(f"stage {name} done: {(time.time() - a) / 60:.1f} min, {(written() - w) / 1e9:.1f} GB")
    say(f"DONE: {(time.time() - t0) / 60:.1f} min, {(written() - w0) / 1e9:.1f} GB")
