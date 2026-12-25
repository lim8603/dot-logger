#!/bin/bash
# mkfiles.sh DIR SIZE RATE SECONDS: run the harness in DIR/run and keep its closed segments in DIR/keep
D=$1; mkdir -p $D/run $D/keep
/data/build/prof062/h --mode file --profile size:$2 --rate $3 --seconds $4 --dir $D/run --ring-mib 2048 > $D/h.json & p=$!
while kill -0 $p 2>/dev/null; do for f in $(find $D/run -name '*.mcap'); do [ -e $D/keep/${f##*/} ] || ln $f $D/keep/ 2>/dev/null; done; sleep 0.02; done; wait $p; echo rc $?
