#!/bin/bash
# cold (page cache dropped before each phase) and warm, alternating, 3 each
Q=/data/build/prof062/tq/release/q; K=$1; N=$2; F=$(ls $K/*.mcap | sort -V | head -$N)
for i in 1 2 3; do echo "cold $i"; EVICT=1 $Q $F; echo "warm $i"; $Q $F; done
