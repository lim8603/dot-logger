#!/bin/bash
# TASK-062 S6: everything docs/performance.md reports, from one build, on an idle PC. About 55 minutes, about 85 GB on /data/db.
cd /data/build/s6; S=$1; O=/data/build/s6/out; mkdir -p $O; H=t-h/release/dot-logger-throughput
say(){ echo "$(date '+%F %T') $*" >>$O/progress.txt; }
if [ "$2" != now ]; then
  while systemctl --user is-active -q dl-ci-develop2; do sleep 30; done
  grep -q 'DONE 19/19' $S/ci-develop.log || { say "STOP: develop CI is not green"; exit 1; }
fi
exec 9>/tmp/dot-logger-measure.lock; flock 9
D=$(basename "$(findmnt -no SOURCE /data/db)" | sed 's/p[0-9]*$//'); w(){ awk '{print $7*512/1e9}' /sys/block/$D/stat; }
[ "$(findmnt -no SOURCE /data/db)" != "$(findmnt -no SOURCE /)" ] || { say "STOP: /data/db is on the root disk"; exit 1; }
W0=$(w); sha256sum $H hoff cmp/bin/* cmp/ros/build/rb t-q/release/q | cut -c1-16,65- >$O/sha.txt; { uname -r; lscpu | grep "Model name"; cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_{driver,governor}; echo boost $(cat /sys/devices/system/cpu/cpufreq/boost); findmnt -no SOURCE,FSTYPE,OPTIONS /data/db; cat /sys/block/$D/device/model; free -m | sed -n 2p; ps -eo pcpu,comm --sort=-pcpu | head -6; } >$O/env.txt 2>&1
say "start load $(cut -d' ' -f1-3 /proc/loadavg)"
python3 cmp/run.py /data/db 5 $O/cmp-ssd.jsonl 35 sync lat >>$O/progress.txt 2>&1; say "comparison, SSD rc $?"
python3 cmp/run.py /dev/shm 5 $O/cmp-mem.jsonl 0 thr >>$O/progress.txt 2>&1; say "comparison, memory disk rc $?"
for i in 1 2 3; do for x in "4096 300000 128" "4096 300000 512" "1024 500000 512" "256 700000 512"; do set -- $x; echo "{\"size\":$1,\"window\":$3,\"run\":$(./hoff --mode net --profile size:$1 --rate $2 --seconds 2 --ack-window $3 --window-mib 8)}" >>$O/net-most.jsonl; done
 echo "{\"run\":$(./hoff --mode file --profile size:256 --rate 2500000 --seconds 2 --dir /data/db --ring-mib 2048)}" >>$O/file-most.jsonl; sleep 4; done; say "most received rc $?"
M=/dev/shm/s6q; C=/data/db/s6q; mkdir -p $M $C; G=t-q/release/gen; Q=t-q/release/q
$G $M/p1 1 1 256 400000 400000; $G $M/p8 8 1 256 50000 50000; $G $M/k4 1 1 4096 40000 40000; cp -r $M/* $C/; sync -f $C
for i in 1 2 3; do for x in "p1 1 1" "p8 8 1" "k4 1 1"; do set -- $x; echo "== $1 memory"; $Q $M/$1 $2 $3; echo "== $1 ssd-cold"; EVICT=1 $Q $C/$1 $2 $3; done; done >$O/query.txt 2>&1; rm -rf $M $C; say "query rc $?"
python3 lossless.py $H $O/lossless.jsonl 60 >$O/lossless.txt 2>&1; say "lossless rc $?"
say "DONE, $(awk "BEGIN{print $(w)-$W0}") GB written"
