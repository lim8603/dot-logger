#!/usr/bin/env python3
"""sum.py FILE... : records/s until the logger is done and until the file is durable, latency, CPU, memory, checks.
The 2,000 warm-up records count too, which adds 0.1 % for every logger."""
import json, statistics as st, sys
for f in sys.argv[1:]:
    R = [json.loads(l) for l in open(f)]; print(f)
    for n in dict.fromkeys(r["name"] for r in R):
        t = [r for r in R if r["name"] == n and r["mode"] == "thr"]; l = [r for r in R if r["name"] == n and r["mode"] == "lat"]
        rate = lambda k: [r["records"] / r[k] / 1e4 for r in t]
        show = lambda v: f"{st.mean(v):5.0f} ({min(v):.0f} ~ {max(v):.0f})"
        lost = sum(r["records"] - r.get("found", r["records"]) for r in t + l)
        dev = [r["device_bytes"] / r["file_bytes"] for r in t if "device_bytes" in r]
        print(f"{n:16} done {show(rate('file_s')):20} durable {show(rate('durable_s')):20} 만/s | {st.mean(r['file_bytes'] / r['records'] for r in t):4.0f} B/rec"
              + ("" if not l else f" | p50 {st.median(r['p50'] for r in l):5.0f} p99 {st.median(r['p99'] for r in l):5.0f} max {min(r['max'] for r in l)}~{max(r['max'] for r in l)} ns")
              + ("" if "cpu_s" not in t[0] else f" | cpu {st.mean(r['cpu_s'] / r['records'] for r in t) * 1e9:4.0f} ns/rec, peak {min(r['peak_mib'] for r in t)}~{max(r['peak_mib'] for r in t)} MiB")
              + f" | lost {lost}" + (f" | device/file {st.mean(dev):.2f}" if dev else ""))
