#!/usr/bin/env python3
"""Where one thread spent its CPU time: samples of prof.c, inlined frames expanded.

  sym.py PROF.<pid> THREAD [ROWS]

THREAD is the name's first 15 characters. Prints the share of samples whose
stack passes each dot-logger or mcap function, then the innermost such line
with the function that ran.
"""
import collections, re, struct, subprocess, sys

if len(sys.argv) < 3:
    sys.exit(__doc__)
prof, thread = sys.argv[1], sys.argv[2][:15]
rows = int(sys.argv[3]) if len(sys.argv) > 3 else 25
maps = []
for line in open(prof):
    p = line.split()
    a, b = (int(x, 16) for x in p[1].split("-"))
    maps.append((a, b, int(p[3], 16), p[6]))
load = {}
for a, _, off, f in maps:
    load[f] = min(load.get(f, a - off), a - off)
RECORD = struct.Struct("<16sH6x24Q")
samples = []
with open(prof + ".bin", "rb") as f:
    while len(raw := f.read(RECORD.size)) == RECORD.size and raw[0]:
        name, n, *pcs = RECORD.unpack(raw)
        if name.split(b"\0")[0].decode() == thread:
            samples.append(pcs[:n])
if not samples:
    sys.exit(f"no samples of thread {thread!r}")


def where(pc):
    for a, b, _, f in maps:
        if a <= pc < b:
            return f, pc - load[f]
    return None


# Slot 1 is the raw word at the stack pointer, not a frame; return addresses
# point behind their call.
stacks = [[where(pc if i == 0 else pc - 1) for i, pc in enumerate(s) if i != 1] for s in samples]
need = collections.defaultdict(set)
for place in (p for s in stacks for p in s if p):
    need[place[0]].add(place[1])
names = {}
for f, offsets in need.items():
    out = subprocess.run(["addr2line", "-aifCe", f], input="\n".join(map(hex, offsets)), capture_output=True, text=True).stdout.splitlines()
    key, i = None, 0
    while i < len(out):
        if out[i].startswith("0x"):
            key = (f, int(out[i], 16)); names[key] = []; i += 1
        else:
            names[key].append((out[i], out[i + 1].split(" ")[0])); i += 2


def short(name):
    while (cut := re.sub(r"<[^<>]*>", "", name)) != name:
        name = cut
    return name[-60:]


OURS = re.compile(r".*/(?:crates/dot-logger[a-z-]*|mcap-0\.26\.0)/src/")
through, inner = collections.Counter(), collections.Counter()
for s in stacks:
    frames = [x for p in s if p for x in names.get(p, [])]
    ours = [(short(n), OURS.sub("", w)) for n, w in frames if OURS.match(w)]
    through.update({n for n, _ in ours})
    inner[(ours[0][1] if ours else "-", short(frames[0][0]) if frames else "?")] += 1
print(f"{thread}: {len(samples)} samples")
for title, counts in ("through the function", through), ("innermost line <- running", inner):
    print(f"  {title}")
    for k, c in counts.most_common(rows):
        print(f"  {100 * c / len(samples):5.1f} %  {k if isinstance(k, str) else ' <- '.join(k)}")
