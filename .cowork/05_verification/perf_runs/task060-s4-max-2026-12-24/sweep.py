#!/usr/bin/env python3
"""Highest lossless rate of 64 KiB records, file and network, final S4 code.

Search with 20 s runs (long enough to reach the 2 GiB ring limit), then
confirm with 60 s runs from the best one down. Stops before the device has
taken CAP bytes, counting every byte written to it by anyone.
usage: sweep.py <out dir> [--check]
"""
import json, subprocess, sys, time, os, fcntl
BIN = '/data/build/s4meas/target/release/dot-logger-throughput'
CAP, SIZE, DIR = 50e9, 65536, '/data/db'
out = sys.argv[1]; os.makedirs(out, exist_ok=True)
src = subprocess.run(['findmnt', '-no', 'SOURCE', '-T', DIR], capture_output=True, text=True, check=True).stdout.strip()
dev = src.removeprefix('/dev/').rsplit('p', 1)[0]
assert src != subprocess.run(['findmnt', '-no', 'SOURCE', '-T', '/'], capture_output=True, text=True).stdout.strip(), 'refusing the root disk'
written = lambda: next(int(l.split()[9]) * 512 for l in open('/proc/diskstats') if l.split()[2] == dev)
start = written()
used = lambda: written() - start
def log(m):
    line = f'{time.strftime("%H:%M:%S")} {m}'
    print(line, flush=True); open(f'{out}/progress.txt', 'a').write(line + '\n')
def quiet():
    # A lossless verdict needs an idle start; load decays over a minute.
    for _ in range(60):
        if float(open('/proc/loadavg').read().split()[0]) < 1.0: return
        time.sleep(5)
    log(f'load still {open("/proc/loadavg").read().split()[0]}, starting anyway')
def run(rate, secs, kind):
    need = rate * secs * SIZE * 1.02
    if used() + need > CAP:
        log(f'skip {kind} {rate}/s {secs}s: {used()/1e9:.1f} GB used, needs {need/1e9:.1f}, cap {CAP/1e9:.0f}'); return None
    quiet(); before = used()
    p = subprocess.run([BIN, '--mode', 'file-net', '--profile', f'size:{SIZE}', '--rate', str(rate), '--seconds', str(secs), '--dir', DIR, '--shutdown-s', '30'], capture_output=True, text=True, timeout=secs + 90)
    if p.returncode or not p.stdout.strip():
        log(f'{kind} {rate}/s could not run: exit {p.returncode} {p.stderr[-300:]}'); sys.exit(2)
    d = json.loads(p.stdout); open(f'{out}/runs.jsonl', 'a').write(p.stdout.strip() + '\n')
    c = d['clients'][0]
    log(f'{kind} {rate}/s {secs}s lossless={d["lossless"]} refused={d["rt"]["refused"]} gap={c["gap_records"]} max_seq={d.get("verdict_state")} wrote={(used()-before)/1e9:.1f} GB total={used()/1e9:.1f}')
    return d['lossless']
if '--check' in sys.argv:
    print('ok', dev, open('/proc/loadavg').read().strip()); sys.exit()
with open('/tmp/dot-logger-measure.lock', 'w') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    log(f'start on {src}')
    ok, bad, rate = 1525, None, 3050
    while True:
        r = run(rate, 20, 'search')
        if r is None: break
        if r: ok = rate
        else: bad = rate
        if bad and bad - ok <= max(100, ok * 0.06): break
        rate = (ok + bad) // 2 if bad else int(ok * 1.5)
    log(f'search: lossless {ok}, first loss {bad}')
    rate = ok
    while (r := run(rate, 60, 'confirm')) is False and rate > 1525:
        rate = max(1525, int(rate * 0.92))
    log(f'result: {rate}/s 60s confirmed={r} used={used()/1e9:.1f} GB')
