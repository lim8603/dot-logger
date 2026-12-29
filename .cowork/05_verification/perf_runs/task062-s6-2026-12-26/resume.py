#!/usr/bin/env python3
"""resume.py OUT: the one cell s6.py stopped for its SSD budget (file-net 64 KiB), from the next step of
the same rule: 60 s runs, 5 % down after a loss, the remaining five tries. At most 32 GB more."""
import fcntl, importlib.util, json, os, pathlib, sys, threading, time
sp = importlib.util.spec_from_file_location("s6", "/data/build/s6/s6.py"); m = importlib.util.module_from_spec(sp); sp.loader.exec_module(m)
if set(open(m.group() + "/cgroup.procs").read().split()) - {str(os.getpid())}: raise SystemExit("shared control group")
lock = open("/tmp/dot-logger-measure.lock", "a"); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
m.stage = "B resumed"; threading.Thread(target=m.watch, daemon=True).start(); m.say("stage B resumed: file-net size:65536, Human: do not stop for a little more SSD")
first = m.written(); best = 1935 * 1.15 * 1.15 * 0.95; result = None; state = "none"
for _ in range(5):
    m.rest()
    if m.written() - first + best * 65657 * 60 * 1.05 > 32e9: state = "not measured, SSD budget"; break
    rate = int(best); r = m.harness("--mode", "file-net", "--profile", "size:65536", "--rate", rate, "--seconds", 60, "--dir", m.SSD)
    if r["verdict_state"] == "unevaluated": raise SystemExit("not judged")
    k = r["clients"][0]; ok = r["lossless"]
    m.add("lossless.jsonl", {"at": time.strftime("%FT%T%z"), "mode": "file-net", "profile": "size:65536", "window": 128, "rate": rate, "seconds": 60, "step": "confirm 1/1 resumed", "lossless": ok, "failed": r["failed"], "gap": k["gap_records"], "refused": r["rt"]["refused"], "accepted": r["rt"]["accepted"], "cpu_ms": {t["thread"]: t["cpu_ms"] for t in r["threads_cpu"]}})
    m.say(f"  file-net size:65536 128 {rate} 60s confirm 1/1 resumed " + ("ok" if ok else f"LOSS gap {k['gap_records']} refused {r['rt']['refused']}"))
    if ok: result, state = rate, "ok"; break
    best *= 0.95
m.add("lossless-result.jsonl", {"mode": "file-net", "profile": "size:65536", "window": 128, "passes": 1, "rate": result, "state": state + " (resumed)"})
m.say(f"== file-net size:65536 window 128: {result} {state}; {(m.written() - first) / 1e9:.1f} GB more")
