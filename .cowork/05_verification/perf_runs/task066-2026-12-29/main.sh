#!/bin/bash
# TASK-066 S1: eight loggers, 5 rounds a set, until two sets are clean (exit 0 of cost.py); at most five sets.
cd /home/lim8603/src/dot-logger/.cowork/05_verification/perf_runs/task064-2026-12-26; O=/data/build/t066; n=0
for s in a b c d e; do python3 cost.py $O /data/db $O/main.jsonl --rounds 5 --rates 100000,500000 --loggers null,quill,fmtlog,spdlog,nanolog,rosbag2-crc,tracing,dot-logger --set $s --cap-gb 45; r=$?
 echo "set $s exit $r $(date +%T)"; [ $r = 0 ] && n=$((n+1)); [ $r != 0 ] && [ $r != 3 ] && break; [ $n = 2 ] && break; done; echo "MAINDONE clean=$n"
