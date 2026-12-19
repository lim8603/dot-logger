#!/usr/bin/env bash
# TASK-053 S2 stages approved 2026-12-19 (Human): 1, 2, 2', then 4 (tap baseline).
# Runs sequentially; records kernel, load and /data/db device writes per stage.
set -u
cd "$(git rev-parse --show-toplevel)"   # ran from the repository root (path masked, REV-104 RV-422)
OUT=.cowork/05_verification/perf_runs/task053-s2-2026-12-19
mkdir -p "$OUT"
SWEEP="python3 scripts/throughput-sweep.py --bin /data/build/target/release/dot-logger-throughput --out $OUT --seconds 60"
DEV=nvme2n1   # /data/db (checked below)
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' /sys/block/$DEV/stat; }

[ "$(findmnt -no SOURCE /data/db)" = "/dev/${DEV}p1" ] || { log "ABORT: /data/db is not /dev/${DEV}p1"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }

stage() {
  local name=$1; shift
  local before; before=$(sectors)
  log "stage $name start: load $(cut -d' ' -f1-3 /proc/loadavg), df $(df --output=avail -h /data/db | tail -1)"
  "$@" > "$OUT/stage-$name.txt" 2>&1
  local rc=$?
  local after; after=$(sectors)
  log "stage $name end rc=$rc: /data/db written $(( (after - before) * 512 / 1000000000 )) GB ($(( after - before )) sectors)"
  echo "$name $before $after" >> "$OUT/device-writes.txt"
  return $rc
}

log "S2 start, kernel $(uname -r), $(nproc) cpus"
stage 1-net    $SWEEP --yes --modes net --profiles h6,64,256,4096,65536,1048576 || exit 1
stage 2-h6     $SWEEP --yes --modes file,file-net --profiles h6 --dir /data/db || exit 1
S2_START=$(awk '{print $1}' <(tail -1 "$OUT/device-writes.txt" | cut -d' ' -f2))
S2_LOG=$(ls -t "$OUT"/throughput-sweep-*.jsonl | head -1)
# 2b ran h6-repeats.py from the session scratchpad (path masked, REV-104 RV-422); the copy kept
# here is the archived script (identity with the run copy unverified: the scratchpad is gone).
stage 2b-h6rep python3 "$OUT/h6-repeats.py" "$S2_LOG" "$OUT/h6-repeats.jsonl" /data/build/target/release/dot-logger-throughput "$S2_START" $DEV || exit 1
stage 2p-w128  $SWEEP --yes --modes file-net,net --profiles h6 --dir /data/db -- --window-mib 8 --ack-window 128 || exit 1
stage 4-tap    $SWEEP --yes --modes tap --profiles h6 --tap-rate 1 --dir /data/db || exit 1
log "S2 done; /data/db left: $(ls -A /data/db | tr '\n' ' ')"
