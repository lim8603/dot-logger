"""run.py <dir with old.exe and new.exe> <raw output dir> <runs.jsonl> [rounds] [seconds]

Runs old/new x window 128/256 in turn, one process at a time (Windows only).
The first second is split with the 1 s cumulative `gap` samples, because
`hole_ranges` keeps only the first 16 ranges.
"""

import ctypes
import json
import pathlib
import subprocess
import sys
from ctypes import wintypes

RATE = 73_500
VARIANTS = [("old", 128, 1), ("new", 128, 1), ("old", 256, 2), ("new", 256, 2)]
KERNEL = ctypes.WinDLL("kernel32", use_last_error=True)


def seconds(ft):
    return ((ft.dwHighDateTime << 32) | ft.dwLowDateTime) / 1e7


def process_cpu(handle):
    t = [wintypes.FILETIME() for _ in range(4)]
    ok = KERNEL.GetProcessTimes(wintypes.HANDLE(int(handle)), *map(ctypes.byref, t))
    return seconds(t[2]) + seconds(t[3]) if ok else None


def system_busy():
    idle, kernel, user = (wintypes.FILETIME() for _ in range(3))
    if not KERNEL.GetSystemTimes(*map(ctypes.byref, (idle, kernel, user))):
        return None
    return seconds(kernel) + seconds(user) - seconds(idle)  # kernel includes idle


def main():
    exes, raw, out = map(pathlib.Path, sys.argv[1:4])
    rounds = int(sys.argv[4]) if len(sys.argv) > 4 else 5
    secs = int(sys.argv[5]) if len(sys.argv) > 5 else 20
    raw.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8", newline="\n") as rows:
        for k in range(1, rounds + 1):
            for name, window, mib in VARIANTS:
                args = ["--mode", "net", "--profile", "size:4096", "--rate", str(RATE),
                        "--seconds", str(secs), "--ack-window", str(window),
                        "--window-mib", str(mib)]
                path = raw / f"r{k}-{name}-{window}.json"
                busy = system_busy()
                with path.open("wb") as f:
                    p = subprocess.Popen([str(exes / f"{name}.exe"), *args], stdout=f)
                    code = p.wait()
                cpu, busy = process_cpu(p._handle), system_busy() - busy
                d = json.loads(path.read_text(encoding="utf-8"))
                if "error" in d:
                    sys.exit(f"round {k} {name} {window}: exit {code}: {d['error']}")
                c, rt = d["clients"][0], d["rt"]
                first = min((s for s in d["queues"]["samples"] if not s["stale"]),
                            key=lambda s: abs(s["t"] - 1))
                row = {
                    "round": k, "variant": name, "window": window, "rate": RATE,
                    "record_bytes": 4096, "seconds": secs,
                    "accepted": rt["accepted"],
                    "gap_records": c["gap_records"], "gap_events": c["gap_events"],
                    "first_second": first["gap"], "first_sample_t": round(first["t"], 3),
                    "later": c["gap_records"] - first["gap"],
                    "refused": rt["refused"],
                    "late_max_ms": round(rt["by_class"][0]["late_max_ms"], 3),
                    "cpu_s": round(cpu, 1), "other_cpu_s": round(busy - cpu, 1),
                    "gap_by_second": [s["gap"] for s in d["queues"]["samples"]],
                    "hole_ranges": c["seq"][0]["hole_ranges"],
                    "other_losses": {a: b for a, b in d["network"]["losses"].items()
                                     if b and a != "gap"},
                    "start_utc": d["conditions"]["start_utc"], "exit": code,
                }
                rows.write(json.dumps(row) + "\n")
                rows.flush()
                print(k, name, window, "first", row["first_second"], "later", row["later"],
                      "events", row["gap_events"], "refused", row["refused"],
                      "late", row["late_max_ms"], "cpu", row["cpu_s"], row["other_cpu_s"],
                      row["other_losses"], flush=True)


main()
