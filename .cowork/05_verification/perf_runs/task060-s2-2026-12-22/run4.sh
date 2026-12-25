#!/bin/bash
# client ACK fix, network only: S1b against S2, alternating, 20 s each
O=/data/build/s1cmp/out
for c in 64:60000 64:80000 4096:36000 4096:42000; do for b in s1b s2; do
 /data/build/s1cmp/$b --mode net --profile size:${c%:*} --rate ${c#*:} --seconds 20 >$O/c${c/:/-}-$b.json 2>$O/c${c/:/-}-$b.err
done; done
