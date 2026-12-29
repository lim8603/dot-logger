#!/bin/bash
# ab.sh ROUNDS NAME:PRODUCERS:CHANNELS...: base and now in turn, from memory and from the SSD with a cold page cache; rnd by the wall clock
W=/data/build/t067; M=/dev/shm/t067; S=/data/db/t067; trap 'rm -rf $S' EXIT; mkdir -p $S; cp -r $M/* $S/; sync; r=$1; shift
exec 9>>/tmp/dot-logger-measure.lock; flock -n 9 || exit 1
for i in $(seq $r); do for d in "$@"; do IFS=: read n p c <<<"$d"; [ $n = rnd ] && export REAL=1 || unset REAL; [ $((i % 2)) = 1 ] && V="base now" || V="now base"; for v in $V; do
 l=$([ $v = base ] && echo base || echo proto); $W/t-$v/release/q $M/$n $p $c | sed "s/^/$n $l mem /"; EVICT=1 $W/t-$v/release/q $S/$n $p $c | sed "s/^/$n $l ssd /"; done; done; done
