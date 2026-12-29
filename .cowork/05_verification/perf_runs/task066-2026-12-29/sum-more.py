import json, statistics as st, sys
R = [json.loads(l) for l in open(sys.argv[1])]; L = list(dict.fromkeys(r["name"] for r in R)); S = sorted({r["set"] for r in R})
m = lambda n, s, f, **w: st.median(r[f] for r in R if r["name"] == n and r["set"] == s and all(r.get(k) == v for k, v in w.items()))
for us in (10, 1000):
    print(f"one call every {us} us, ns: p50 | p99 | p99.9 | max (sets {' '.join(S)})")
    for n in L: print(f"  {n:12}", " | ".join(" ".join(f"{m(n, s, f, mode='lat', period_us=us):.0f}" for s in S) for f in ("p50", "p99", "p999", "max")))
print("1 million records: s until the calls returned | the file has them | the disk has them | peak MiB")
for n in L: print(f"  {n:12}", " | ".join(" ".join(f"{m(n, s, f, mode='thr'):.2f}" for s in S) for f in ("calls_s", "file_s", "durable_s", "peak_mib")))
