"""direction.py <trace prefix>... : which bytes were under way when both threads slept (> 2 ms, after the load began)"""
import collections
import pathlib
import sys

import numpy as np

args = sys.argv[1:]
src = pathlib.Path(__file__).with_name("stalls.py").read_text(encoding="utf-8").split("res = [main")[0]
exec(src)  # load()
for prefix in args:
    t, k, cpu, v = load(prefix)
    start = t[k == ord("0")][0] + 300_000_000
    cum = {c: np.cumsum(np.where(k == ord(c), v, 0)) for c in "wior"}
    cp = sp = None
    table, down = collections.Counter(), []
    for i in np.flatnonzero(np.isin(k, [ord(c) for c in "KUku"])):
        c = chr(k[i])
        if c == "K":
            cp = i
        elif c == "k":
            sp = i
        else:
            if cp is not None and sp is not None and t[max(cp, sp)] > start and t[i] - t[max(cp, sp)] > 2_000_000:
                a = max(cp, sp)
                d, u = int(cum["w"][a] - cum["i"][a]), int(cum["o"][a] - cum["r"][a])
                table[("server->client data " + ("under way" if d > 0 else "all read" if d == 0 else "unknown (negative)"), "client->server data " + ("under way" if u > 0 else "all read" if u == 0 else "unknown (negative)"))] += 1
                down.append(d)
            if c == "U":
                cp = None
            else:
                sp = None
    print(prefix.replace("\\", "/").split("/")[-1], dict(table), "| server->client bytes under way: distinct", len(set(down)), "min/median/max", min(down), int(np.median(down)), max(down))
