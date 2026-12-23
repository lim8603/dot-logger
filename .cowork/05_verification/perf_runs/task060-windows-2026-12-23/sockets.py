"""sockets.py <trace prefix>... : the kernel's view of both sockets while both threads sleep (DL_WATCH=1)

For every shared sleep of the server and subscriber threads over 2 ms, reads the
samples another thread took from the middle of the sleep: bytes readable, writable or not,
bytes in flight (sent, not acknowledged by TCP), bytes received by TCP, retransmissions.
"""

import collections
import pathlib
import sys

import numpy as np

args = sys.argv[1:]
src = pathlib.Path(__file__).with_name("stalls.py").read_text(encoding="utf-8").split("res = [main")[0]
exec(src)  # load()


def at(t, k, v, kind, when):
    i = np.flatnonzero(k == ord(kind))
    j = np.searchsorted(t[i], when) - 1
    return int(v[i[j]]) if j >= 0 else None


total = collections.Counter()
for prefix in args:
    t, k, cpu, v = load(prefix)
    start = t[k == ord("0")][0] + 300_000_000
    cum = {c: np.cumsum(np.where(k == ord(c), v, 0)) for c in "oriw"}
    cp = sp = None
    print("==", prefix.replace("\\", "/").split("/")[-1])
    for i in np.flatnonzero(np.isin(k, [ord(c) for c in "KUku"])):
        c = chr(k[i])
        if c == "K":
            cp = i
        elif c == "k":
            sp = i
        else:
            if cp is not None and sp is not None and t[i] > start:
                a = max(cp, sp)
                if t[i] - t[a] > 2_000_000:
                    mid = t[a] + (t[i] - t[a]) // 2
                    m, n = at(t, k, v, "M", mid), at(t, k, v, "N", mid)
                    row = {
                        "server readable": m & 0xFFFFFFFF, "server writable": m >> 40, "server in flight": at(t, k, v, "B", mid),
                        "client readable": n & 0xFFFFFFFF, "client in flight": at(t, k, v, "b", mid),
                        "retrans/timeouts server": at(t, k, v, "Y", mid), "client": at(t, k, v, "y", mid),
                    }
                    unread = int(cum["o"][a] - cum["r"][a])
                    total[(f"server unread {'>0' if unread else '0'}", f"kernel readable {'>0' if row['server readable'] else '0'}", f"kernel writable {row['server writable']}",
                           f"server in flight {'>0' if row['server in flight'] else '0'}", f"client in flight {'>0' if row['client in flight'] else '0'}")] += 1
                    print(f"{(t[a] - start) / 1e9:8.4f}s {(t[i] - t[a]) / 1e6:5.1f} ms | written by client, not read {unread} | {row}")
            if c == "U":
                cp = None
            else:
                sp = None
print("SUMMARY")
for key, n in total.most_common():
    print(f"  {n:4}", " | ".join(key))
