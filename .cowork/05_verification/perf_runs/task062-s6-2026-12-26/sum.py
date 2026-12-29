#!/usr/bin/env python3
"""sum.py DIR: the tables of docs/performance.md, medians and min - max. Rates count the 2,000,000 timed records."""
import json, re, statistics as st, sys, collections
D = sys.argv[1]; J = lambda f: [json.loads(l) for l in open(f"{D}/{f}")]
ssd, mem = J("cmp-ssd.jsonl"), J("cmp-mem.jsonl")
def show(v, f="{:.2f}"): return f"{f.format(st.median(v))} ({f.format(min(v))} - {f.format(max(v))})"
names = list(dict.fromkeys(r["name"] for r in ssd))
def pick(R, n, mode): return [r for r in R if r["name"] == n and r["mode"] == mode]
print("## loggers: M rec/s durable on SSD | CPU ns/rec | peak MiB | B/rec | M rec/s in memory | CPU | peak | lost | runs")
for n in sorted(names, key=lambda n: -st.median(r["n"] / r["durable_s"] for r in pick(ssd, n, "thr"))):
    a, b = pick(ssd, n, "thr"), pick(mem, n, "thr"); L = lambda R: sum(r["records"] - r.get("found", r["records"]) for r in R)
    print(f"{n:16}", show([r["n"] / r["durable_s"] / 1e6 for r in a]), "|", show([r["cpu_s"] / r["records"] * 1e9 for r in a], "{:.0f}"), "|", show([r["peak_mib"] for r in a], "{:.0f}"), "|", f"{a[0]['file_bytes'] / a[0]['records']:.0f}", "|",
          show([r["n"] / r["file_s"] / 1e6 for r in b]), "|", show([r["cpu_s"] / r["records"] * 1e9 for r in b], "{:.0f}"), "|", show([r["peak_mib"] for r in b], "{:.0f}"), "|", L(a + b + pick(ssd, n, "lat")), "|", len(a), len(b), "retries", a[0].get("retries"))
print("## call latency, ns: p50 | p99 | p99.9 | max")
for n in sorted(names, key=lambda n: st.median(r["p50"] for r in pick(ssd, n, "lat"))):
    a = pick(ssd, n, "lat"); print(f"{n:16}", " | ".join(show([r[k] for r in a], "{:.0f}") for k in ("p50", "p99", "p999", "max")), "syncs", [r.get("syncs") for r in a])
print("## most received")
g = collections.defaultdict(list)
for r in J("net-most.jsonl"): g[r["size"], r["window"]].append(r["run"]["clients"][0]["unique_total"] / 2)
for (s, w), v in g.items(): print(s, w, show(v, "{:.0f}"), f"{st.median(v) * s / 1e6:.0f} MB/s")
v = [r["run"]["rt"]["accepted"] / 2 for r in J("file-most.jsonl")]; print("file alone 256", show(v, "{:.0f}"), "refused", [r["run"]["rt"]["refused"] for r in J("file-most.jsonl")], [r["run"]["file"]["is_success"] for r in J("file-most.jsonl")])
print("## query: median of ns/rec (min - max)")
q = collections.OrderedDict(); k = None
for l in open(f"{D}/query.txt"):
    if l.startswith("=="): k = l.split()[1:]; continue
    m = re.match(r"(\S+)\s+(\d+) rec\s+([\d.]+) s", l)
    if m: q.setdefault((*k, m[1]), []).append((float(m[3]), int(m[2])))
    m = re.search(r"poll us p50 ([\d.]+) p99 ([\d.]+) p99.9 ([\d.]+) max (\d+)", l)
    if m: q.setdefault((*k, "poll"), []).append(tuple(float(x) for x in m.groups()))
for k, v in q.items():
    if k[2] == "poll": print(*k, "us p50 %.2f p99 %.2f p99.9 %.1f max %.0f" % tuple(st.median(x[i] for x in v) for i in range(4)))
    else: print(*k, show([a / n * 1e9 for a, n in v], "{:.0f}"), f"ns/rec, {st.median(a for a, _ in v):.4f} s, {v[0][1]} rec")
print("## lossless"); R = J("lossless.jsonl")
for r in J("lossless-result.jsonl"):
    c = [x for x in R if (x["mode"], x["profile"], x["window"]) == (r["mode"], r["profile"], r["window"])]
    lost = [x for x in c if not x["lossless"] and (r["rate"] is None or x["rate"] > r["rate"])]; low = min(lost, key=lambda x: x["rate"]) if lost else None
    print(r["mode"], r["profile"], r["window"], "passes", r["passes"], "rate", r["rate"], r["state"], "| next lossy", low and (low["rate"], low["seconds"], "gap", low["gap"], "refused", low["refused"], "of", low["accepted"] + low["refused"]))
