#!/bin/bash
# TASK-065 S6: one hour of soak (FIFO control 5,000/s, 64 KiB frames 10/s, events) on the SSD with a reader beside it
cd /data/build/t065/s6
exec 9>>/tmp/dot-logger-measure.lock; flock 9
d=$(mktemp -d /data/db/soak.XXXXXX); echo "$d" > soak.dir
DOT_LOGGER_PERF_RT=fifo bin/soak-head run "$d" 3600 5 2048 --events 120,60,30 < /dev/null > soak.jsonl 2> soak.err &
P=$!
until grep -q '"event":"start"' soak.jsonl 2>/dev/null; do sleep 1; kill -0 $P || exit 1; done
L=$(python3 -I -c 'import json;print(json.loads(open("soak.jsonl").readline())["dirs"][0])')
bin/soak-head reader "$L" 60 3500 > reader.jsonl 2> reader.err &
R=$!
wait $P; echo "soak exit $?" > soak.done
wait $R; echo "reader exit $?" >> soak.done
bin/soak-head inspect "$L" 1000000000 1000000000 > inspect.json 2>&1; echo "inspect exit $?" >> soak.done
echo END >> soak.done
