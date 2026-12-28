"""check.py DIR: walk every MCAP file, verify chunk, data-section and summary CRCs, count records."""
import struct, sys, zlib, pathlib
total = chunks = files = 0
for f in sorted(pathlib.Path(sys.argv[1]).rglob("*")):
    if not f.is_file(): continue
    b = f.read_bytes()
    if b[:5] != b"\x89MCAP": continue
    assert b[-8:] == b[:8], f"{f}: not finished"
    files += 1; p = 8; footer = None
    while p < len(b) - 8:
        op, n = b[p], struct.unpack_from("<Q", b, p + 1)[0]; body = b[p + 9:p + 9 + n]
        if op == 6:  # chunk
            size, crc = struct.unpack_from("<QI", body, 16); k = struct.unpack_from("<I", body, 28)[0]
            clen = struct.unpack_from("<Q", body, 32 + k)[0]; data = body[40 + k:40 + k + clen]
            assert len(data) == size and zlib.crc32(data) == crc, f"{f}: chunk crc at {p}"
            chunks += 1; q = 0
            while q < len(data):
                o, m = data[q], struct.unpack_from("<Q", data, q + 1)[0]; total += o == 5; q += 9 + m
        if op == 15:  # data end
            crc = struct.unpack_from("<I", body)[0]; assert zlib.crc32(b[:p]) == crc, f"{f}: data crc"
        if op == 2: footer = (p, *struct.unpack_from("<QQI", body))
        p += 9 + n
    at, start, _, crc = footer
    assert zlib.crc32(b[start:at + 25]) == crc, f"{f}: summary crc"
print(f"files {files} chunks {chunks} messages {total} OK")
