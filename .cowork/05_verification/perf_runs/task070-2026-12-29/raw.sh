#!/bin/bash
# raw.sh OUT quiet|after : raw runs, off and on in turn. "after": each right behind a saturating run, as in set 1
exec 9>>/tmp/dot-logger-measure.lock; flock -n 9 || { echo "lock busy"; exit 1; }
P=/data/build/b3/p070/target/release/p070; out=$1; dev=nvme2n1; date '+%F %T' | tee "$out"
st(){ awk -v d=$dev '$3==d{print $8, $10, $11, $15, $17, $18}' /proc/diskstats; } # writes, sectors written, ms writing, discards, sectors discarded, ms discarding
for x in ${ORDER:-off on on off off on}; do
 [ $2 = after ] && $P /data/db full on 100 65536 2 >/dev/null
 sync -f /data/db; sleep 0.3; a=($(st)); l=$($P /data/db raw $x 1000 64 5); b=($(st))
 echo "$2 $l | disk: writes=$((b[0]-a[0])) MiB=$(((b[1]-a[1])/2048)) ms_per_write=$(( (b[2]-a[2])/(b[0]-a[0]+1) )) discards=$((b[3]-a[3])) discMiB=$(((b[4]-a[4])/2048)) disc_ms=$((b[5]-a[5]))" | tee -a "$out"; done
