#!/bin/bash
# ab.sh <tag> <rate> <window> <mib> <seconds> <rounds> <"ENV=.. bin"...>: variants in turn, gaps split by record number at 1 s
g=$1; r=$2; w=$3; m=$4; s=$5; n=$6; shift 6; O=/data/build/s1cmp/out
for k in $(seq $n); do j=0; for v in "$@"; do j=$((j+1)); f=$O/$g-$k-$j
TIMEFORMAT='%U %S'; { time flock /tmp/dot-logger-measure.lock env ${v% *} /data/build/s1cmp/${v##* } --mode net --profile size:4096 --rate $r --seconds $s --ack-window $w --window-mib $m $EXTRA >$f.json 2>$f.err || tail -2 $f.err; } 2>$f.cpu
python3 - $f "$g" "$v" $r <<'P'
import json,sys
d=json.load(open(sys.argv[1]+'.json')); c=d['clients'][0]; r=float(sys.argv[4]); H=c['seq'][0]['hole_ranges']
e=[(a/r,b-a+1) for a,b in H]; st=[]
for t,n in e:
    if st and t-st[-1][0]-st[-1][2]<.02: st[-1][1]+=n; st[-1][2]=t-st[-1][0]
    else: st.append([t,n,0])
E=[x for x in st if x[0]<1]; L=[x for x in st if x[0]>=1]
print(f"{sys.argv[2]} cpu {sum(map(float,open(sys.argv[1]+'.cpu').read().split()[-2:])):.1f} s {sys.argv[3]:22} <1s {sum(x[1] for x in E):5} in {len(E):3} | later {sum(x[1] for x in L):5} in {len(L):3} | early {[(round(x[0]*1e3),x[1]) for x in E][:5]} | big late {sorted([(x[1],round(x[0],2)) for x in L],reverse=True)[:4]} refused {d['rt']['refused']}\n      {c.get('stall','')}",flush=True)
P
done; done
