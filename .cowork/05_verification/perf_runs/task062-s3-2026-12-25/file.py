import json, subprocess, sys, tempfile, os, collections, statistics
root, reps = sys.argv[1], int(sys.argv[2]); cases = sys.argv[3].split(',')
C = {"256": ("size:256", "--rate", "2800000", 2), "h6": ("h6", "--k", "300", 2), "4k": ("size:4096", "--rate", "400000", 2), "low": ("size:256", "--rate", "50000", 2), "64k": ("size:65536", "--rate", "30000", 2)}
V = [("base", "h", None), ("new64", "h2", "64"), ("new128", "h2", "128"), ("new320", "h2", "320")]
if len(sys.argv) > 4: V = [v for v in V if v[0] in sys.argv[4].split(',')]
res = collections.defaultdict(list)
for i in range(reps):
    for c in cases:
        for name, b, wb in (V if i % 2 == 0 else V[::-1]):
            p, f, l, s = C[c]; env = dict(os.environ); 
            if wb: env["WB"] = wb
            with tempfile.TemporaryDirectory(dir=root) as d:
                o = subprocess.run(["/data/build/prof062/" + b, "--mode", "file", "--profile", p, f, l, "--seconds", str(s), "--dir", d, "--ring-mib", "1024"], capture_output=True, text=True, env=env)
            r = json.loads(o.stdout); assert "error" not in r, r
            n = r["rt"]["accepted"]; cpu = {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}
            res[c, name].append((n / s, cpu.get("dot-logger-io", 0) * 1e6 / n, cpu.get("dot-logger-host", cpu.get("dot-logger-hos", 0)) * 1e6 / n))
for (c, name), v in res.items():
    print(f"{c:4} {name:7} acc/s mean {statistics.mean(x[0] for x in v):10.0f} [{min(x[0] for x in v):.0f}..{max(x[0] for x in v):.0f}]  io ns {statistics.mean(x[1] for x in v):6.0f}  host ns {statistics.mean(x[2] for x in v):5.0f}")
