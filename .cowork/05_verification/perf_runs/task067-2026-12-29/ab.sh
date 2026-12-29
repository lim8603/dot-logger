#!/bin/bash
# ab.sh SETS ROUNDS: base and prototype in turn over the generated files, from memory and from the SSD with a cold page cache
W=/data/build/t067; M=/dev/shm/t067; S=/data/db/t067; trap 'rm -rf $S' EXIT; mkdir -p $S; cp -r $M/* $S/; sync
for i in $(seq $2); do for d in $1; do IFS=: read n p c <<<"$d"; for v in base back; do
 $W/t-$v/release/q $M/$n $p $c | sed "s/^/$n $v mem /"; EVICT=1 $W/t-$v/release/q $S/$n $p $c | sed "s/^/$n $v ssd /"; done; done; done
