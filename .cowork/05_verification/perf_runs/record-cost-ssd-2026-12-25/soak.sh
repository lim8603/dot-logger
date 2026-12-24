#!/bin/bash
# 5 min each, tmpfs only; RSS every 10 s
cd /data/build/cost1
go(){ n=$1; shift; D=$(mktemp -d /dev/shm/soak.XXXX); trap 'rm -rf "$D"' EXIT
 flock /tmp/dot-logger-measure.lock bin/m-after "$@" --dir $D --seconds 300 > out/soak-$n.json 2> out/soak-$n.err & 
 sleep 5; : > out/soak-$n.rss; while kill -0 $! 2>/dev/null; do for p in $(pgrep -x m-after); do echo "$(date +%s) $p $(awk '/VmRSS/{print $2}' /proc/$p/status 2>/dev/null)"; done >> out/soak-$n.rss; sleep 10; done; wait; rm -rf "$D"; }
go file --mode file --profile size:256 --rate 1000000
go filenet --mode file-net --profile h6 --k 20 --ack-window 512 --window-mib 32
