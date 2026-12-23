"""grid.py <trace prefix>... : do shared sleeps end on the 15.625 ms clock grid, and are the socket samples fresh?

The phase of the end of every shared sleep (> 2 ms) modulo 15.625 ms is compared
with the phase of random instants: R = length of the mean phase vector (1 = always the
same phase, about 1/sqrt(n) = no relation). The grid drifts, so it is taken per run.
"""

import pathlib
import sys

import numpy as np

args = sys.argv[1:]
src = pathlib.Path(__file__).with_name("stalls.py").read_text(encoding="utf-8").split("res = [main")[0]
exec(src)  # load()
TICK = 15_625_000


def phase(x):
    z = np.exp(2j * np.pi * ((x % TICK) / TICK))
    return abs(z.mean())


for prefix in args:
    t, k, cpu, v = load(prefix)
    start = t[k == ord("0")][0] + 300_000_000
    cp = sp = None
    begin, end, server_first = [], [], 0
    for i in np.flatnonzero(np.isin(k, [ord(c) for c in "KUku"])):
        c = chr(k[i])
        if c == "K":
            cp = i
        elif c == "k":
            sp = i
        else:
            if cp is not None and sp is not None and t[i] > start and t[i] - max(t[cp], t[sp]) > 2_000_000 and t[max(cp, sp)] > start:
                begin.append(t[max(cp, sp)])
                end.append(t[i])
                server_first += c == "u"
            if c == "U":
                cp = None
            else:
                sp = None
    begin, end = np.array(begin), np.array(end)
    name = prefix.replace("\\", "/").split("/")[-1]
    print(f"{name}: shared sleeps {len(end)} {pct(end - begin)} | end phase R {phase(end):.2f}, begin phase R {phase(begin):.2f}, chance {1 / max(len(end), 1) ** .5:.2f} | server woke first {server_first}")
    if (k == ord("M")).any():
        for kind, side in (("B", "server"), ("b", "client")):
            i = np.flatnonzero(k == ord(kind))
            mid = begin + (end - begin) // 2
            j = np.searchsorted(t[i], mid) - 1
            changed = [len(set(v[i][(t[i] > a + 300_000) & (t[i] < b - 300_000)])) for a, b in zip(begin, end)]
            print(f"   {side} samples: age at mid-sleep {pct(mid - t[i][j])}; distinct in-flight values inside a sleep, median {np.median(changed):.0f} max {max(changed)}")
