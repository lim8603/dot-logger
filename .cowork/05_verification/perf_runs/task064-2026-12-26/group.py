"""group.py DATA THREAD RATE SECONDS: cycles per record of one thread by kind of work, from `perf record -e cycles -g` data.
A sample belongs to the first group that matches its innermost frames; kernel time belongs to the system call that caused it."""
import collections, re, subprocess, sys
data, thread, rate, secs = sys.argv[1], sys.argv[2][:15], int(sys.argv[3]), float(sys.argv[4])
G = [("allocate/free", r"malloc|_int_free|\bfree\b|calloc|unlink_chunk|arena"), ("completion ledger", r"completion::"), ("sync sweep + control", r"control::"), ("capture ring", r"capture::"),
     ("routing + hand-over", r"routing::"), ("file: record -> MCAP", r"storage::codec|prost::|mcap::|binrw::|crc32|storage::writer|chunk_sink|io::Write"), ("file: segments, space", r"storage::|deleter::|diagnostics::"), ("clock", r"clock_gettime|vdso|Instant|Timespec"), ("logger loop", r"logger::")]
C = collections.Counter(); K = collections.Counter(); T = 0
def group(f):
    for s in f:
        for g, p in G:
            if re.search(p, s): return g
    return "other"
out = subprocess.run(["perf", "script", "-i", data, "--comm", thread, "-F", "comm,period,ip,sym"], capture_output=True, text=True).stdout
for block in out.split("\n\n"):
    L = block.strip().splitlines()
    if len(L) < 2: continue
    n = int(L[0].split()[-1].rstrip(":")) if L[0].split()[-1].rstrip(":").isdigit() else 0; F = [l.strip().split(" ", 1)[-1] for l in L[1:]]; A = [l.strip().split(" ", 1)[0] for l in L[1:]]; T += n
    if A[0].startswith("ffff"):
        user = " ".join(f for f, a in zip(F, A) if not a.startswith("ffff"))
        k = "kernel: write" if re.search(r"Write>::write|::write|io_turn.*write", user) and "sleep" not in user else "kernel: sleep and wake" if "sleep" in user else "kernel: fsync" if "sync" in user else "kernel: other"
        C[k] += n; K[" < ".join(re.sub(r"<[^<>]*>", "", f)[-50:] for f, a in zip(F, A) if not a.startswith("ffff"))[:150]] += n
    else: C[group(F)] += n
print(f"{thread} {rate}/s: {T / rate / secs:.0f} cycles per record")
for g, n in C.most_common(): print(f"  {n / rate / secs:6.0f}  {100 * n / T:4.1f} %  {g}")
for g, n in K.most_common(6): print(f"      kernel {n / rate / secs:5.0f}  {g}")
