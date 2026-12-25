#!/bin/bash
# mk.sh <git ref> <out binary>: build the throughput harness of a commit with
# the `profiling` counters compiled out (they cost time per record).
# CARGO_TARGET_DIR picks the build directory.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
tree=$(mktemp -d); trap 'rm -rf "$tree"' EXIT
git -C "$repo" archive "$1" | tar -x -C "$tree"
python3 - "$tree/crates/dot-logger/src/profiling.rs" <<'P'
import sys
t = open(sys.argv[1]).read()
a = t.index("/// A running section;"); b = t.rindex("#[cfg", 0, t.index("static EPOCH"))
open(sys.argv[1], "w").write(t[:a] + t[a:b].replace('feature = "profiling"', "any()") + t[b:])
P
cd "$tree/tests/throughput"
export CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="-C force-frame-pointers=yes" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$tree/target}"
cargo build --release --locked
cp "$CARGO_TARGET_DIR/release/dot-logger-throughput" "$2"
