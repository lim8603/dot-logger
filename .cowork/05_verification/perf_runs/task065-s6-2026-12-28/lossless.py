import fcntl, json, subprocess
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
R = {}
for i in range(8):
    for rate in (140000, 180000, 240000, 300000):
        for b in ("base", "head")[:: 1 if i % 2 else -1]:
            o = subprocess.run([f"/data/build/t065/s6/target-{b}-tp/release/dot-logger-throughput", "--mode", "net", "--profile", "size:256", "--rate", str(rate), "--seconds", "3", "--ack-window", "512", "--window-mib", "8"], capture_output=True, text=True)
            k = json.loads(o.stdout)["clients"][0]; R.setdefault((rate, b), []).append(k["gap_records"])
            open("lossless.jsonl", "a").write(json.dumps(dict(rate=rate, bin=b, round=i, gap=k["gap_records"], rx=k["unique_total"] / 3)) + "\n")
for (rate, b), g in sorted(R.items()): print(rate, b, "runs without a gap", sum(x == 0 for x in g), "/", len(g), "gaps", g)
