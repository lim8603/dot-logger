#!/bin/bash
# lat.py with every core kept out of idle by the lowest-priority loops, which any other thread preempts at once
for i in $(seq 16); do taskset -c $((i-1)) chrt -i 0 sh -c 'while :; do :; done' & P="$P $!"; done; trap 'kill $P 2>/dev/null' EXIT
sleep 1; python3 "$@"
