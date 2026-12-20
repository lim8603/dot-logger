#!/usr/bin/env python3
"""TASK-053 S3 stage B: confirm H6 at the TASK-058 defaults (window 128 / 8 MiB).

The file-only path does not depend on the network window, so P starts from the
S2 sweep (lossless k=52 once, k=54 refused, a k=52 repeat refused once):
  1. file at k=48 and k=50, seeds 2, 3, 4 each; P = the largest k lossless 3/3,
  2. file-net at 0.8P, seeds 2, 3, 4 (H6: RT refusals 0, file failures 0),
  3. saturation pairs at 1.5P, seeds 5, 6, 7, order alternated
     (file, file-net / file-net, file / file, file-net): completion-rate
     reduction per pair in records/s, bytes/s and slope, each <= 10 %.
A run is skipped (and logged) when the bytes the whole S3 run has written to
the device plus this run's planned bytes would pass the cap.
usage: h6-confirm.py <out jsonl> <bin> <start sectors> <device> <cap bytes>
"""
import json
import subprocess
import sys

H6_BYTES_PER_K = 5000 * 256 + 10 * 65536
out, binary, start_sectors, dev, cap = sys.argv[1:6]
start_sectors, cap = int(start_sectors), float(cap)


def written():
    with open(f"/sys/block/{dev}/stat") as f:
        return (int(f.read().split()[6]) - start_sectors) * 512


def run(mode, k, seed):
    planned = k * H6_BYTES_PER_K * 60
    if written() + planned > cap:
        print(f"SKIP {mode} k={k:.4g} seed {seed}: written {written() / 1e9:.0f} GB + "
              f"{planned / 1e9:.0f} GB > cap {cap / 1e9:.0f} GB", flush=True)
        return None
    cmd = [binary, "--mode", mode, "--profile", "h6", "--k", repr(k), "--seconds", "60",
           "--seed", str(seed), "--shutdown-s", "30", "--dir", "/data/db"]
    done = subprocess.run(cmd, capture_output=True, text=True, timeout=400)
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("{")]
    res = json.loads(lines[-1]) if lines else {"error": done.stderr[-500:]}
    with open(out, "a") as log:
        log.write(json.dumps({"cmd": cmd, "exit": done.returncode, "result": res},
                             separators=(",", ":")) + "\n")
    f = res.get("file") or {}
    rt = res.get("rt") or {}
    print(f"{mode:8} k={k:<8.4g} seed {seed}: lossless {res.get('lossless')} "
          f"refused {rt.get('refused')} complete/s {f.get('complete_per_s_overall')} "
          f"failed {(res.get('failed') or [])[:2]} err {res.get('error')}", flush=True)
    return res


P = None
for k in (48.0, 50.0):
    results = [run("file", k, s) for s in (2, 3, 4)]
    if all(r and r.get("lossless") for r in results):
        P = k
print(f"P (file, lossless 3/3) = {P}", flush=True)
if P is None:
    sys.exit("no k lossless 3/3: P undefined, stop before 0.8P and saturation")
for s in (2, 3, 4):
    run("file-net", 0.8 * P, s)
for seed, order in ((5, ("file", "file-net")), (6, ("file-net", "file")), (7, ("file", "file-net"))):
    for mode in order:
        run(mode, 1.5 * P, seed)
