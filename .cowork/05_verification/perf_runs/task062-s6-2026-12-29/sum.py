#!/usr/bin/env python3
"""sum.py DIR...: the tables of docs/performance.md from the folders of s6.py, medians and min - max. A stage no folder has is
left out. Rates count the 2,000,000 timed records. The CPU of the loggers is not here: it is measured in task066-2026-12-29."""
import collections, json, pathlib, re, statistics as st, sys
F = lambda f: [p for d in sys.argv[1:] if (p := pathlib.Path(d, f)).exists()]
J = lambda f: [json.loads(l) for p in F(f) for l in open(p)]
def show(v, f="{:.2f}"): return f"{f.format(st.median(v))} ({f.format(min(v))} - {f.format(max(v))})"
if ssd := J("cmp-ssd.jsonl"):
    pick = lambda n, mode: [r for r in ssd if r["name"] == n and r["mode"] == mode]
    lost = lambda R: sum(r["records"] - r.get("found", r["records"]) for r in R); names = list(dict.fromkeys(r["name"] for r in ssd))
    print("## loggers: M rec/s durable on SSD | peak MiB | B/rec | lost | runs | syncs | retries")
    for n in sorted((n for n in names if pick(n, "thr")), key=lambda n: -st.median(r["n"] / r["durable_s"] for r in pick(n, "thr"))):
        a = pick(n, "thr"); print(f"{n:18}", show([r["n"] / r["durable_s"] / 1e6 for r in a]), "|", show([r["peak_mib"] for r in a], "{:.0f}"), "|", f"{a[0]['file_bytes'] / a[0]['records']:.0f}", "|", lost(a), "|", len(a), "|", [r.get("syncs") for r in a], "|", [r.get("retries") for r in a])
    print("## call latency, ns: p50 | p99 | p99.9 | longest call of a run: median (min - max); the max is the longest of all runs | lost | syncs")
    for n in sorted(names, key=lambda n: st.median(r["p50"] for r in pick(n, "lat"))):
        a = pick(n, "lat"); print(f"{n:18}", " | ".join(show([r[k] for r in a], "{:.0f}") for k in ("p50", "p99", "p999", "max")), "|", lost(a), "|", [r.get("syncs") for r in a])
if R := J("net-most.jsonl"):
    print("## most received"); g = collections.defaultdict(list)
    for r in R: g[r["size"], r["window"]].append(r["run"]["clients"][0]["unique_total"] / r["run"]["conditions"]["seconds"])
    for (s, w), v in g.items(): print(s, w, show(v, "{:.0f}"), f"{st.median(v) * s / 1e6:.0f} MB/s", len(v), "runs")
if R := [r["run"] for r in J("file-most.jsonl")]:
    print("file alone 256", show([r["rt"]["accepted"] / r["conditions"]["seconds"] for r in R], "{:.0f}"), "refused", [r["rt"]["refused"] for r in R], [r["file"]["is_success"] for r in R])
if F("query.txt"):
    print("## query: median of ns/rec (min - max)"); q = {}; k = None
    for l in (l for p in F("query.txt") for l in open(p)):
        if l.startswith("=="): k = l.split()[1:]; continue
        m = re.match(r"(\S+)\s+(\d+) rec\s+([\d.]+) s", l)
        if m: q.setdefault((*k, m[1]), []).append((float(m[3]), int(m[2])))
        m = re.search(r"poll us p50 ([\d.]+) p99 ([\d.]+) p99.9 ([\d.]+) max (\d+)", l)
        if m: q.setdefault((*k, "poll"), []).append(tuple(float(x) for x in m.groups()))
    for k, v in q.items():
        if k[2] == "poll": print(*k, "us p50 %.2f p99 %.2f p99.9 %.1f max %.0f" % tuple(st.median(x[i] for x in v) for i in range(4)), "longest of all %.0f" % max(x[3] for x in v))
        else: print(*k, show([a / n * 1e9 for a, n in v], "{:.0f}"), f"ns/rec, {show([a * 1e3 for a, _ in v], '{:.1f}')} ms, {v[0][1]} rec")
if C := J("lossless.jsonl"):
    print("## lossless")
    for r in J("lossless-result.jsonl"):
        c = [x for x in C if (x["mode"], x["profile"], x["window"]) == (r["mode"], r["profile"], r["window"])]
        bad = [x for x in c if not x["lossless"] and (r["rate"] is None or x["rate"] > r["rate"])]; low = min(bad, key=lambda x: x["rate"]) if bad else None
        print(r["mode"], r["profile"], r["window"], "passes", r["passes"], "rate", r["rate"], r["state"], "| next lossy", low and (low["rate"], low["seconds"], "gap", low["gap"], "refused", low["refused"], "of", low["accepted"] + low["refused"]))
if L := J("load.jsonl"):
    print("## CPU used outside, cores: median, max | samples over 0.5")
    for s in dict.fromkeys(r["stage"] for r in L):
        v = [r["outside_cores"] for r in L if r["stage"] == s]; print(s, f"{st.median(v):.2f} {max(v):.2f} | {sum(x > 0.5 for x in v)} of {len(v)}")
