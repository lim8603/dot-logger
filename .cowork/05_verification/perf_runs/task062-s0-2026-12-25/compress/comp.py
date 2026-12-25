#!/usr/bin/env python3
"""comp.py FILE.mcap OUTDIR: the file's chunk bodies as written, and with the 256 B filler payloads replaced by imitated 8-axis samples."""
import math, random, struct, sys
b = open(sys.argv[1], "rb").read(); out = sys.argv[2]
random.seed(1)
def sample(i, noisy):
    t = i / 1000; v = []
    for a in range(8):                         # position (encoder step), velocity, torque, command: 32 f64 = 256 B
        w, p = 0.7 + 0.13 * a, 0.4 * a
        q = 1.2 * math.sin(w * t + p); step = 2 * math.pi / (1 << 20)
        cmd = q + 1e-4 * math.sin(3 * t)
        pos = round(q / step) * step
        vel = 1.2 * w * math.cos(w * t + p) + (random.gauss(0, 1e-3) if noisy else 0)
        tq = 30 * math.sin(w * t + p) + (random.gauss(0, 0.05) if noisy else 0)
        if not noisy: vel, tq = round(vel, 4), round(tq, 3)
        v += [pos, vel, tq, cmd]
    return struct.pack("<32d", *v)
plain, quant, noisy, meta = bytearray(), bytearray(), bytearray(), bytearray()
pos, i, chunks, ops, sizes = 8, 0, [], {}, {}
while pos < len(b) - 8:
    op, n = b[pos], struct.unpack_from("<Q", b, pos + 1)[0]; body = b[pos + 9:pos + 9 + n]; pos += 9 + n
    ops[op] = ops.get(op, 0) + n + 9
    if op != 6: continue
    usize = struct.unpack_from("<Q", body, 16)[0]; clen = struct.unpack_from("<I", body, 28)[0]
    recs = body[32 + clen + 8:]; assert len(recs) == usize, (len(recs), usize); chunks.append(usize)
    p = 0
    while p < len(recs):
        o, m = recs[p], struct.unpack_from("<Q", recs, p + 1)[0]; r = recs[p:p + 9 + m]; p += 9 + m
        plain += r
        if o == 5:
            sizes[m - 22] = sizes.get(m - 22, 0) + 1
            if m - 22 == 256:
                quant += r[:31] + sample(i, False); noisy += r[:31] + sample(i, True); i += 1; continue
            meta += r
        quant += r; noisy += r
for k, d in (("filler", plain), ("quantized", quant), ("noisy", noisy), ("meta-only", meta)): open(f"{out}/{k}", "wb").write(d)
print("chunks", len(chunks), "median bytes", sorted(chunks)[len(chunks) // 2], "message data sizes", sizes, "file", len(b), "chunk bodies", len(plain), "bytes by opcode", ops)
