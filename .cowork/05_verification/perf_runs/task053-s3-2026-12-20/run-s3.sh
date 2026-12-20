#!/usr/bin/env bash
# TASK-053 S3 (Human 2026-12-20 「측정 시작」): re-measure at the TASK-058 defaults
# (receive window 128, subscription 8 MiB, copy ring 8 MiB; no window flags).
#   A  network only: h6, 64, 256, 4096, 65536, 1048576
#   B  H6 confirmation (h6-confirm.py): P repeats, 0.8P file-net, 1.5P pairs
#   C  file-net: 256, 4096, 65536, each capped at 1.25 x the stage-A limit
#   D  Probe cell: 128 B at 150 records/s, file only, 60 s
# Records kernel, load and the /data/db device's writes per stage; stops a
# stage before the whole run passes CAP bytes on that device.
set -u
cd "$(git rev-parse --show-toplevel)"
OUT=.cowork/05_verification/perf_runs/task053-s3-2026-12-20
BIN=/data/build/target/release/dot-logger-throughput
SWEEP="python3 scripts/throughput-sweep.py --bin $BIN --out $OUT --seconds 60 --yes"
CAP=250000000000
# The NVMe number changes between boots: resolve the device behind /data/db.
SRC=$(findmnt -no SOURCE /data/db)
DEV=$(basename "$SRC" | sed 's/p[0-9]*$//')
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' "/sys/block/$DEV/stat"; }

[ -n "$DEV" ] && [ -e "/sys/block/$DEV/stat" ] || { log "ABORT: no device for /data/db ($SRC)"; exit 1; }
[ "$SRC" != "$(findmnt -no SOURCE /)" ] || { log "ABORT: /data/db is on the root device"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }
START=$(sectors)

stage() {
  local name=$1; shift
  local before; before=$(sectors)
  if [ $(( (before - START) * 512 )) -gt $CAP ]; then log "stage $name skipped: over cap"; return 1; fi
  log "stage $name start: load $(cut -d' ' -f1-3 /proc/loadavg), /data/db $SRC avail $(df --output=avail -h /data/db | tail -1)"
  "$@" > "$OUT/stage-$name.txt" 2>&1
  local rc=$?
  local after; after=$(sectors)
  log "stage $name end rc=$rc: $DEV written $(( (after - before) * 512 / 1000000000 )) GB ($(( after - before )) sectors)"
  echo "$name $DEV $before $after" >> "$OUT/device-writes.txt"
  return $rc
}

log "S3 start, kernel $(uname -r), $(nproc) cpus, /data/db = $SRC ($DEV)"
stage A-net $SWEEP --modes net --profiles h6,64,256,4096,65536,1048576 || exit 1
A_LOG=$(ls -t "$OUT"/throughput-sweep-*.jsonl | head -1)
stage B-h6 python3 "$OUT/h6-confirm.py" "$OUT/h6-confirm.jsonl" "$BIN" "$START" "$DEV" "$CAP" || exit 1
# Stage C caps: 1.25 x the highest lossless network-only rate of each size.
caps=$(python3 - "$A_LOG" <<'EOF'
import json, sys
best = {}
for line in open(sys.argv[1]):
    row = json.loads(line)
    cmd, res = row["cmd"], row["result"]
    prof = cmd[cmd.index("--profile") + 1]
    if prof.startswith("size:") and res.get("lossless") and "--rate" in cmd:
        size = prof[5:]
        best[size] = max(best.get(size, 0.0), float(cmd[cmd.index("--rate") + 1]))
print(" ".join(f"{s}:{int(best[s] * 1.25)}" for s in ("256", "4096", "65536") if s in best))
EOF
)
log "stage C caps (size:max-rate): $caps"
for spec in $caps; do
  size=${spec%%:*}; cap=${spec##*:}
  stage "C-$size" $SWEEP --dir /data/db --modes file-net --profiles "$size" --max-rate "$cap" || exit 1
done
stage D-probe "$BIN" --mode file --profile size:128 --rate 150 --seconds 60 --shutdown-s 30 --dir /data/db || exit 1
log "S3 done: $DEV written $(( ($(sectors) - START) * 512 / 1000000000 )) GB in total; /data/db left: $(ls -A /data/db | tr '\n' ' ')"
