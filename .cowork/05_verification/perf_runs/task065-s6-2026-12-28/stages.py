import fcntl, json, statistics as st, subprocess
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX)
B = ["base", "s1", "s2", "s3", "s4", "head"]; R = {b: [] for b in B}
for i in range(18):
    order = B[i % 6:] + B[:i % 6]
    for b in order[:: 1 if i % 2 else -1]:
        o = subprocess.run([f"/data/build/t065/s6/target-{b}-tp/release/dot-logger-throughput", "--mode", "net", "--profile", "size:256", "--rate", "700000", "--seconds", "2", "--ack-window", "512", "--window-mib", "8"], capture_output=True, text=True)
        r = json.loads(o.stdout); R[b].append(r["clients"][0]["unique_total"] / 2)
        open("bisect.jsonl", "a").write(json.dumps(dict(bin=b, round=i, raw=r)) + "\n")
for b in B: v = sorted(R[b]); print(b, round(st.median(v)), "quartiles", round(v[4]), round(v[13]), "x%.3f" % (st.median(v) / st.median(R["base"])))
