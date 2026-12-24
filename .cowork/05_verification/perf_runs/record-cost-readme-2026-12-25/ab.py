#!/usr/bin/env python3
"""Loss of two harness binaries at the same load, default receive window.

  ab.py run BEFORE AFTER ROUNDS   alternate both, append to ab.jsonl
  ab.py table

The loads are near the limits of the README table, where one pause decides
between lossless and not, so the counts of repeated runs are compared instead.
Network only, no disk.
"""
import hashlib, json, os, pathlib, subprocess, sys, time

OUT = pathlib.Path(__file__).resolve().parent / "ab.jsonl"
CASES = {"64 B, 90,000/s": ("size:64", "90000"), "4 KiB, 38,000/s": ("size:4096", "38000"),
         "1 MiB, 720/s": ("size:1048576", "720")}
SECONDS = 20


def run(before, after, rounds):
    sha = {b: hashlib.sha256(open(b, "rb").read()).hexdigest()[:16] for b in (before, after)}
    seq = sum(1 for _ in open(OUT)) if OUT.exists() else 0
    with open(OUT, "a") as f:
        for i in range(rounds):
            for case, (profile, rate) in CASES.items():
                for side in ("before", "after") if i % 2 == 0 else ("after", "before"):
                    seq += 1
                    b = before if side == "before" else after
                    started = time.strftime("%Y-%m-%dT%H:%M:%S%z")
                    out = subprocess.run([b, "--mode", "net", "--profile", profile, "--rate", rate,
                                          "--seconds", str(SECONDS)], capture_output=True, text=True)
                    if out.returncode != 0:
                        sys.exit(f"{case}: exit {out.returncode}: {out.stderr[-500:]}")
                    r = json.loads(out.stdout)
                    if "error" in r:
                        sys.exit(f"{case}: {r['error']}")
                    c = r["clients"][0]
                    f.write(json.dumps({"seq": seq, "case": case, "side": side, "sha256": sha[b], "started": started,
                                        "seconds": SECONDS, "profiling": r["conditions"]["profiling"],
                                        "generated": r["rt"]["generated"],
                                        "refused": r["rt"]["refused"], "gap": c["gap_records"],
                                        "gap_events": c["gap_events"], "lossless": r["lossless"]}) + "\n")
                    f.flush()


def table():
    rows = [json.loads(line) for line in open(OUT)]
    print("| case | side | lossless runs | lost + refused per run | gap events per run |\n|---|---|---|---|---|")
    for case in CASES:
        for side in ("before", "after"):
            v = [r for r in rows if r["case"] == case and r["side"] == side]
            print(f"| {case} | {side} | {sum(r['lossless'] for r in v)}/{len(v)} | "
                  f"{sorted(r['gap'] + r['refused'] for r in v)} | {sorted(r['gap_events'] for r in v)} |")


if len(sys.argv) == 5 and sys.argv[1] == "run":
    if os.environ.get("AB_LOCKED") != "1":
        os.execvpe("flock", ["flock", "/tmp/dot-logger-measure.lock", sys.executable, *sys.argv],
                   {**os.environ, "AB_LOCKED": "1"})
    run(sys.argv[2], sys.argv[3], int(sys.argv[4]))
elif sys.argv[1:] == ["table"]:
    table()
else:
    sys.exit(__doc__)
