#!/usr/bin/env python3
"""cost.py BIN ROOT OUT --rates 0,1000,100000,500000 --loggers a,b --rounds N [--set NAME] [--cap-gb G] [--vary "IDLE_US=2000;SYNC_US=1000000"]
Every logger gets the same records at the same rate (256 B, a burst each millisecond, 3 s). Per run it keeps what the bench
prints plus, for a 2 s window inside the run: CPU time, sleeps and clock of each thread, bytes written to the disk of ROOT, and
the CPU used by everything else on the machine. BIN holds bin/ and ros/ (build.sh); BIN=name in --vary runs another dot-logger bench of it. Stops on the first error, a refused or missing
record included. Exit 3: something else used over 0.5 cores during a run; measure that set again under another name.
`outside_processes` is that: the sum over every other process. `outside_cores` comes from the clock ticks of the machine and is
off by up to 0.6 cores either way, depending on where in the tick the bench begins its work (task065-s3-2026-12-26/tick.c)."""
import argparse, fcntl, glob, json, os, pathlib, shutil, subprocess, sys, tempfile, time
a = argparse.ArgumentParser(); a.add_argument("bin"); a.add_argument("root"); a.add_argument("out")
for k, v in (("rates", "0,1000,100000,500000"), ("loggers", "null,quill,fmtlog,nanolog,rosbag2-crc,dot-logger"), ("set", "a"), ("vary", "")): a.add_argument("--" + k, default=v)
a.add_argument("--rounds", type=int, default=3); a.add_argument("--cap-gb", type=float, default=1.0); a = a.parse_args()
B = pathlib.Path(a.bin).resolve(); HZ = os.sysconf("SC_CLK_TCK")
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
dev = os.stat(a.root).st_dev; stat = pathlib.Path(f"/sys/dev/block/{os.major(dev)}:{os.minor(dev)}/stat")
written = lambda: int(stat.read_text().split()[6]) * 512 if stat.exists() else 0
# Counting cycles needs kernel.perf_event_paranoid <= 1; without it the clock of the CPU a thread runs on stands in.
PERF = int(open("/proc/sys/kernel/perf_event_paranoid").read()) <= 1
def busy(): v = [int(x) for x in open("/proc/stat").readline().split()[1:9]]; return (sum(v) - v[3] - v[4]) / HZ
def others(pid):
    o = {}
    for t in glob.glob("/proc/[0-9]*/stat"):
        try: s = open(t).read()
        except OSError: continue
        f = s.rsplit(")", 1)[1].split(); o[int(s.split()[0])] = (int(f[11]) + int(f[12])) / HZ
    o.pop(pid, None); return o
def threads(pid):
    o = {}
    for t in sorted(glob.glob(f"/proc/{pid}/task/*"), key=lambda t: int(t.rsplit("/", 1)[1])):
        try:
            s = open(t + "/stat").read(); sw = [int(l.split()[1]) for l in open(t + "/status") if "ctxt_switches" in l]
            o[int(t.rsplit("/", 1)[1])] = (s[s.index("(") + 1:s.rindex(")")], int(open(t + "/schedstat").read().split()[0]), int(s.rsplit(")", 1)[1].split()[36]), *sw)
        except (OSError, IndexError): pass
    return o
def clock(cpu):
    try: return int(open(f"/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_avg_freq").read()) / 1e6
    except OSError: return None
def command(n, rate, d, opts):
    if n.startswith("rosbag2-"): return ["docker", "run", "--rm", "--network", "none", "--security-opt", "seccomp=unconfined", "-u", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp", "-e", "ROS_LOG_DIR=/tmp/log", "-v", f"{B}/ros:/b", "-v", f"{d}:/t", "ros:lyrical-ros-base", "bash", "-c", f". /opt/ros/lyrical/setup.bash; exec /b/build/rb pace {rate} /t/log {n[8:].removesuffix('+cache')} {104857600 if n.endswith('+cache') else 0}"]
    return [f"{B}/bin/" + (opts.get("BIN", "rsbench") if n in ("dot-logger", "tracing") else n), "pace", str(rate), f"{d}/log", n]
def bench_pid(p, n):
    if not n.startswith("rosbag2-"): return p.pid
    for _ in range(200):
        if p.poll() is not None: sys.exit(f"{n}: exit {p.returncode}: {p.communicate()[1][-400:]}")
        for c in glob.glob("/proc/[0-9]*/cmdline"):
            try:
                if open(c).read().startswith("/b/build/rb\0"): return int(c.split("/")[2])
            except OSError: pass
        time.sleep(0.02)
    sys.exit("rosbag2 did not start")
def one(n, rate, opts, tag):
    with tempfile.TemporaryDirectory(prefix="t064.", dir=a.root) as d:
        if n == "dot-logger": os.mkdir(d + "/log")
        if stat.exists(): os.sync(); time.sleep(0.6)
        env = os.environ | ({"OWN_SYNC": "1"} if n in ("nanolog", "null") else {}) | (opts if n == "dot-logger" else {}); w0 = written()
        p = subprocess.Popen(command(n, rate, d, opts), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env, cwd=d)
        pid = bench_pid(p, n); time.sleep(0.6); cyc = {}
        perf = PERF and subprocess.Popen(["perf", "stat", "-x", ",", "-e", "cycles,instructions", "--per-thread", "-p", str(pid), "--", "sleep", "1.9"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        first = last = threads(pid); p0 = others(pid); t0, b0 = time.monotonic(), busy()
        while time.monotonic() - t0 < 2:
            time.sleep(0.02); now = threads(pid)
            for k, v in now.items():
                run = v[1] - last.get(k, v)[1]; f = run > 0 and clock(v[2])
                if f: c = cyc.setdefault(k, [0, 0]); c[0] += run * f; c[1] += run
            last = now
        dt, other = time.monotonic() - t0, busy() - b0; p1 = others(pid); counted = perf.communicate()[1] if perf else ""
        out, err = p.communicate(timeout=60)
        if p.returncode: sys.exit(f"{n} {rate}: exit {p.returncode}: {err[-400:]}")
        r = {}
        for l in out.splitlines():
            if l.startswith("{"): r |= json.loads(l)
        if n in ("quill", "fmtlog", "spdlog", "tracing"): r["found"] = open(d + "/log", "rb").read().count(b"\n")
        if n == "nanolog": r["found"] = sum(b"mnopq" in l for l in subprocess.run([f"{B}/bin/nanodec", f"{d}/log"], cwd=d, capture_output=True, check=True).stdout.splitlines())
        if n != "null" and r.get("found", r["records"]) != r["records"] or r.get("bad"): sys.exit(f"{n} {rate}: records missing: {r}")
        if r.get("retries"): sys.exit(f"{n} {rate}: {r['retries']} records refused")
        if stat.exists(): os.sync()
        w = written() - w0
    hw = {}
    for l in counted.splitlines(): # comm-tid,count,unit,event,...
        f = l.split(",")
        if len(f) > 3 and f[1].isdigit(): hw.setdefault(int(f[0].rsplit("-", 1)[1]), {})[f[3].split(":")[0]] = int(f[1]) / 1.9
    if PERF and rate and not r["burst_cycles"]: sys.exit(f"{n}: the bench could not count its cycles")
    if PERF and not hw: sys.exit(f"perf gave no counts: {counted[-400:]}")
    T = [{"name": "main" if k == pid else v[0], **{e + "_s": x for e, x in hw.get(k, {}).items()}, "ms_s": (v[1] - first[k][1]) / 1e6 / dt, "sleeps_s": (v[3] - first[k][3]) / dt, "preempt_s": (v[4] - first[k][4]) / dt,
          "ghz": round(cyc[k][0] / cyc[k][1], 3) if cyc.get(k, [0, 0])[1] else None} for k, v in last.items() if k in first]
    own = sum(t["ms_s"] for t in T) / 1e3
    rec = {"set": a.set, "name": n, "opts": opts, **tag, "at": time.strftime("%FT%T%z"), **r, "threads": T, "outside_cores": round(other / dt - own, 3), "outside_processes": round(sum(v - p0[k] for k, v in p1.items() if k in p0) / dt, 3), "disk_bytes": w}
    open(a.out, "a").write(json.dumps(rec) + "\n")
    if rec["outside_processes"] > 0.5: noisy.append((n, rate, tag["round"], rec["outside_cores"], rec["outside_processes"]))
    return w
noisy = []; total = 0; names = a.loggers.split(","); varied = [{}] + [dict(x.split("=") for x in v.split(",")) for v in a.vary.split(";") if v]
jobs = [(n, o) for n in names for o in (varied if n == "dot-logger" else [{}])]
for i in range(a.rounds):
    for rate in map(int, a.rates.split(",")):
        s = i * 2 % len(jobs)
        for n, o in jobs[s:] + jobs[:s]:
            if total > a.cap_gb * 1e9: sys.exit(f"disk cap reached: {total / 1e9:.1f} GB")
            total += one(n, rate, o, {"round": i})
print(f"done, {total / 1e9:.2f} GB written")
if noisy: print("over 0.5 cores outside:", noisy); sys.exit(3)
