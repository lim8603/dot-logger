#!/usr/bin/env bash
# lock-ab.sh: develop (lk0) and the one-lock prototype (lk1) in turn, network
# only, no log files. Order flips every round so neither always runs first.
# Three loads, 10 s each: where 128 records lose, where 256 rarely lose, and
# 64 B near its limit. One JSON per run; ab-summary.py reads them all.
set -u
S=/data/build/s1cmp; O=$S/lock-out; mkdir -p $O; N=${1:-8}
exec 9>/tmp/dot-logger-measure.lock; flock 9
for k in $(seq $N); do
  for load in "4k128 4096 73500 128" "4k256 4096 73500 256" "64b128 64 125000 128"; do
    read -r tag size rate win <<< "$load"
    if [ $((k % 2)) = 1 ]; then order="lk0 lk1"; else order="lk1 lk0"; fi
    for v in $order; do
      $S/$v --mode net --profile size:$size --rate $rate --seconds 10 --ack-window $win > $O/$tag-$k-$v.json 2> $O/$tag-$k-$v.err || echo "FAILED $tag $k $v"
    done
  done
  echo "$(date '+%T') round $k done"
done
