#!/bin/bash
# chk.sh TREE OUT: CI contracts, integration-surface, audit and raw-memory steps, in lanes with their own target directories
cd $1; O=$2; mkdir -p $O/log; export CARGO_BUILD_JOBS=3
s(){ local lane=$1 name=$2; shift 2; local a=$(date +%s); if CARGO_TARGET_DIR=$O/$lane "$@" >"$O/log/$lane-$name.log" 2>&1; then r=ok; else r=FAIL; fi; echo "$r $lane $name $(( $(date +%s)-a ))s" >>$O/result.txt; }
rest(){ local v=$1 l=r$1
  s $l client-min cargo +$v test --locked -p dot-logger-client --no-default-features
  s $l client-all cargo +$v test --locked -p dot-logger-client -p dot-logger-cli -p dot-logger-viewer --all-features
  s $l net-heap cargo +$v test --locked -p dot-logger-network-heap
  s $l clippy cargo +$v clippy --workspace --all-targets --all-features --locked -- -D warnings
  s $l clippy-default cargo +$v clippy -p dot-logger --all-targets --locked -- -D warnings
  RUSTDOCFLAGS="-D warnings" s $l doc cargo +$v doc --workspace --all-features --no-deps --locked
  RUSTDOCFLAGS="-D warnings" s $l doc-core cargo +$v doc -p dot-logger --no-default-features --no-deps --locked
  s $l consumer python3 scripts/check-external-consumer.py --toolchain $v; }
: >$O/result.txt
s fmt fmt cargo +1.96.0 fmt --all --check
for v in 1.96.0 1.85.0; do for k in 0 1; do s m$v-$k matrix python3 scripts/check-feature-matrix.py --toolchain $v --shard $k/2 & done; rest $v & done
( s surf guard python3 scripts/test_check_integration_surface.py; s surf soak python3 scripts/test_soak_harness.py; s surf proto python3 scripts/test_check_remote_protocol.py; s surf surface python3 scripts/check-integration-surface.py; s surf audit cargo +1.96.0 audit --deny unsound ) &
( export MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-disable-isolation -Zmiri-many-seeds=0..8"; s miri miri cargo +nightly-2026-10-26 miri test -p dot-logger --lib --test tc_002_pool --test tc_003_routing --test tc_003_completion --test tc_003_control --test tc_005_retention --test fault_storage --test tc_006_query --test tc_006_replay --locked ) &
wait; echo "END $(grep -c '^ok' $O/result.txt) ok, $(grep -c '^FAIL' $O/result.txt) fail" >>$O/result.txt
