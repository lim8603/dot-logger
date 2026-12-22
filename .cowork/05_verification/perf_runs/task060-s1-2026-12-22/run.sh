#!/bin/bash
# paired 20 s runs, one at a time, no SSD writes (file-net on tmpfs)
O=/data/build/s1cmp/out; mkdir -p $O; T=/dev/shm/t060-s1; [ "$(findmnt -no FSTYPE -T /dev/shm)" = tmpfs ] || exit 2
one(){ b=$1; n=$2; shift 2; mkdir -p $T; /data/build/s1cmp/$b "$@" --seconds 20 >$O/$n-$b.json 2>$O/$n-$b.err; echo "$n $b exit=$? $(date +%H:%M:%S)" >>$O/log; rm -rf $T; }
pair(){ n=$1; shift; one before $n "$@"; one after $n "$@"; }
R="--mode net --profile size:65536"; F="--mode file-net --profile size:65536 --dir $T --ring-mib 256"
pair net64k-4000 $R --rate 4000
pair net64k-7000 $R --rate 7000
pair fnet64k-2000 $F --rate 2000
pair fnet64k-4000 $F --rate 4000
pair net64-50000 --mode net --profile size:64 --rate 50000
pair net4k-25000 --mode net --profile size:4096 --rate 25000
