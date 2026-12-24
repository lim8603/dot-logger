#!/bin/bash
# nrun.sh <tag> <bin> <rate> <window> <seconds>; SIZE, env knobs pass through
f=/data/build/cost1/out/n-$1.json; flock /tmp/dot-logger-measure.lock /data/build/cost1/bin/$2 --mode net --profile size:${SIZE:-4096} --rate $3 --ack-window $4 --window-mib ${MIB:-8} --seconds $5 >$f 2>/dev/null
python3 - $f "$1" $5 <<'P'
import json,sys
d=json.load(open(sys.argv[1])); s=int(sys.argv[3])
if 'error' in d: print(sys.argv[2],d['error']); sys.exit()
c=d['clients'][0]; n=c['unique_total']; b=c['unique_bytes']; cpu={t['thread'][11:15]:t['cpu_ms'] for t in d['threads_cpu']}
print(f"{sys.argv[2]:26} recv {n/s/1e4:6.2f}만/s {b/s/1e6:6.0f} MB/s gap {c['gap_records']:7} | cores serve {cpu.get('remo',0)/1e3/s:.2f} net {cpu.get('netw',0)/1e3/s:.2f} | per rec us serve {cpu.get('remo',0)*1e3/n:.2f} net {cpu.get('netw',0)*1e3/n:.2f}")
P
