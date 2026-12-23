#!/usr/bin/env python3
"""Per load and variant: losses (first second / later), lock waits and CPU of every run."""
import glob, json, re, statistics as st, sys
O = sys.argv[1] if len(sys.argv) > 1 else "/data/build/s1cmp/lock-out"
runs = {}
for f in glob.glob(O + "/*.json"):
    m = re.search(r"/(\w+)-(\d+)-(lk\d)\.json$", f)
    try: r = json.loads(open(f).read())
    except ValueError: print("unreadable", f); continue
    s = r["queues"]["samples"]; tot = r["network"]["losses"]["gap"]
    first = sum(b["gap"] - a["gap"] for a, b in zip(s, s[1:]) if b["t"] <= 1.05)
    sec = {x["section"]: x for x in r["profiling"]["sections"]}; c = r["profiling"]["counters"]
    n = r["rt"]["accepted"]; cpu = {t["thread"][-4:]: t["cpu_ms"] for t in r["threads_cpu"]}
    runs.setdefault((m[1], m[3]), {})[int(m[2])] = dict(
        first=first, later=tot - first, refused=r["rt"]["refused"],
        locks=sec["HubLockHold"]["count"] / n, contended=100 * c["HubLockContended"] / sec["HubLockHold"]["count"],
        waitmax=sec["HubLockWait"]["max_ns"] / 1e6, holdmax=sec["HubLockHold"]["max_ns"] / 1e6,
        waitsum=sec["HubLockWait"]["total_ns"] / n, winmax=sec["ServerWindowHold"]["max_ns"] / 1e6,
        remo=cpu.get("remo", 0) / 100, netw=cpu.get("netw", 0) / 100)
for load in sorted({k[0] for k in runs}):
    print("==", load)
    for v in ("lk0", "lk1"):
        d = runs.get((load, v), {}); ks = sorted(d)
        if not ks: continue
        col = lambda k: [d[i][k] for i in ks]
        print(f" {v} n={len(ks)} first {col('first')}  later {col('later')}  refused {sum(col('refused'))}")
        print("     median:", {k: round(st.median(col(k)), 3) for k in ("first","later","locks","contended","waitmax","holdmax","waitsum","winmax","remo","netw")})
    a, b = runs.get((load, "lk0"), {}), runs.get((load, "lk1"), {})
    both = sorted(a.keys() & b.keys())
    for k in ("first", "later"):
        w = sum(b[i][k] < a[i][k] for i in both); t = sum(b[i][k] == a[i][k] for i in both)
        print(f"     pairs, prototype lower in {k}: {w} of {len(both)} ({t} ties)")
