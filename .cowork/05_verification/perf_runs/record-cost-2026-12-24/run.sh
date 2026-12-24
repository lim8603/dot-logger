#!/bin/bash
# run.sh <tag> <rate> <seconds> <bin...>: file mode, 256 B, tmpfs; PROF=1 adds sampling
g=$1; r=$2; s=$3; shift 3; O=/data/build/cost1/out
for b in "$@"; do f=$O/$g-$b; D=$(mktemp -d /dev/shm/cost1.XXXX)
[ -n "$PROF" ] && P="env LD_PRELOAD=/data/build/cost1/prof.so PROF_OUT=$f.prof" || P=
flock /tmp/dot-logger-measure.lock $P /data/build/cost1/bin/$b --mode file --profile size:${SIZE:-256} --rate $r --seconds $s --dir $D ${EXTRA} >$f.json 2>$f.err || tail -2 $f.err
rm -rf "$D"; python3 /data/build/cost1/sum.py $f.json "$g $b"; done
