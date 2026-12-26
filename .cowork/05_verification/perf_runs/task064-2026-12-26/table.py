"""table.py FILE...: medians (min-max) per logger, rate and option. ns/rec at rate 0 is shown as ms of CPU per second."""
import json, statistics as st, sys
R = [json.loads(l) for f in sys.argv[1:] for l in open(f)]; key = lambda r: (r["rate"], r["name"], " ".join(f"{k}={v}" for k, v in r["opts"].items()), r["set"])
for rate in sorted({r["rate"] for r in R}):
    unit = "ns/rec" if rate else "ms/s"; print(f"\nrate {rate}: whole-run CPU {unit} (min-max) | per thread in the window: CPU {unit}, k cycles per record, sleeps/s")
    G = {}
    for r in R:
        if r["rate"] == rate: G.setdefault(key(r), []).append(r)
    cpu = lambda r: r["cpu_ns"] / r["n"] if rate else sum(t["ms_s"] for t in r["threads"])
    for k, g in sorted(G.items(), key=lambda x: st.median(map(cpu, x[1]))):
        v = [cpu(r) for r in g]; T = {}
        for r in g:
            seen = {}
            for t in r["threads"]: i = seen[t["name"]] = seen.get(t["name"], 0) + 1; T.setdefault((t["name"], i), []).append(t)
        part = lambda f, x: st.median(f(t) for t in x); s = []
        for (name, _), x in T.items():
            ms = part(lambda t: t["ms_s"], x)
            if ms > 0.3: ghz = part(lambda t: t["ghz"] or 0, x); c = ms * 1e6 / rate if rate else ms; s.append(f"{name} {c:.0f}" + (f"/{c * ghz / 1e3:.2f}k" if rate else "") + f"@{ghz:.1f}GHz/{part(lambda t: t['sleeps_s'], x):.0f}")
        print(f"  {k[1] + ' ' + k[2]:28} {k[3]} n={len(g)} {st.median(v):6.0f} ({min(v):.0f}-{max(v):.0f}) | " + " | ".join(s) + f" | outside {max(r['outside_cores'] for r in g):.2f} | burst p99 {st.median(r['burst_p99'] for r in g) / 1e3:.0f} us")
