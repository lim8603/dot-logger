"""ratio.py FILE...: median cycles per record of every dot-logger variant over the rosbag2-crc median of the same set and rate."""
import json, statistics as st, sys
for f in sys.argv[1:]:
    R = [json.loads(l) for l in open(f)]; print(f)
    def cost(r): return r["burst_cycles"] / r["burst_n"] + sum(t.get("cycles_s", 0) for t in r["threads"] if t["name"] != "main") / r["rate"]
    M = {}
    for r in R:
        if r["rate"] >= 100000: M.setdefault((r["rate"], r["set"], r["name"] + " " + " ".join(f"{k}={v}" for k, v in r["opts"].items())), []).append(cost(r))
    sets = sorted({k[1] for k in M}); names = sorted({k[2] for k in M if k[2].startswith("dot-logger")})
    for rate in sorted({k[0] for k in M}):
        for n in names: print(f"  {rate:6} {n:28}", "  ".join(f"{s}: {st.median(M[rate, s, n]):5.0f} = {st.median(M[rate, s, n]) / st.median(M[rate, s, 'rosbag2-crc ']):.2f}x" for s in sets))
