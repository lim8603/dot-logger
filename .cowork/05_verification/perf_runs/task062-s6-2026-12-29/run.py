#!/usr/bin/env python3
"""run.py ROOT ROUNDS OUT [CAP_GB] [JOB...]: every logger in turn below ROOT, order rotated each round.
JOB is thr, or sync and lat: while those run another process syncs the file every 100 ms. dot-logger
does that itself, and nanolog syncs every write (its sync is recorded as thr). thr and lat without one.
rosbag2-crc+cache has the 100 MiB cache of `ros2 bag record`; only its calls are timed.
file_s ends when the logger says every record is in the file, durable_s after an fsync of it.
The records in the file are counted after every run. Stops before CAP_GB of device writes."""
import json, os, pathlib, subprocess, sys, tempfile, time
B = pathlib.Path("/data/build/t066"); ROOT, ROUNDS, OUT = sys.argv[1], int(sys.argv[2]), sys.argv[3]
CAP = float(sys.argv[4]) * 1e9 if len(sys.argv) > 4 else None; JOBS = sys.argv[5:] or ["thr", "lat"]
def device():  # bytes written to the device below ROOT; None without one (tmpfs)
    d = os.stat(ROOT).st_dev; p = f"/sys/dev/block/{os.major(d)}:{os.minor(d)}/stat"
    return int(open(p).read().split()[6]) * 512 if os.path.exists(p) else None
def command(name, mode, arg, d):
    if name.startswith("rosbag2-"):
        return ["docker", "run", "--rm", "--network", "none", "-u", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp", "-e", "ROS_LOG_DIR=/tmp/log",
                "-v", f"{B}/ros:/b", "-v", f"{d}:/t", "ros:lyrical-ros-base", "bash", "-c",
                f". /opt/ros/lyrical/setup.bash; /b/build/rb {mode} {arg} /t/log {name[8:].removesuffix('+cache')} {104857600 if name.endswith('+cache') else 0}"]
    if name in ("dot-logger", "tracing"): return [f"{B}/bin/rsbench", mode, str(arg), f"{d}/log", name]
    return [f"{B}/bin/{name}", mode, str(arg), f"{d}/log"]
SYNC = """import glob, os, sys, time
d = sys.argv[1]; fd = None; n = 0
while os.path.exists(d + "/go"):
    if fd is None:
        for p in [d + "/log"] + glob.glob(d + "/log/*.mcap"):
            if os.path.isfile(p): fd = os.open(p, os.O_RDONLY); break
    if fd is not None: os.fdatasync(fd); n += 1
    time.sleep(0.1)
print(n)"""
def one(name, job):
    mode, arg = ("lat", 10) if job == "lat" else ("thr", 2_000_000)
    with tempfile.TemporaryDirectory(prefix="logcmp.", dir=ROOT) as d:
        f = f"{d}/log"
        if name == "dot-logger": os.mkdir(f)
        os.sync(); time.sleep(4 if device() is not None else 0.5); before = device()  # an SSD slows down after a burst
        beside = job in ("sync", "lat") and name not in ("dot-logger", "nanolog") and device() is not None
        if beside: open(f"{d}/go", "w").close(); syncer = subprocess.Popen([sys.executable, "-c", SYNC, d], stdout=subprocess.PIPE, text=True)
        out = {}
        try:
            r = subprocess.run(command(name, mode, arg, d), capture_output=True, text=True, timeout=100)
        finally:  # never leave the other process behind
            if beside:
                os.remove(f"{d}/go")
                try: out["syncs"] = int(syncer.communicate(timeout=20)[0])
                except subprocess.TimeoutExpired: syncer.kill(); raise
        if r.returncode: sys.exit(f"{name}: {r.returncode} {r.stderr[-300:]}")
        for l in r.stdout.splitlines():
            if l.startswith("{"): out |= json.loads(l)
        if name == "nanolog":
            out["found"] = int(subprocess.run(f"{B}/bin/nanodec {f} | grep -c mnopq", shell=True, capture_output=True, text=True).stdout)
        elif name != "dot-logger" and not name.startswith("rosbag2-"):  # those two count for themselves
            out["found"] = sum(b.count(b"\n") for b in iter(lambda h=open(f, "rb"): h.read(1 << 24), b""))
        if out.get("found", out["records"]) != out["records"]: sys.exit(f"{name}: records missing {out}")
        out["file_bytes"] = sum(p.stat().st_size for p in ([pathlib.Path(f)] if os.path.isfile(f) else pathlib.Path(f).rglob("*")) if p.is_file())
        if before is not None: out["device_bytes"] = device() - before
        return out | {"job": job, "root": ROOT, "at": time.strftime("%FT%T%z")}
names = ["quill", "fmtlog", "nanolog", "spdlog", "tracing", "dot-logger", "rosbag2-default", "rosbag2-crc", "rosbag2-crc+cache"]
start = device()
with open(OUT, "a") as o:
    for i in range(ROUNDS):
        for n in names[i * 2 % 9:] + names[:i * 2 % 9]:
            for job in JOBS:
                if n.endswith("+cache") and job != "lat": continue  # it drops what does not fit: not a lossless rate
                if job == "sync" and n == "nanolog": job = "thr"
                if CAP and device() - start > CAP - 1e9: sys.exit("write cap reached")
                o.write(json.dumps({"round": i, "name": n, **one(n, job)}) + "\n"); o.flush()
if start is not None: print(f"device writes {(device() - start) / 1e9:.1f} GB")
