import json, statistics as st, sys
for f in sys.argv[1:]:
    R = [json.loads(l) for l in open(f)]; print(f, "rate", R[0]["rate"], "| CPU ns/rec all (min-max) | caller | background | one burst p50 / p99 / max us | peak MiB | refused")
    m = lambda n, k: st.median(k(r) for r in R if r["name"] == n)
    for n in sorted(dict.fromkeys(r["name"] for r in R), key=lambda n: m(n, lambda r: r["cpu_ns"])):
        a = [r["cpu_ns"] / r["n"] for r in R if r["name"] == n]
        print(f"{n:16} {st.median(a):6.0f} ({min(a):.0f}-{max(a):.0f}) | {m(n, lambda r: r['caller_ns'] / r['n']):5.0f} | {m(n, lambda r: (r['cpu_ns'] - r['caller_ns']) / r['n']):5.0f} | {m(n, lambda r: r['burst_p50'] / 1e3):7.1f} {m(n, lambda r: r['burst_p99'] / 1e3):8.1f} {max(r['burst_max'] / 1e3 for r in R if r['name'] == n):8.1f} | {m(n, lambda r: r['peak_mib']):4.0f} | {max(r.get('retries', 0) for r in R if r['name'] == n)}")
