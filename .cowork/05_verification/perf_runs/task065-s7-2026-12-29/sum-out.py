import json, statistics as st, sys, collections
G = collections.defaultdict(list)
for l in open(sys.argv[1]): r = json.loads(l); G[(r["per_ms"], r["kind"], r["set"])].append(r)
med = lambda L, f: st.median(f(r) for r in L)
print("rate kind set n path  total = caller + others | threads | p50 p99 ns | peak | refused, client gaps")
for (rate, k, s), L in G.items():
    T = {t: round(med(L, lambda r: r["threads"].get(t, 0))) for t in L[0]["threads"]}
    tot = [r["caller"] + r["others"] for r in L]
    print(rate, k, s, len(L), L[0]["path"], f"{st.median(tot):.0f} [{min(tot):.0f}-{max(tot):.0f}] = {med(L, lambda r: r['caller']):.0f} + {med(L, lambda r: r['others']):.0f} |", T, "|", med(L, lambda r: r["p50"]), med(L, lambda r: r["p99"]), "|", med(L, lambda r: r["peak_mib"]), "|", sum(r["refused"] for r in L), [r["client"].get("gap_records") for r in L if r["client"]], "" if all(r["ok"] for r in L) else "NOT OK")
