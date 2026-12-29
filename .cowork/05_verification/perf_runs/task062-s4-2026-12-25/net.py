import json, subprocess, sys, collections, statistics
reps = int(sys.argv[1]); cases = sys.argv[2].split(',')
C = {"4k": ("size:4096", 300000, 2, 512), "256": ("size:256", 700000, 2, 512), "64k": ("size:65536", 30000, 2, 100), "4k-301MB": ("size:4096", 73500, 4, 512), "4k-w128": ("size:4096", 36000, 3, 128), "4k-w128-full": ("size:4096", 300000, 2, 128), "1k": ("size:1024", 500000, 2, 512), "256-80k": ("size:256", 80000, 3, 128)}
res = collections.defaultdict(list)
for i in range(reps):
    for c in cases:
        for b in (("h", "h3") if i % 2 == 0 else ("h3", "h")):
            p, l, s, w = C[c]
            o = subprocess.run(["/data/build/prof062/" + b, "--mode", "net", "--profile", p, "--rate", str(l), "--seconds", str(s), "--ack-window", str(w), "--window-mib", "8"], capture_output=True, text=True)
            r = json.loads(o.stdout); assert "error" not in r, r
            k = r["clients"][0]; n = k["unique_total"]; cpu = {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}
            res[c, b].append((n / s, k["gap_records"], cpu.get("dot-logger-remote", cpu.get("dot-logger-remo", 0)) * 1e6 / n, cpu.get("dot-logger-network", cpu.get("dot-logger-netw", 0)) * 1e6 / n))
for (c, b), v in res.items():
    m = lambda j: statistics.mean(x[j] for x in v)
    open(sys.argv[3], "a").write(json.dumps({"case": c, "binary": b, "rx_gap_serverns_networkns": v}) + "\n") if len(sys.argv) > 3 else None
    print(f"{c:9} {'base' if b == 'h' else 'cut '} rx/s {m(0):9.0f} [{min(x[0] for x in v):.0f}..{max(x[0] for x in v):.0f}]  gap {[x[1] for x in v]}  server ns {m(2):7.0f}  network ns {m(3):6.0f}")
