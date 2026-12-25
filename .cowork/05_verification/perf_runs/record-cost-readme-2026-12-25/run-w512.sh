#!/usr/bin/env bash
# Same method as run.sh, network only, with a 512-record receive window: the
# setting the README names for tens of thousands of records per second. No disk.
# The disk budget is hard: a watcher stops the stage at CAP bytes written to
# the /data/db device, and later stages that write are skipped.
# usage: BIN=... run-w512.sh [--check]   (--check: only the preconditions)
set -u
cd "$(git rev-parse --show-toplevel)"
OUT=.cowork/05_verification/perf_runs/record-cost-readme-2026-12-25
BIN=${BIN:-/data/build/target/release/dot-logger-throughput}
CAP=${CAP:-5200000000}
SRC=$(findmnt -no SOURCE /data/db); DEV=$(basename "$SRC" | sed 's/p[0-9]*$//')
log() { echo "$(date '+%F %T %Z') $*" | tee -a "$OUT/progress.txt"; }
sectors() { awk '{print $7}' "/sys/block/$DEV/stat"; }
[ -n "$DEV" ] && [ -e "/sys/block/$DEV/stat" ] || { log "ABORT: no device for /data/db ($SRC)"; exit 1; }
[ "$SRC" != "$(findmnt -no SOURCE /)" ] || { log "ABORT: /data/db is on the root device"; exit 1; }
[ "$(uname -r)" = "7.0.0-44-realtime" ] || { log "ABORT: kernel $(uname -r)"; exit 1; }
[ -x "$BIN" ] || { log "ABORT: no harness at $BIN"; exit 1; }
exec 9>/tmp/dot-logger-measure.lock; flock 9 || { log "ABORT: the measurement lock is taken"; exit 1; }
BEFORE=$(ls -A /data/db | sort)
[ "${1:-}" = --check ] && { echo "ok: $SRC, load $(cut -d' ' -f1-3 /proc/loadavg), $(git rev-parse --short HEAD)"; exit 0; }
START=$(sectors)
used() { echo $(( ($(sectors) - START) * 512 )); }
clean() { comm -13 <(echo "$BEFORE") <(ls -A /data/db | sort) | while read -r x; do [ -n "$x" ] && log "removing leftover /data/db/$x" && rm -r "/data/db/$x"; done; }

CHILD=
# Stop a running stage and remove what it left on /data/db, however this ends.
finish() { trap - EXIT INT TERM; [ -n "$CHILD" ] && kill -TERM -- "-$CHILD" 2>/dev/null && sleep 2 && kill -KILL -- "-$CHILD" 2>/dev/null; clean; }
trap finish EXIT; trap 'exit 130' INT; trap 'exit 143' TERM

stage() { # name, expects-disk(0|1), command...
  local name=$1 disk=$2; shift 2
  if [ "$disk" = 1 ] && [ "$(used)" -ge "$CAP" ]; then log "stage $name skipped: disk budget used"; return 1; fi
  local before; before=$(sectors)
  log "stage $name start: load $(cut -d' ' -f1-3 /proc/loadavg), $(( $(used) / 1000000000 )) GB used"
  setsid "$@" > "$OUT/stage-w512-$name.txt" 2>&1 9>&- &
  local pid=$! rc cut=0; CHILD=$pid
  while kill -0 $pid 2>/dev/null; do
    if [ "$(used)" -ge "$CAP" ]; then cut=1; kill -TERM -- -$pid; sleep 2; kill -KILL -- -$pid 2>/dev/null; break; fi
    sleep 1
  done
  wait $pid; rc=$?; CHILD=; clean
  log "stage $name end rc=$rc$([ $cut = 1 ] && echo ' CUT at the disk budget'): $(( ($(sectors) - before) * 512 / 100000000 ))e8 B"
  echo "w512-$name $DEV $before $(sectors)" >> "$OUT/device-writes.txt"
  return $rc
}
one() { # jsonl, args...
  local f=$1; shift; "$BIN" "$@" --shutdown-s 30 >> "$OUT/$f"
}
export -f one; export BIN OUT
sweep() { python3 scripts/throughput-sweep.py --bin "$BIN" --out "$OUT" --yes "$@"; }
export -f sweep

log "start at $(git rev-parse --short HEAD), $SRC ($DEV), budget $(( CAP / 1000000000 )) GB, binary $(sha256sum "$BIN" | cut -c1-16)"
WIN="--ack-window 512 --window-mib 8"
cell() { # mode size max-rate disk(0|1)
  local mode=$1 size=$2 max=$3 disk=$4 name="$1-$2" dir="" load rate try
  [ "$disk" = 1 ] && dir="--dir /data/db"
  if [ "$size" = h6 ]; then load="--profile h6 --k"; else load="--profile size:$size --rate"; fi
  stage "$name" "$disk" bash -c "sweep --seconds 20 --modes $mode --profiles $size --max-rate $max $dir -- $WIN" || return
  rate=$(python3 - "$(ls -t "$OUT"/throughput-sweep-*.jsonl | head -1)" <<'P'
import json, sys
best = 0.0
for line in open(sys.argv[1]):
    row = json.loads(line); cmd = row["cmd"]
    flag = "--k" if "--k" in cmd else "--rate"
    if row["result"].get("lossless"):
        best = max(best, float(cmd[cmd.index(flag) + 1]))
print(f"{best:.2f}")
P
)
  log "$name: 20 s limit $rate"
  for try in 1 2 3 4; do
    stage "$name-60s-$try" "$disk" bash -c "one confirm-w512.jsonl --mode $mode $load $rate --seconds 60 $dir $WIN" || return
    tail -1 "$OUT/confirm-w512.jsonl" | python3 -c 'import json,sys; r=json.loads(sys.stdin.read()); print("  gap", [c["gap_records"] for c in r["clients"]], "refused", r["rt"]["refused"], r["failed"]); sys.exit(0 if r["lossless"] else 1)' && { log "$name: lossless 60 s at $rate"; return; }
    log "$name: lossy 60 s at $rate"
    rate=$(python3 -c "print(f'{$rate * 0.95:.2f}')")
  done
}
for size in 256 4096 h6; do cell net $size 1e9 0; done
log "done: $(( $(used) / 1000000000 )) GB written; /data/db: $(ls -A /data/db | tr '\n' ' ')"
