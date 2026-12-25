#!/usr/bin/env python3
"""lossless.py HARNESS OUT.jsonl [CAP_GB]: the highest rate per cell that one 60 s run holds without loss.
20 s runs find it (steps of 15 % from a start near the last published rate), a 60 s run confirms it,
5 % lower after each loss. The harness's own `lossless` decides. Stops before CAP_GB of file payload."""
import json, os, subprocess, sys, time
H, OUT = sys.argv[1:3]; CAP = float(sys.argv[3]) * 1e9 if len(sys.argv) > 3 else 60e9
CELLS = [("net", "size:256", 128, 68000), ("net", "size:4096", 128, 36000), ("net", "size:1024", 128, 50000), ("net", "size:64", 128, 68000),
         ("net", "size:65536", 128, 14600), ("net", "size:1048576", 8, 640), ("net", "h6", 128, 8.75),
         ("net", "size:256", 512, 168000), ("net", "size:1024", 512, 120000), ("net", "size:4096", 512, 81000),
         ("file-net", "size:256", 128, 47500), ("file-net", "size:4096", 128, 36000), ("file-net", "size:65536", 128, 1935)]
written = 0
def run(cell, rate, seconds, step):
    global written
    mode, profile, window, _ = cell; h6 = profile == "h6"; size = 0 if h6 else int(profile[5:])
    if mode != "net":
        need = rate * (1935360 if h6 else size + 121) * seconds
        if written + need > CAP: return None
        written += need
    rate = round(rate, 2) if h6 else int(rate)
    c = [H, "--mode", mode, "--profile", profile, "--k" if h6 else "--rate", str(rate), "--seconds", str(seconds)]
    if mode != "net": c += ["--dir", "/data/db"]
    if window == 512: c += ["--ack-window", "512", "--window-mib", "8"]
    at = time.strftime("%FT%T%z"); r = json.loads(subprocess.run(c, capture_output=True, text=True, timeout=300).stdout)
    if "error" in r: sys.exit(f"{cell} {rate}: {r['error']}")
    if r["verdict_state"] == "unevaluated": sys.exit(f"{cell} {rate}: not judged")
    k = r["clients"][0]; ok = bool(r["lossless"])
    with open(OUT, "a") as f: f.write(json.dumps({"at": at, "mode": mode, "profile": profile, "window": window, "rate": rate, "seconds": seconds, "step": step, "lossless": ok, "failed": r["failed"], "gap": k["gap_records"], "refused": r["rt"]["refused"], "accepted": r["rt"]["accepted"], "cpu_ms": {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}}) + "\n")
    print(at[11:19], mode, profile, window, rate, f"{seconds}s", "ok" if ok else f"LOSS gap {k['gap_records']} refused {r['rt']['refused']}", flush=True); return ok
for cell in CELLS:
    rate = cell[3]; ok = run(cell, rate, 20, "search"); best = rate if ok else None
    if ok is None: print("write cap", cell); continue
    for _ in range(2):
        rate = rate * 1.15 if best else rate / 1.15; ok = run(cell, rate, 20, "search")
        if best and not ok: break
        if ok: 
            stop = best is None; best = rate
            if stop: break
    if best is None: best = rate / 1.15
    for _ in range(5):
        ok = run(cell, best, 60, "confirm")
        if ok or ok is None: break
        best *= 0.95
    print("==", *cell[:3], f"{best:.2f}" if ok else "none", flush=True)
