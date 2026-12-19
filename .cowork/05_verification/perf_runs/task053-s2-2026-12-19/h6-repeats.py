#!/usr/bin/env python3
"""TASK-053 S2 stage 2b: H6 confirmation runs after the stage-2 sweep.

P = highest 60 s lossless file-only k (stage-2 sweep). Runs, in order:
  file-net at 0.8P x 3 seeds (H6: RT refusals 0, file failures 0, lossless),
  file at P x 2 more seeds (P sustained and repeated),
  saturation pair file / file-net at 1.5P (completion-rate reduction <= 10 %).
Each run is skipped (and logged) when the /data/db bytes already written in
stage 2 plus this run's planned bytes would pass the approved 275 GB.
usage: h6-repeats.py <stage-2 jsonl> <out jsonl> <bin> <stage-2 start sectors> <device>
"""
import json, subprocess, sys

H6_BYTES_PER_K = 5000 * 256 + 10 * 65536
CAP = 275e9
src, out, binary, start_sectors, dev = sys.argv[1:6]
start_sectors = int(start_sectors)

best = {}
for line in open(src):
    row = json.loads(line)
    cmd, res = row["cmd"], row["result"]
    mode = cmd[cmd.index("--mode") + 1]
    k = float(cmd[cmd.index("--k") + 1])
    if res.get("lossless"):
        best[mode] = max(best.get(mode, 0.0), k)
if "file" not in best:
    sys.exit("no lossless file-only run in stage 2: P undefined, stop")
P = best["file"]
print(f"P (file) k={P:.4g}; file-net best k={best.get('file-net')}", flush=True)


def written():
    with open(f"/sys/block/{dev}/stat") as f:
        return (int(f.read().split()[6]) - start_sectors) * 512


plan = [("file-net", 0.8 * P, s) for s in (2, 3, 4)] + [("file", P, s) for s in (2, 3)] \
    + [("file", 1.5 * P, 5), ("file-net", 1.5 * P, 5)]
with open(out, "a") as log:
    for mode, k, seed in plan:
        planned = k * H6_BYTES_PER_K * 60
        if written() + planned > CAP:
            print(f"SKIP {mode} k={k:.4g} seed {seed}: written {written()/1e9:.0f} GB + "
                  f"{planned/1e9:.0f} GB > 275 GB", flush=True)
            continue
        cmd = [binary, "--mode", mode, "--profile", "h6", "--k", repr(k), "--seconds", "60",
               "--seed", str(seed), "--shutdown-s", "30", "--dir", "/data/db"]
        done = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        lines = [ln for ln in done.stdout.splitlines() if ln.startswith("{")]
        res = json.loads(lines[-1]) if lines else {"error": done.stderr[-500:]}
        log.write(json.dumps({"cmd": cmd, "exit": done.returncode, "result": res},
                             separators=(",", ":")) + "\n")
        log.flush()
        f = res.get("file") or {}
        rt = res.get("rt") or {}
        print(f"{mode:8} k={k:<8.4g} seed {seed}: lossless {res.get('lossless')} "
              f"refused {rt.get('refused')} complete/s {f.get('complete_per_s_overall')} "
              f"failed {(res.get('failed') or [])[:2]} err {res.get('error')}", flush=True)
