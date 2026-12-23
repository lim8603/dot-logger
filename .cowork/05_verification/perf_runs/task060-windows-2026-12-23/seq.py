"""seq.py <trace prefix> [losses to print]: state and event order when both sides sleep

Replays the ACK counters: Q = client queued an ACK RPC (records), T/D = its
task started/finished, o = client socket write, r = server socket read,
A = server applied ACKs, w = server write, i = client read, F = record taken.
"""

import collections
import pathlib
import sys

import numpy as np

sys.argv, args = [sys.argv[0]], sys.argv[1:]
src = pathlib.Path(__file__).with_name("stalls.py").read_text(encoding="utf-8").split("res = [main")[0]
exec(src)  # load(), WHO

t, k, cpu, v = load(args[0])
show = int(args[1]) if len(args) > 1 else 2
start = t[k == ord("0")][0] + 300_000_000
ch = [chr(c) for c in range(256)]
cum = {c: np.cumsum(np.where(k == ord(c), v, 0)) for c in "oriwAQ"}
num = {c: np.cumsum(k == ord(c)) for c in "QTDAFSOG"}
io = [i for i in range(len(k)) if ch[k[i]] in "KUku"]
cp = sp = None
both = []
for i in io:
    c = ch[k[i]]
    if c == "K":
        cp = i
    elif c == "k":
        sp = i
    else:
        if cp is not None and sp is not None and t[i] - max(t[cp], t[sp]) > 1_000_000 and t[i] > start:
            both.append((max(cp, sp), i, cp, sp))
        if c == "U":
            cp = None
        else:
            sp = None
print("both asleep > 1 ms:", len(both), pct(np.array([t[b] - t[a] for a, b, *_ in both])))
state, first = collections.Counter(), collections.Counter()
for a, b, cp, sp in both:
    s = (
        f"rpc sent-finished {num['Q'][a] - num['D'][a]}",
        f"rpc started-applied {num['T'][a] - num['A'][a]}",
        f"client->server bytes unread {cum['o'][a] - cum['r'][a]}",
        f"server->client bytes unread {cum['w'][a] - cum['i'][a]}",
    )
    state[s] += 1
    first[ch[k[b]] + " then " + "".join(ch[x] for x in k[b + 1:b + 9])] += 1
for s, n in state.most_common(8):
    print(f"  {n:4} |", " | ".join(s))
print("  records taken but not ACKed (F - Q sum):", pct(np.array([num["F"][a] - cum["Q"][a] for a, *_ in both]), 1).replace(" ms", ""))
print("  records sent but not ACKed at the server (S - A sum):", pct(np.array([num["S"][a] - cum["A"][a] for a, *_ in both]), 1).replace(" ms", ""))
print("  woken by:", first.most_common(5))
for a, b, cp, sp in both[:show]:
    print(f"--- {(t[a] - start) / 1e9:.5f}s asleep {(t[b] - t[a]) / 1e6:.2f} ms")
    for lo, hi in ((max(0, a - 400), a + 1), (b, b + 60)):
        run = []
        for i in range(lo, hi):
            c = ch[k[i]]
            if c in "OGHjnm":
                continue
            run.append(f"{(t[i] - t[a]) / 1e3:.0f}{'c' if WHO.get(c) == 'client' else 's'}:{c}{v[i] if v[i] else ''}")
        print("   ", " ".join(run[-70:] if lo < a else run[:40]))
