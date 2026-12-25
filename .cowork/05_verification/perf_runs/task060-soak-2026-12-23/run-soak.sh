#!/usr/bin/env bash
# TASK-060 soak: network only (no log files), h6 mix at k=4 (20,040 records/s),
# receive window 128, default limits, one long run. Memory of the logger and
# the subscriber process is sampled once a minute.
# usage: run-soak.sh [seconds]   (BIN = harness binary)
set -u
cd "$(git rev-parse --show-toplevel)"
OUT=.cowork/05_verification/perf_runs/task060-soak-2026-12-23
BIN=${BIN:-/data/build/target/release/dot-logger-throughput}; SECS=${1:-14400}
exec 9>/tmp/dot-logger-measure.lock; flock -n 9 || { echo "ABORT: the measurement lock is taken"; exit 1; }
echo "$(date '+%F %T %Z') soak start: $BIN h6 k=4 window 128 for $SECS s, load $(cut -d' ' -f1-3 /proc/loadavg)"
"$BIN" --mode net --profile h6 --k 4 --seconds "$SECS" --ack-window 128 --shutdown-s 30 > "$OUT/soak.jsonl" 2> "$OUT/soak.err" 9>&- &
pid=$!
while kill -0 $pid 2>/dev/null; do
  c=$(pgrep -P $pid | head -1)
  echo "$(date +%s) $(awk '/VmRSS/{print $2}' /proc/$pid/status 2>/dev/null) $(awk '/VmRSS/{print $2}' "/proc/${c:-0}/status" 2>/dev/null) $(cut -d' ' -f1 /proc/loadavg)" >> "$OUT/rss-kib.txt"
  for _ in $(seq 60); do kill -0 $pid 2>/dev/null || break; sleep 1; done
done
wait $pid; echo "$(date '+%F %T %Z') soak end rc=$?"
python3 -c 'import json,sys; r=json.loads(open(sys.argv[1]).read()); print("lossless", r["lossless"], r["failed"][:3], "accepted", r["rt"]["accepted"])' "$OUT/soak.jsonl"
