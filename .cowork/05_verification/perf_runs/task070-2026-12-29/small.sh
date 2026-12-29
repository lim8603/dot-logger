#!/bin/bash
# small.sh OUT : 256 B records, the paced runs first, then the saturating ones; on and off in turn
exec 9>>/tmp/dot-logger-measure.lock; flock -n 9 || { echo "lock busy"; exit 1; }
P=/data/build/b3/p070/target/release/p070; out=$1; date '+%F %T' | tee "$out"
for m in "pace 1000 100000 3" "full 100 65536 2"; do set -- $m
 for x in on off off on on off; do sync -f /data/db; sleep 0.3; $P /data/db $1 $x $2 $3 $4 | tee -a "$out"; done; done
