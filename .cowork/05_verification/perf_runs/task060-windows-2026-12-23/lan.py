"""lan.py tcp|logger <rounds> <out.jsonl> [seconds] [path]   (run on the Windows host, from the repository root)

tcp:    tcp_lan.rs over every path, reply latency of plain TCP.
logger: the harness with lan-harness.patch over TLS, server on the Linux host or on Windows loopback.
Holds the Linux host's measurement lock for the whole run. Every run is tried again
(once) when this host was busy; both are kept.
"""

import ctypes
import json
import os
import pathlib
import subprocess
import sys
import time
from ctypes import wintypes

SSH = ["ssh", "-o", "BatchMode=yes", os.environ["DL_SSH"]]  # ssh name of the Linux host
LINUX = os.environ["DL_LINUX_IP"]
FAR = "/data/build/task060-lan"
AB = pathlib.Path("target/ab").resolve()
HERE = pathlib.Path(__file__).resolve().parent
TCP, LAN = str(AB / "tcp_lan.exe"), str(AB / "lan.exe")
BUILDERS = ("rustc.exe", "cargo.exe", "link.exe", "clippy-driver.exe")
KERNEL = ctypes.WinDLL("kernel32")


def busy_s():
    t = [wintypes.FILETIME() for _ in range(3)]
    KERNEL.GetSystemTimes(*map(ctypes.byref, t))
    s = [((x.dwHighDateTime << 32) | x.dwLowDateTime) / 1e7 for x in t]
    return s[1] + s[2] - s[0]


def wait_quiet():
    end = time.monotonic() + 900
    while time.monotonic() < end:
        out = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout.lower()
        if not any(f'"{b}"' in out for b in BUILDERS):
            return
        time.sleep(5)
    sys.exit("this host never went quiet")


def json_line(text):
    return next((json.loads(x) for x in text.splitlines() if x.startswith("{")), None)


def pair(listener, dialer, limit):
    """Start the listening side, then the dialing side; returns both outputs."""
    a = subprocess.Popen(listener, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    a.stderr.readline()  # "listening"
    b = subprocess.run(dialer, capture_output=True, text=True, timeout=limit)
    out, err = a.communicate(timeout=limit)
    if a.returncode or b.returncode:
        sys.exit(f"failed: {err[-400:]} {b.stderr[-400:]}")
    return json_line(out), json_line(b.stdout)


def tcp(path, rate, secs=6):
    far, limit = f"{FAR}/tcp_lan", secs + 30
    r, s = str(rate), str(secs)
    if path == "windows loopback":
        x, y = pair([TCP, "send-listen", "127.0.0.1:45871", r, s], [TCP, "reply-connect", "127.0.0.1:45871"], limit)
    elif path == "linux loopback":
        x, y = pair([*SSH, f"{far} send-listen 127.0.0.1:45871 {r} {s}"], [*SSH, f"{far} reply-connect 127.0.0.1:45871"], limit)
    elif path == "linux sends to windows":
        x, y = pair([*SSH, f"{far} send-listen 0.0.0.0:45871 {r} {s}"], [TCP, "reply-connect", f"{LINUX}:45871"], limit)
    else:
        y, x = pair([*SSH, f"{far} reply-listen 0.0.0.0:45871"], [TCP, "send-connect", f"{LINUX}:45871", r, s], limit)
    row = {"path": path, "rate": rate, "send": x, "reply": y}
    a, g = x["answer_ms"], y["read_gap_ms"]
    print(f"{path:24} {rate:6} answers {a['n']}/{x['answers_expected']} pauses>5ms {x['pauses_over_5ms']:3} answer p50 {a['p50']} p99 {a['p99']} p99.9 {a['p999']} max {a['max']} at ms {x.get('pause_end_ms')} | read gaps >5ms {g['over_5ms']} max {g['max']} | behind {x['sender_behind_max_ms']}", end="", flush=True)
    return row


def logger(path, rate, secs=10):
    args = ["--mode", "net", "--profile", "size:4096", "--rate", str(rate), "--seconds", str(secs), "--ack-window", "256", "--window-mib", "2"]
    limit = secs + 60
    if path == "windows loopback":
        env = {**os.environ, "DL_LAN": str(AB / "lan-id")}
        out = subprocess.run([LAN, *args], capture_output=True, text=True, env=env, timeout=limit).stdout
    elif path == "linux loopback":
        out = subprocess.run([*SSH, f"DL_LAN={FAR}/id {FAR}/target/release/dot-logger-throughput {' '.join(args)}"], capture_output=True, text=True, timeout=limit).stdout
    else:
        cmd = f"DL_LAN={FAR}/id DL_BIND={LINUX}:45871 DL_CLIENT_EXE={FAR}/lan_relay.py {FAR}/target/release/dot-logger-throughput {' '.join(args)}"
        p = subprocess.Popen([*SSH, cmd], stdout=subprocess.PIPE, text=True)
        env = {**os.environ, "DL_LAN": str(AB / "lan-id")}
        subprocess.run([sys.executable, str(HERE / "lan_relay.py"), "connect", LINUX, LAN], env=env, timeout=limit)
        out = p.communicate(timeout=limit)[0]
    d = json.loads(out[out.index("{"):])
    if "error" in d:
        sys.exit(f"{path} {rate}: {d['error']}")
    c, rt = d["clients"][0], d["rt"]
    first = min((s for s in d["queues"]["samples"] if not s["stale"]), key=lambda s: abs(s["t"] - 1))["gap"]
    ack = {s["section"]: s for s in c["profiling"]["sections"]}["ClientAckRpc"]
    row = {"path": path, "rate": rate, "seconds": secs, "accepted": rt["accepted"], "refused": rt["refused"], "gap_records": c["gap_records"], "gap_events": c["gap_events"],
           "first_second": first, "later": c["gap_records"] - first, "late_max_ms": rt["by_class"][0]["late_max_ms"], "ack_rpc_max_ms": ack["max_ns"] / 1e6,
           "ack_rpc_mean_ms": ack["mean_ns"] / 1e6, "gap_by_second": [s["gap"] for s in d["queues"]["samples"]], "hole_ranges": c["seq"][0]["hole_ranges"],
           "other_losses": {a: b for a, b in d["network"]["losses"].items() if b and a != "gap"}, "unique": c["unique_total"], "end": c["end"]}
    print(f"{path:24} {rate:6} first {first} later {row['later']} events {row['gap_events']} refused {row['refused']} got {row['unique']}/{row['accepted']} ack rpc mean {row['ack_rpc_mean_ms']:.2f} max {row['ack_rpc_max_ms']:.1f} {row['other_losses']}", end="", flush=True)
    return row


def main():
    kind, rounds, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    one = {"tcp": tcp, "logger": logger}[kind]
    paths = ["windows loopback", "linux sends to windows"] + (["windows sends to linux", "linux loopback"] if kind == "tcp" else ["linux loopback"])
    secs = {"secs": int(sys.argv[4])} if len(sys.argv) > 4 else {}
    paths = sys.argv[5:] or paths
    rates = [10_000, 20_000]
    lock = subprocess.Popen([*SSH, "flock /tmp/dot-logger-measure.lock sh -c 'echo locked; cat'"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        print(lock.stdout.readline().strip(), time.strftime("%H:%M:%S"), flush=True)
        with open(out, "a", encoding="utf-8", newline="\n") as f:
            for k in range(1, rounds + 1):
                for rate in rates:
                    for path in paths:
                        for attempt in (1, 2):
                            wait_quiet()
                            b, t = busy_s(), time.monotonic()
                            row = one(path, rate, **secs)
                            cores = (busy_s() - b) / (time.monotonic() - t)
                            row |= {"round": k, "attempt": attempt, "windows_cores": round(cores, 2), "host_busy": cores > 6}
                            f.write(json.dumps(row) + "\n")
                            f.flush()
                            print(f" | windows cores {cores:.1f}", flush=True)
                            if not row["host_busy"]:
                                break
    finally:
        lock.stdin.close()
        lock.wait(10)
        print("unlocked", time.strftime("%H:%M:%S"))


main()
