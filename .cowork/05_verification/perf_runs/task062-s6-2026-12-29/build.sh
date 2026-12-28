#!/bin/bash
# build.sh COMMIT: the harness without the profiling counters, gen and q, from the committed sources, into /data/build/s6b/bin.
# The loggers of stage A are those of task066-2026-12-29 (sha.txt there).
set -e; W=/data/build/s6b; R=/home/lim8603/src/dot-logger; S=$(cd "$(dirname "$0")" && pwd); O=$S/../task062-s6-2026-12-26
C=$(git -C $R rev-parse --short=8 "$1"); mkdir -p $W/bin $W/src $W/q/src/bin; git -C $R archive $C | tar -x -C $W/src; echo $C >$W/code.txt
sed -i 's/, "profiling"\]/]/' $W/src/tests/throughput/Cargo.toml
sed "s#@#$W/src#" $O/Cargo.toml.in >$W/q/Cargo.toml; cp $O/gen.rs $O/q.rs $W/q/src/bin/; cp $W/src/Cargo.lock $W/q/
(cd $W/src && CARGO_TARGET_DIR=$W/t-h cargo +1.96.0 build --release --offline -p dot-logger-throughput) >$W/h.log 2>&1 &
H=$!; (cd $W/q && CARGO_TARGET_DIR=$W/t-q cargo +1.96.0 build --release --offline) >$W/q.log 2>&1; wait $H
cp $W/t-h/release/dot-logger-throughput $W/bin/hoff; cp $W/t-q/release/gen $W/t-q/release/q $W/bin/; cp $S/s6.py $S/run.py $W/; sha256sum $W/bin/*
