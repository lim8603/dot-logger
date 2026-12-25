#!/usr/bin/env bash
# TASK-060 S3: README throughput table again after S1..S2c, default limits
# (receive window 128, subscription up to 8 MiB). Every run starts from an idle
# CPU, as in the 2026-12-20 table, so losses of the clock ramp-up count.
#   A  network only, 60 s steps: h6, 64, 256, 4096, 65536, 1048576   (no disk)
#   T  target rate, 4 KiB 73,500/s, windows 128 and 256, 60 s x 3    (no disk)
#   C  file-net: 256, 4096, 65536; search in 20 s steps, then 60 s runs at the
#      limit found, stepping down 5 % until one is lossless (at most 3)
#   B  H6 spot check: file k=50, file-net k=40, one pair at k=75, 60 s each
# The disk budget is hard: a watcher stops the stage at CAP bytes written to
# the /data/db device, and later stages that write are skipped.
# usage: run-s3.sh [--check]   (--check: only the preconditions)
set -u
cd "$(git rev-parse --show-toplevel)"
OUT=.cowork/05_verification/perf_runs/task060-s3
BIN=${BIN:-/data/build/target/release/dot-logger-throughput}
CAP=${CAP:-100000000000}
SRC=$(findmnt -no SOURCE /data/db); DEV=$(basename "$SRC" | sed 's/p[0-9]*$//')
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' "/sys/block/$DEV/stat"; }
[ -n "$DEV" ] && [ -e "/sys/block/$DEV/stat" ] || { log "ABORT: no device for /data/db ($SRC)"; exit 1; }
[ "$SRC" != "$(findmnt -no SOURCE /)" ] || { log "ABORT: /data/db is on the root device"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }
[ -x "$BIN" ] || { log "ABORT: no harness at $BIN"; exit 1; }
exec 9>/tmp/dot-logger-measure.lock; flock -n 9 || { log "ABORT: the measurement lock is taken"; exit 1; }
BEFORE=$(ls -A /data/db | sort)
[ "${1:-}" = --check ] && { echo "ok: $SRC, load $(cut -d' ' -f1-3 /proc/loadavg), $(git rev-parse --short HEAD)"; exit 0; }
START=$(sectors)
used() { echo $(( ($(sectors) - START) * 512 )); }
clean() { comm -13 <(echo "$BEFORE") <(ls -A /data/db | sort) | while read -r x; do [ -n "$x" ] && log "removing leftover /data/db/$x" && rm -r "/data/db/$x"; done; }

stage() { # name, expects-disk(0|1), command...
  local name=$1 disk=$2; shift 2
  if [ "$disk" = 1 ] && [ "$(used)" -ge "$CAP" ]; then log "stage $name skipped: disk budget used"; return 1; fi
  local before; before=$(sectors)
  log "stage $name start: load $(cut -d' ' -f1-3 /proc/loadavg), $(( $(used) / 1000000000 )) GB used"
  setsid "$@" > "$OUT/stage-$name.txt" 2>&1 9>&- &
  local pid=$! rc cut=0
  while kill -0 $pid 2>/dev/null; do
    if [ "$(used)" -ge "$CAP" ]; then cut=1; kill -TERM -- -$pid; sleep 2; kill -KILL -- -$pid 2>/dev/null; break; fi
    sleep 1
  done
  wait $pid; rc=$?; clean
  log "stage $name end rc=$rc$([ $cut = 1 ] && echo ' CUT at the disk budget'): $(( ($(sectors) - before) * 512 / 100000000 ))e8 B"
  echo "$name $DEV $before $(sectors)" >> "$OUT/device-writes.txt"
  return $rc
}
one() { # jsonl, args...
  local f=$1; shift; "$BIN" "$@" --shutdown-s 30 >> "$OUT/$f"
}
export -f one; export BIN OUT
# Resume after an interrupted stage A: name the profiles still to run and a new
# stage name, so the first part's output stays.
A_PROFILES=${A_PROFILES:-h6,64,256,4096,65536,1048576}; A_STAGE=${A_STAGE:-A-net}; export A_PROFILES
sweep() { python3 scripts/throughput-sweep.py --bin "$BIN" --out "$OUT" --yes "$@"; }
export -f sweep

log "S3 start at $(git rev-parse --short HEAD), $SRC ($DEV), budget $(( CAP / 1000000000 )) GB"
stage "$A_STAGE" 0 bash -c 'sweep --seconds 60 --modes net --profiles "$A_PROFILES"'
stage T-target 0 bash -c 'for r in 1 2 3; do one target.jsonl --mode net --profile size:4096 --rate 73500 --seconds 60 --ack-window 128; one target.jsonl --mode net --profile size:4096 --rate 73500 --seconds 60 --ack-window 256; done'
for spec in 4096:80000 65536:8000 256:100000; do
  size=${spec%%:*}
  stage "C-$size" 1 bash -c "sweep --seconds 20 --modes file-net --profiles $size --max-rate ${spec##*:} --dir /data/db" || continue
  rate=$(python3 - "$(ls -t "$OUT"/throughput-sweep-*.jsonl | head -1)" <<'P'
import json, sys
best = 0.0
for line in open(sys.argv[1]):
    row = json.loads(line); cmd = row["cmd"]
    if row["result"].get("lossless") and "--rate" in cmd:
        best = max(best, float(cmd[cmd.index("--rate") + 1]))
print(int(best))
P
)
  log "C-$size: 20 s limit $rate rec/s"; [ "$rate" -gt 0 ] || continue
  for try in 1 2 3; do
    stage "C-$size-60s-$try" 1 bash -c "one confirm.jsonl --mode file-net --profile size:$size --rate $rate --seconds 60 --dir /data/db" || break
    tail -1 "$OUT/confirm.jsonl" | python3 -c 'import json,sys; sys.exit(0 if json.loads(sys.stdin.read())["lossless"] else 1)' && { log "C-$size: lossless 60 s at $rate"; break; }
    rate=$(( rate * 95 / 100 ))
  done
done
for spec in file:50:2 file-net:40:2 file:75:5 file-net:75:5; do
  IFS=: read -r mode k seed <<< "$spec"
  stage "B-$mode-$k" 1 bash -c "one h6.jsonl --mode $mode --profile h6 --k $k --seed $seed --seconds 60 --dir /data/db" || true
done
log "S3 done: $(( $(used) / 1000000000 )) GB written; /data/db: $(ls -A /data/db | tr '\n' ' ')"
