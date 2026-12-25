#!/bin/bash
# one.sh DIR SYNC_MS RATE SECONDS TAG : one run, prints accepted/s, IO thread cpu, file calls, device bytes
D=$(mktemp -d $1/ssd1.XXXX); S=/sys/block/nvme1n1/stat; sync -f $1; sleep 1; a=$(awk '{print $7}' $S)
DIAG_SYNC_MS=$2 IOT=/data/build/ssd1/out/iot.$5 ${PRE:-env} LD_PRELOAD=/data/build/ssd1/iot.so /data/build/ssd1/bin/${BIN:-h} --mode file --profile ${PROF:-size:256} --rate $3 --seconds $4 --dir $D > /data/build/ssd1/out/j.$5 2>/dev/null
rm -rf $D; sync -f $1; b=$(awk '{print $7}' $S)
python3 - $5 $1 $2 $4 $(( (b-a)*512 )) <<'P'
import json,sys
tag,d,sy,sec,dev=sys.argv[1:]; sec=int(sec); r=json.load(open(f'/data/build/ssd1/out/j.{tag}')); acc=r['rt']['accepted']
io=next(t['cpu_ms'] for t in r['threads_cpu'] if '-io' in t['thread'])
print(f"{d} sync {sy} ms: {acc/sec/1e4:.1f} 만/s, IO cpu {io/sec/10:.0f}% ({io*1e6/acc:.0f} ns/rec), device {int(dev)/1e9:.2f} GB")
for l in open(f'/data/build/ssd1/out/iot.{tag}'):
    if '-io' in l or '-del' in l or 'delet' in l or 'syncer' in l: print('    ',l.strip())
P
