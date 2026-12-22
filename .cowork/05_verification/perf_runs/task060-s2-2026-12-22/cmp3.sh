#!/bin/bash
# cmp3.sh <tag> <rate> <window> <mib> <binary...>
g=$1; r=$2; w=$3; m=$4; shift 4
for b in "$@"; do flock /tmp/dot-logger-measure.lock /data/build/s1cmp/$b --mode net --profile size:4096 --rate $r --seconds 20 --ack-window $w --window-mib $m >/data/build/s1cmp/out/$g-$b.json 2>/data/build/s1cmp/out/$g-$b.err
python3 - $g $b <<'P'
import json,sys
d=json.load(open(f'/data/build/s1cmp/out/{sys.argv[1]}-{sys.argv[2]}.json')); g=d['clients'][0]; p=0; o=[]
for s in d['queues']['samples']:
    if s['gap']!=p: o.append((round(s['t']),s['gap']-p)); p=s['gap']
print(sys.argv[1],sys.argv[2],'gap',g['gap_events'],g['gap_records'],'by second',o[:8])
P
done
