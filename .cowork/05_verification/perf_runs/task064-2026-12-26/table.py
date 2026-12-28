"""table.py FILE...: medians (min-max) over the runs. The cost of a logger is the CPU of the calling thread inside the bursts plus
that of every other thread (the logger's own and the one that synchronizes) in the 2 s window. What the calling thread spends on
waking each millisecond belongs to the bench and is left out; `null` shows what is left of the bench. Rate 0 is per second.
Cycles are counted by perf. `~` marks cycles estimated from the clock of the CPU, which are not fit for a verdict."""
import json, statistics as st, sys
R = [json.loads(l) for f in sys.argv[1:] for l in open(f)]
def cyc(t): return t["cycles_s"] if "cycles_s" in t else t["ms_s"] * 1e6 * (t["ghz"] or 0)
def show(v): return f"{st.median(v):.0f} ({min(v):.0f}-{max(v):.0f})"
for rate in sorted({r["rate"] for r in R}):
    per = rate or 1000; print(f"\nrate {rate}: " + ("per record: ns | cycles" if rate else "per second: us | k cycles") + " || call ns/cycles, then each thread ns/cycles/sleeps per s || burst p99 us")
    G = {}
    for r in R:
        if r["rate"] == rate: G.setdefault((r["name"], " ".join(f"{k}={v}" for k, v in r["opts"].items()), r["set"]), []).append(r)
    rows = []
    for (name, opt, s), g in G.items():
        real = all(r["burst_cycles"] or not rate for r in g) and all("cycles_s" in t for r in g for t in r["threads"] if t["ms_s"] > 1); mark = "" if real else "~"; C, Y, T = [], [], {}
        for r in g:
            n = max(r.get("burst_n", r["n"]), 1); m = next(t for t in r["threads"] if t["name"] == "main"); others = [t for t in r["threads"] if t is not m]
            call = r["burst_cpu_ns"] / n if rate else 0; cc = r["burst_cycles"] / n if rate and real else call * (m["ghz"] or 0)
            C.append(call + sum(t["ms_s"] for t in others) * 1e6 / per); Y.append(cc + sum(map(cyc, others)) / per); T.setdefault("call", []).append((call, cc, 0)); seen = {}
            for t in others: seen[t["name"]] = i = seen.get(t["name"], 0) + 1; T.setdefault(t["name"] + (f"#{i}" if i > 1 else ""), []).append((t["ms_s"] * 1e6 / per, cyc(t) / per, t["sleeps_s"]))
        parts = " ".join(f"{k} " + "/".join(f"{st.median(c):.0f}" for c in zip(*v)) for k, v in T.items())
        rows.append((st.median(Y), f"  {name + ' ' + opt:30} {s} n={len(g)} {show(C)} | {mark}{show(Y)} || {parts} || {st.median(r['burst_p99'] for r in g) / 1e3:.0f} | outside {max(r['outside_cores'] for r in g):.2f}"))
    print("\n".join(x for _, x in sorted(rows)))
