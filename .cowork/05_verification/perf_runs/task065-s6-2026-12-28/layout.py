import fcntl, json, statistics as st, subprocess, sys
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
B = ["base-def", "head-def", "base-lto", "head-lto"]; R = {b: [] for b in B}
for i in range(16):
    order = B[i % 4:] + B[:i % 4]
    for b in order[:: 1 if i % 2 else -1]:
        o = subprocess.run([f"/data/build/t065/s6/t-{b}/release/dot-logger-throughput", "--mode", "net", "--profile", "size:256", "--rate", "700000", "--seconds", "2", "--ack-window", "512", "--window-mib", "8"], capture_output=True, text=True)
        r = json.loads(o.stdout); n = r["clients"][0]["unique_total"]; cpu = {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}
        open("layout.jsonl", "a").write(json.dumps(dict(set=sys.argv[1], build=b, round=i, rx=n / 2, records=n, server_cpu_ms=cpu["dot-logger-remo"], network_cpu_ms=cpu["dot-logger-netw"])) + "\n")
        R[b].append((n / 2, cpu["dot-logger-remo"] * 1e3 / n, cpu["dot-logger-netw"] * 1e3 / n))
for b in B: print(b, "rx/s %.0f  server us/rec %.2f  network us/rec %.2f" % tuple(st.median(x[j] for x in R[b]) for j in range(3)))
