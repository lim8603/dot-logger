"""wake.py <trace prefix>... : how each shared sleep (> 2 ms) of the server and subscriber threads ended"""
import pathlib
import sys

import numpy as np

args = sys.argv[1:]
src = pathlib.Path(__file__).with_name("stalls.py").read_text(encoding="utf-8").split("res = [main")[0]
exec(src)  # load()
n = before = timer = 0
gaps, lag = [], []
for prefix in args:
    t, k, cpu, v = load(prefix)
    start = t[k == ord("0")][0] + 300_000_000
    T = {c: t[k == ord(c)] for c in "KUkuoL"}
    nxt = lambda c, x: T[c][min(np.searchsorted(T[c], x), len(T[c]) - 1)]
    cp = sp = None
    for i in np.flatnonzero(np.isin(k, [ord(c) for c in "KUku"])):
        c = chr(k[i])
        if c == "K":
            cp = i
        elif c == "k":
            sp = i
        else:
            if cp is not None and sp is not None and t[max(cp, sp)] > start and t[i] - t[max(cp, sp)] > 2_000_000:
                a = t[max(cp, sp)]
                u, U, o, L = nxt("u", a), nxt("U", a), nxt("o", a), nxt("L", a)
                n += 1
                before += u < o
                timer += 0 <= L - U < 50_000
                gaps.append(abs(int(u) - int(U)))
                lag.append(int(o) - int(u))
            if c == "U":
                cp = None
            else:
                sp = None
print(f"sleeps {n}: ended with the client ACK timer {timer}, server woke before the client wrote anything {before}")
print("  |server wake - client wake|", pct(np.array(gaps)), "| client's next write after the server wake", pct(np.array(lag)))
