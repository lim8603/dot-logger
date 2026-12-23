"""sweep.py <plan.json> <raw output dir> <rows.jsonl>

plan.json: {"rounds": 3, "runs": [{"label", "exe", "rate", "window", "mib", "seconds", "env"}]}
Runs the plan in turn, one process at a time (Windows only). Before every run
it waits until no Rust build runs. A run during which everything else used
more than BUSY_CORES on average is kept, marked `host_busy`, and run again
(at most RETRIES times).
"""

import ctypes
import json
import os
import pathlib
import subprocess
import sys
import time
from ctypes import wintypes

BUSY_CORES = 3.0
RETRIES = 2
BUILDERS = ("rustc.exe", "cargo.exe", "link.exe", "clippy-driver.exe", "cl.exe")
KERNEL = ctypes.WinDLL("kernel32", use_last_error=True)


def seconds(ft):
    return ((ft.dwHighDateTime << 32) | ft.dwLowDateTime) / 1e7


def process_cpu(handle):
    t = [wintypes.FILETIME() for _ in range(4)]
    ok = KERNEL.GetProcessTimes(wintypes.HANDLE(int(handle)), *map(ctypes.byref, t))
    return seconds(t[2]) + seconds(t[3]) if ok else 0.0


def system_busy():
    idle, kernel, user = (wintypes.FILETIME() for _ in range(3))
    KERNEL.GetSystemTimes(*map(ctypes.byref, (idle, kernel, user)))
    return seconds(kernel) + seconds(user) - seconds(idle)  # kernel includes idle


def building():
    out = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True,
                         errors="replace").stdout.lower()
    return any(f'"{b}"' in out for b in BUILDERS)


def wait_quiet(limit_s=900):
    quiet, start = 0, time.monotonic()
    while quiet < 2:
        quiet = 0 if building() else quiet + 1
        if time.monotonic() - start > limit_s:
            sys.exit("host never quiet")
        if quiet < 2:
            time.sleep(0.5 if quiet else 5)


def one(run, k, attempt, raw):
    wait_quiet()
    args = [str(pathlib.Path(run["exe"]).resolve()), "--mode", "net", "--profile", "size:4096", "--rate", str(run["rate"]),
            "--seconds", str(run["seconds"]), "--ack-window", str(run["window"]),
            "--window-mib", str(run["mib"])]
    stem = f"{run['label']}-{run['rate']}-{run['window']}-r{k}a{attempt}"
    path = raw / f"{stem}.json"
    env = {**os.environ, **run.get("env", {}), "DL_TRACE_OUT": str(raw / f"{stem}.trace")}
    busy, t0 = system_busy(), time.monotonic()
    with path.open("wb") as f:
        p = subprocess.Popen(args, stdout=f, env=env)
        code = p.wait()
    wall = time.monotonic() - t0
    cpu, busy = process_cpu(p._handle), system_busy() - busy
    d = json.loads(path.read_text(encoding="utf-8"))
    if "error" in d:
        sys.exit(f"{stem}: exit {code}: {d['error']}")
    c, rt = d["clients"][0], d["rt"]
    first = min((s for s in d["queues"]["samples"] if not s["stale"]), key=lambda s: abs(s["t"] - 1))
    other = (busy - cpu) / wall
    return {
        "round": k, "attempt": attempt, "label": run["label"], "rate": run["rate"],
        "window": run["window"], "seconds": run["seconds"], "accepted": rt["accepted"],
        "gap_records": c["gap_records"], "gap_events": c["gap_events"],
        "first_second": first["gap"], "later": c["gap_records"] - first["gap"],
        "refused": rt["refused"], "late_max_ms": round(rt["by_class"][0]["late_max_ms"], 3),
        "cpu_s": round(cpu, 1), "other_cores": round(other, 2), "host_busy": other > BUSY_CORES,
        "gap_by_second": [s["gap"] for s in d["queues"]["samples"]],
        "hole_ranges": c["seq"][0]["hole_ranges"],
        "other_losses": {a: b for a, b in d["network"]["losses"].items() if b and a != "gap"},
        "start_utc": d["conditions"]["start_utc"], "raw": stem,
    }


def main():
    plan = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
    raw = pathlib.Path(sys.argv[2])
    raw.mkdir(parents=True, exist_ok=True)
    with open(sys.argv[3], "a", encoding="utf-8", newline="\n") as rows:
        for k in range(1, plan["rounds"] + 1):
            for run in plan["runs"]:
                for attempt in range(1, RETRIES + 2):
                    row = one(run, k, attempt, raw)
                    rows.write(json.dumps(row) + "\n")
                    rows.flush()
                    print(k, attempt, row["label"], row["rate"], row["window"], "first",
                          row["first_second"], "later", row["later"], "events", row["gap_events"],
                          "refused", row["refused"], "late", row["late_max_ms"], "other",
                          row["other_cores"], row["other_losses"], flush=True)
                    if not row["host_busy"]:
                        break


main()
