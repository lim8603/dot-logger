#!/usr/bin/env bash
# TASK-053 S2 stage 3 (Human approved 2026-12-19 ~22:00): file-net x 256 B, 4 KiB, 64 KiB,
# each sweep capped just above the network-only limit from stage 1.
set -u
cd "$(git rev-parse --show-toplevel)"   # ran from the repository root (path masked, REV-104 RV-422)
OUT=.cowork/05_verification/perf_runs/task053-s2-2026-12-19
SWEEP="python3 scripts/throughput-sweep.py --bin /data/build/target/release/dot-logger-throughput --out $OUT --seconds 60 --yes --modes file-net --dir /data/db"
DEV=nvme2n1
CAP=$((200 * 1000000000 / 512))   # stop before a new size once 200 GB are written
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' /sys/block/$DEV/stat; }

[ "$(findmnt -no SOURCE /data/db)" = "/dev/${DEV}p1" ] || { log "ABORT: /data/db is not /dev/${DEV}p1"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }
START=$(sectors)
for spec in "256 60000" "4096 25000" "65536 5000"; do
  set -- $spec
  if [ $(( $(sectors) - START )) -gt $CAP ]; then log "stage 3 stop before size $1: over 200 GB"; exit 1; fi
  before=$(sectors)
  log "stage 3-$1 start: max-rate $2, load $(cut -d' ' -f1-3 /proc/loadavg)"
  $SWEEP --profiles "$1" --max-rate "$2" > "$OUT/stage-3-$1.txt" 2>&1
  rc=$?
  after=$(sectors)
  log "stage 3-$1 end rc=$rc: /data/db written $(( (after - before) * 512 / 1000000000 )) GB"
  echo "3-$1 $before $after" >> "$OUT/device-writes.txt"
  [ $rc -eq 0 ] || exit 1
done
log "stage 3 done; /data/db left: $(ls -A /data/db | tr '\n' ' ')"
