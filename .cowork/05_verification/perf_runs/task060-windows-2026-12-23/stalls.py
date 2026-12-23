"""stalls.py <trace prefix>... : what every thread did around each loss (trace-windows.patch)

Reads `<prefix>-<pid>.bin` of the logger and the subscriber process. Times are
wall-clock nanoseconds. A loss = refused offers less than 2 ms apart.
"""

import collections
import glob
import json
import sys

import numpy as np

WHO = {**dict.fromkeys("kurxXwSPA", "server"), **dict.fromkeys("OGnm", "net"),
       **dict.fromkeys("Hj", "host"), **dict.fromkeys("KUiIoZTDQLVFEe", "client")}
WAIT = {"k": "parked", "K": "parked", "n": "parked", "H": "sleep"}
CODE = {w: i for i, w in enumerate(("server", "net", "host", "client"))}


def pct(x, scale=1e6):
    if not len(x):
        return "none"
    q = np.percentile(x, [50, 90, 99, 100]) / scale
    return "n {} p50/90/99/max {:.2f} {:.2f} {:.2f} {:.2f} ms".format(len(x), *q)


def load(prefix):
    parts = []
    for f in glob.glob(glob.escape(prefix) + "-*.bin"):
        a = np.fromfile(f, dtype="<u8").reshape(-1, 2)
        parts.append(a[a[:, 0] > 1])
    a = np.concatenate(parts)
    a = a[np.argsort(a[:, 0], kind="stable")]
    t, y = a[:, 0].astype(np.int64), a[:, 1]
    return t, (y >> np.uint64(56)).astype(np.uint8), ((y >> np.uint64(48)) & np.uint64(255)).astype(int), (y & np.uint64((1 << 48) - 1)).astype(np.int64)


def wake_lag(t, k, sleep, wake, trigger):
    """From the peer's first `trigger` during a park to the wake that ends it."""
    s, w, tr = t[k == ord(sleep)], t[k == ord(wake)], t[k == ord(trigger)]
    e = np.searchsorted(w, s)
    ok = e < len(w)
    s, w = s[ok], w[e[ok]]
    i = np.searchsorted(tr, s)
    ok = i < len(tr)
    s, w, first = s[ok], w[ok], tr[i[ok]]
    ok = first < w
    return s[ok], first[ok], w[ok]


def main(prefix):
    t, k, cpu, v = load(prefix)
    start = t[k == ord("0")][0] + 300_000_000
    print("==", prefix.replace("\\", "/").split("/")[-1], "events", len(t), "timer resolution 100ns", v[k == ord("R")].tolist())
    who = np.full(len(t), -1)
    for c, w in WHO.items():
        who[k == ord(c)] = CODE[w]
    lost = t[k == ord("G")]
    cut = np.flatnonzero(np.diff(lost) > 2_000_000)
    begins, ends = lost[np.r_[0, cut + 1]], lost[np.r_[cut, len(lost) - 1]]
    counts = np.diff(np.r_[0, cut + 1, len(lost)])
    print("losses", len(begins), "records", len(lost), "length", pct(ends - begins))
    silent = {}
    for w, c in CODE.items():
        i = np.flatnonzero(who == c)
        d = np.diff(t[i])
        j = np.flatnonzero(d > 1_000_000)
        silent[w] = [(t[i[x]], t[i[x + 1]], chr(k[i[x]]), chr(k[i[x + 1]]), cpu[i[x]], cpu[i[x + 1]]) for x in j]
        print(f"  {w}: silences > 1 ms {len(j)}, {pct(d[j])}")
    blame, rows = collections.Counter(), []
    for b, e, n in zip(begins, ends, counts):
        o = {}
        for w, l in silent.items():
            hit = [(min(q, e) - max(p, b - 4_000_000), p, q, c0, c1, u0, u1) for p, q, c0, c1, u0, u1 in l if p < e and q > b - 4_000_000]
            if hit:
                o[w] = max(hit)[1:]
        key = " + ".join(f"{w}:{WAIT.get(x[2], 'after ' + x[2])}->{x[3]}" for w, x in o.items() if w != "net") or "nobody silent > 1 ms"
        blame[key] += 1
        rows.append((n, b, e, o))
    for key, n in blame.most_common(12):
        print(f"    {n:4} losses: {key}")
    for n, b, e, o in sorted(rows, key=lambda r: -r[0])[:6]:
        print(f"    loss {n} at {(b - start) / 1e9:.4f}s for {(e - b) / 1e6:.1f} ms |", "; ".join(
            f"{w} {(p - b) / 1e6:+.2f}..{(q - b) / 1e6:+.2f} {c0}>{c1} cpu {u0}>{u1}" for w, (p, q, c0, c1, u0, u1) in o.items()))
    fired, late = v[k == ord("L")], v[k == ord("E")]
    print("  client ACK timer fired", len(fired), "late by", pct(fired), "| waits dropped past deadline", pct(late))
    for name, args in (("server wake after client write", ("k", "u", "o")), ("client wake after server write", ("K", "U", "w"))):
        s, first, w = wake_lag(t, k, *args)
        lag = w - first
        print(f"  {name}: {pct(lag)}, > 1 ms {int((lag > 1e6).sum())}, > 5 ms {int((lag > 5e6).sum())}")
    sleeps = t[k == ord("j")] - t[np.flatnonzero(k == ord("H"))][np.searchsorted(t[k == ord("H")], t[k == ord("j")]) - 1]
    print("  host idle sleep", pct(sleeps), "| host batch records max", int(v[k == ord("H")].max()))
    return {"prefix": prefix, "losses": len(begins), "records": len(lost), "blame": dict(blame)}


res = [main(p) for p in sys.argv[1:]]
if len(res) > 1:
    total = collections.Counter()
    for r in res:
        total.update(r["blame"])
    print("ALL", json.dumps(dict(total.most_common()), ensure_ascii=False))
