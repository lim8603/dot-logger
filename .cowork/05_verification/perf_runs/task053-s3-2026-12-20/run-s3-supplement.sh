#!/usr/bin/env bash
# TASK-053 S3 supplement (same session, after run-s3.sh ended 15:52):
#   C-4096 again: the first sweep stopped at 19528 rec/s without a loss because
#     the next step (39056) was above its cap 36615 and the driver does not try
#     the cap itself; cap 40000 lets it step once more and bisect.
#   E  h6 network-only repeats at k = 8, 9, 10 (seeds 2, 3): the stage-A sweep
#     turned at k=8 on one missing record of 2.4 M; ②′ and TASK-058 S2 had 10.5.
set -u
cd "$(git rev-parse --show-toplevel)"
OUT=.cowork/05_verification/perf_runs/task053-s3-2026-12-20
BIN=/data/build/target/release/dot-logger-throughput
SRC=$(findmnt -no SOURCE /data/db)
DEV=$(basename "$SRC" | sed 's/p[0-9]*$//')
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' "/sys/block/$DEV/stat"; }
[ -n "$DEV" ] && [ "$SRC" != "$(findmnt -no SOURCE /)" ] || { log "ABORT: /data/db device ($SRC)"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }

before=$(sectors)
log "stage C-4096b start: load $(cut -d' ' -f1-3 /proc/loadavg), cap 40000"
python3 scripts/throughput-sweep.py --bin "$BIN" --out "$OUT" --seconds 60 --yes --dir /data/db \
  --modes file-net --profiles 4096 --max-rate 40000 > "$OUT/stage-C-4096b.txt" 2>&1
rc=$?
after=$(sectors)
log "stage C-4096b end rc=$rc: $DEV written $(( (after - before) * 512 / 1000000000 )) GB ($(( after - before )) sectors)"
echo "C-4096b $DEV $before $after" >> "$OUT/device-writes.txt"

log "stage E-h6net start: load $(cut -d' ' -f1-3 /proc/loadavg)"
for k in 8 9 10; do
  for seed in 2 3; do
    "$BIN" --mode net --profile h6 --k "$k" --seconds 60 --seed "$seed" --shutdown-s 30 \
      >> "$OUT/h6-net-repeats.jsonl" 2>> "$OUT/stage-E-h6net.txt"
    echo "k=$k seed $seed exit $?" >> "$OUT/stage-E-h6net.txt"
  done
done
log "stage E-h6net end; /data/db left: $(ls -A /data/db | tr '\n' ' ')"
