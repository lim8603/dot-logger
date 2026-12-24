#!/bin/bash
# mk.sh <name>: snapshot the product tree, switch the profiling counters off, build bin/<name>
set -e; cd /data/build/cost1; rm -rf wip; mkdir wip; (cd ~/src/dot-logger; tar -c --exclude=./target --exclude=./.git --exclude=./.cowork .) | tar -x -C wip
sed -i '312,384s/feature = "profiling"/any()/g' wip/crates/dot-logger/src/profiling.rs
cd wip/tests/throughput; CARGO_TARGET_DIR=/data/build/cost1/target-wip CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="-C force-frame-pointers=yes" flock -s /tmp/dot-logger-measure.lock cargo build --release --offline 2>&1 | grep -E "^error|Finished" -A6
cp /data/build/cost1/target-wip/release/dot-logger-throughput /data/build/cost1/bin/$1
