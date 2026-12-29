#!/bin/bash
# SCHED_IDLE spinners keep every core out of its idle states; they give way to any other thread at once
pids=(); trap 'kill "${pids[@]}" 2>/dev/null' EXIT
for c in $(seq 0 $(( $(nproc) - 1 ))); do taskset -c $c chrt -i 0 bash -c 'while :; do :; done' & pids+=($!); done
sleep 0.5; /data/build/b3/p070/target/release/idle /data/db 2 2 1 10000 5000 2000 1000 500
