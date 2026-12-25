#!/usr/bin/env python3
"""crash.py ROOT HARNESS CLI : kill the throughput harness with SIGKILL, recover its `.active` files
with the CLI and check that the record sequences continue over all files. Three runs with fsync
delayed (slow.c), three without; then one byte of the first unfinished file is damaged."""
import json, os, pathlib, re, shutil, struct, subprocess, sys, tempfile, time
ROOT, HARNESS, CLI = sys.argv[1:]; HERE = pathlib.Path(__file__).resolve().parent
def records(b, p, end):
    while p + 9 <= end:
        n = struct.unpack_from("<Q", b, p + 1)[0]
        if p + 9 + n > end: return
        yield b[p], p + 9, n; p += 9 + n
def sequences(b, p, end):  # user messages (channel 1) of an uncompressed file
    for op, q, n in records(b, p, end):
        if op == 5 and struct.unpack_from("<H", b, q)[0] == 1: yield struct.unpack_from("<I", b, q + 2)[0]
        elif op == 6:
            s = q + 32 + struct.unpack_from("<I", b, q + 28)[0]; yield from sequences(b, s + 8, s + 8 + struct.unpack_from("<Q", b, s)[0])
        elif op == 15: return
def recover(files, d, name):
    session = re.search(rb"session_id \0\0\0([0-9a-f]{32})", files[0].read_bytes()[:4000])[1].decode()
    m = {"schema_version": 2, "session": session, "producers": 1, "external_bytes": 1 << 31,
         "channels": [{"id": 1, "schema": "54485200000000000000000000000001", "version": 1, "topic": "tp/rec", "encoding": "thr-small"}],
         "sources": [{"path": str(f), "sequence": int(f.stem), "revision": 1} for f in files],
         "limits": {"max_segments": 8, "max_loss_reports": 10000, "max_records": 200000, "max_record_bytes": 1 << 20, "max_source_bytes": 1 << 26, "max_payload_bytes": 65536,
                    "max_metadata_bytes": 65536, "page_records": 1000, "page_bytes": 262144, "inline_bytes": 4096, "blob_read_bytes": 262144, "read_bytes": 1 << 28}}
    (d / "m.json").write_text(json.dumps(m)); out = d / name
    r = subprocess.run([CLI, "recover", "--manifest", d / "m.json", "--output", out, "--json"], capture_output=True, text=True)
    rows = [json.loads(l) for l in r.stdout.splitlines()]
    made = sorted(out.glob("*.mcap"), key=lambda f: int(f.stem)) if out.is_dir() else [out]
    return r.returncode, [{k: x["data"][k] for k in ("sequence", "records", "stop")} for x in rows if x["kind"] == "recovery"], made
with tempfile.TemporaryDirectory(prefix="crash.", dir=ROOT) as t:
    t = pathlib.Path(t); subprocess.run(["gcc", "-shared", "-fPIC", "-o", t / "slow.so", HERE / "slow.c", "-ldl"], check=True)
    for run in range(6):
        slow = run < 3; d = t / str(run); d.mkdir(); env = os.environ | ({"LD_PRELOAD": str(t / "slow.so")} if slow else {})
        p = subprocess.Popen([HARNESS, "--mode", "file", "--profile", "size:256", "--rate", "500000", "--seconds", "20", "--dir", d], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(3.1 + run % 3 / 10 if slow else 1.5 + run % 3 / 10); p.kill(); p.wait()
        key = lambda f: int(f.stem); closed = sorted(d.rglob("*.mcap"), key=key); active = sorted(d.rglob("*.active"), key=key)
        code, rows, made = recover(active, d, "recovered")
        s = [n for f in closed + made for n in sequences(f.read_bytes(), 8, f.stat().st_size)]
        print(json.dumps({"fsync_delayed": slow, "closed": len(closed), "active": len(active), "recover_exit": code, "rows": rows, "records": len(s), "gaps": sum(b != a + 1 for a, b in zip(s, s[1:]))}), flush=True)
        if run == 2 and len(active) > 1:
            with open(active[0], "r+b") as f: f.seek(3_000_000); b = f.read(1); f.seek(3_000_000); f.write(bytes([b[0] ^ 255]))
            for name, files in (("damaged", active), ("without_the_damaged", active[1:])):
                code, rows, _ = recover(files, d, name); print(json.dumps({"case": name, "recover_exit": code, "rows": rows}), flush=True)
        shutil.rmtree(d)
