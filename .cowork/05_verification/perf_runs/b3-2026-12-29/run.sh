#!/bin/bash
# run.sh OUT SYNC_MS SLOTS SECONDS NAME... : one probe after another under the measurement lock
out=$1 sync=$2 slots=$3 secs=$4; shift 4
exec 9>>/tmp/dot-logger-measure.lock; flock -n 9 || { echo "lock busy"; exit 1; }
for n in "$@"; do sync; sleep 0.5
  /data/build/b3/bin/$n /data/db $sync $slots $secs 2>&1 | sed "s/^/$n /" | tee -a "$out"; [ "${PIPESTATUS[0]}" = 0 ] || exit 1; done
