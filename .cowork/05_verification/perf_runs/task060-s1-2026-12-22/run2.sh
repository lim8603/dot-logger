#!/bin/bash
O=/data/build/s1cmp/out; T=/dev/shm/t060-s1; [ "$(findmnt -no FSTYPE -T /dev/shm)" = tmpfs ] || exit 2
F="--mode file-net --profile size:65536 --dir $T --ring-mib 256 --rate 4000 --seconds 20"
one(){ b=$1; n=$2; shift 2; mkdir -p $T; /data/build/s1cmp/$b $F "$@" >$O/$n-$b.json 2>$O/$n-$b.err; rm -rf $T; }
one after x-repeat; one after x-idle100 --idle-wait-us 100; one after x-slots96 --raw-slots 96; one before x-queue64 --raw-queue 64
