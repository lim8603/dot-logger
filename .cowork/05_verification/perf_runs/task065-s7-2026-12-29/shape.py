"""Structure and checksums of MCAP files, written apart from the product's reader.
A finished file must be whole. A file still being written may only end early: every complete chunk in it must check."""
import struct, zlib, pathlib
MAGIC = b"\x89MCAP0\r\n"
def chunk_ok(body):
    if len(body) < 40: return False
    size, crc = struct.unpack_from("<QI", body, 16); k = struct.unpack_from("<I", body, 28)[0]
    n = struct.unpack_from("<Q", body, 32 + k)[0]; data = body[40 + k:40 + k + n]
    return len(data) == size and zlib.crc32(data) == crc
def closed(b):
    """None, or what is wrong."""
    if b[:8] != MAGIC or b[-8:] != MAGIC: return "magic"
    p, footer, data_end = 8, None, False
    while p < len(b) - 8:
        op, n = b[p], struct.unpack_from("<Q", b, p + 1)[0]
        if p + 9 + n > len(b) - 8: return "frame past end"
        body = b[p + 9:p + 9 + n]
        if op == 6 and not chunk_ok(body): return f"chunk at {p}"
        if op == 15:
            data_end = True
            if zlib.crc32(b[:p]) != struct.unpack_from("<I", body)[0]: return "data crc"
        if op == 2: footer = (p, *struct.unpack_from("<QQI", body))
        p += 9 + n
    if not data_end or footer is None: return "no data end or footer"
    at, start, _, crc = footer
    return None if zlib.crc32(b[start:at + 25]) == crc else "summary crc"
def active(b):
    """(what is wrong or None, whether it ends inside a frame or chunk)"""
    if len(b) < 8: return (None if MAGIC.startswith(b) else "magic"), True
    if b[:8] != MAGIC: return "magic", False
    p = 8
    while p < len(b):
        if p + 9 > len(b): return None, True
        op, n = b[p], struct.unpack_from("<Q", b, p + 1)[0]
        if not 1 <= op <= 15: return (None, True) if b[p:p + 8] == MAGIC else (f"opcode {op} at {p}", False)
        if p + 9 + n > len(b): return None, True
        if op == 6 and not chunk_ok(b[p + 9:p + 9 + n]):
            return (None, True) if p + 9 + n == len(b) else (f"chunk at {p}", False)
        p += 9 + n
    return None, False
def tree(root):
    r = dict(closed=0, active=0, torn=0, bad=[])
    for f in pathlib.Path(root).rglob("*"):
        if f.suffix == ".mcap":
            r["closed"] += 1; e = closed(f.read_bytes())
        elif f.suffix == ".active":
            r["active"] += 1; e, torn = active(f.read_bytes()); r["torn"] += torn
        else: continue
        if e: r["bad"].append(f"{f.name}: {e}")
    return r
