import json, statistics as st, sys, collections
G = collections.defaultdict(list)
for l in open(sys.argv[1]): r = json.loads(l); G[(r["case"], r["set"], r["bin"])].append(r)
for c, s in dict.fromkeys((k[0], k[1]) for k in G):
    print(c, s, *(f"| {b}: rx {st.median(r['rx'] for r in G[(c, s, b)]):.0f} [{min(r['rx'] for r in G[(c, s, b)]):.0f}-{max(r['rx'] for r in G[(c, s, b)]):.0f}] gaps {sorted(r['gap'] for r in G[(c, s, b)])[:8]} dup {sum(r['dup'] for r in G[(c, s, b)])}" for b in ("base", "new")))
