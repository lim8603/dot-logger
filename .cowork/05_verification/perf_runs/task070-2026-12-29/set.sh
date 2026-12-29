#!/bin/bash
# set.sh OUT : one set. raw 5 s, pace 2 s, full 2 s; off and on in turn, three rounds, order swapped each round
exec 9>>/tmp/dot-logger-measure.lock; flock -n 9 || { echo "lock busy"; exit 1; }
P=/data/build/b3/p070/target/release/p070; out=$1; { date '+%F %T'; uptime; } | tee "$out"
for r in 1 2 3; do for m in "raw 1000 64 5" "pace 1000 100000 2" "full 100 65536 2"; do set -- $m
 o="off on"; [ $r = 2 ] && o="on off"
 for x in $o; do sync -f /data/db; sleep 0.3; $P /data/db $1 $x $2 $3 $4 | tee -a "$out"; done; done; done; uptime | tee -a "$out"
