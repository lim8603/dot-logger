#!/bin/bash
cd /data/build/s1cmp
for i in $(seq $1); do rm -f /dev/shm/trace-*.bin
flock /tmp/dot-logger-measure.lock env YB=4 YM=defer ./t3 --mode net --profile size:4096 --rate 73500 --seconds 12 --ack-window 256 --window-mib 2 > out/k$i.json 2>out/k$i.err
python3 tr5.py out/k$i.json; done; rm -f /dev/shm/trace-*.bin
