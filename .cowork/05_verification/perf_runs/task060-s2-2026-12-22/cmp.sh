#!/bin/bash
# cmp.sh <tag> <rate> <binary...>: 4 KiB net runs, one after another
g=$1; r=$2; shift 2
for b in "$@"; do flock /tmp/dot-logger-measure.lock /data/build/s1cmp/$b --mode net --profile size:4096 --rate $r --seconds 20 >/data/build/s1cmp/out/$g-$b.json 2>/data/build/s1cmp/out/$g-$b.err; done
python3 - $g "$@" <<'P'
import json,sys
def f(o,n):
    if isinstance(o,dict):
        if o.get('section')==n and o.get('mean_ns'): return o
        for v in o.values():
            r=f(v,n)
            if r: return r
    if isinstance(o,list):
        for v in o:
            r=f(v,n)
            if r: return r
for b in sys.argv[2:]:
    d=json.load(open(f'/data/build/s1cmp/out/{sys.argv[1]}-{b}.json')); g=d['clients'][0]; h=f(d,'ServerWindowHold')
    print(f"{sys.argv[1]} {b:8} gap {g['gap_events']:5} {g['gap_records']:6} hold mean {h['mean_ns']/1e3:5.0f} max {h['max_ns']/1e3:6.0f} us  refused {d['rt']['refused']}",[t['cpu_ms'] for t in d['threads_cpu'] if 'remo' in t['thread']])
P
