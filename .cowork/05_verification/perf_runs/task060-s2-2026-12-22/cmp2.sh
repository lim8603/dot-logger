#!/bin/bash
# cmp2.sh <tag> <size> <rate> <binary...>
g=$1; z=$2; r=$3; shift 3
for b in "$@"; do flock /tmp/dot-logger-measure.lock /data/build/s1cmp/$b --mode net --profile size:$z --rate $r --seconds 20 >/data/build/s1cmp/out/$g-$b.json 2>/data/build/s1cmp/out/$g-$b.err
python3 - $g $b <<'P'
import json,sys
d=json.load(open(f'/data/build/s1cmp/out/{sys.argv[1]}-{sys.argv[2]}.json')); g=d['clients'][0]; p=0; o=[]
for s in d['queues']['samples']:
    if s['gap']!=p: o.append((round(s['t']),s['gap']-p)); p=s['gap']
print(sys.argv[1],sys.argv[2],'gap',g['gap_events'],g['gap_records'],'first second',sum(n for t,n in o if t<=1),'later',sum(n for t,n in o if t>1),'refused',d['rt']['refused'],[t['cpu_ms'] for t in d['threads_cpu'] if 'remo' in t['thread']])
P
done
