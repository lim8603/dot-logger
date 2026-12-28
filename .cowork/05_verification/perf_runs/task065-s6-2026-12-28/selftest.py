import subprocess, tempfile, pathlib, struct, sys
sys.path.insert(0, "/data/build/t065/s6"); import shape
with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
    subprocess.run(["timeout", "-s", "KILL", "12", "/data/build/t065/s6/bin/soak-head", "run", d, "60", "5", "64"], capture_output=True)
    files = sorted(pathlib.Path(d).rglob("*.mcap")); b = files[-1].read_bytes(); a = next(pathlib.Path(d).rglob("*.active")).read_bytes()
    chunks = []; p = 8
    while p < len(b) - 8:
        n = struct.unpack_from("<Q", b, p + 1)[0]
        if b[p] == 6: chunks.append((p, n))
        p += 9 + n
    flip = lambda x, i: x[:i] + bytes([x[i] ^ 1]) + x[i + 1:]
    c = chunks[0]; mid = c[0] + 9 + c[1] // 2
    print("intact closed", shape.closed(b), "intact active", shape.active(a))
    print("flipped chunk byte", shape.closed(flip(b, mid)), "| cut tail", shape.closed(b[:-20]), "| flipped summary", shape.closed(flip(b, len(b) - 45)))
    print("active-style: middle chunk flipped", shape.active(flip(b, mid)), "| cut inside a chunk", shape.active(b[:mid]))
