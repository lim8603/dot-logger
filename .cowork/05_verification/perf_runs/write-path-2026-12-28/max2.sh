cd /data/build/t065/perf
exec 9>>/tmp/dot-logger-measure.lock; flock 9
arms=(base sfr off buf+sfr)
for k in max-small max-raw4k max-raw64k; do for i in 0 1 2 3 4 5 6 7; do for j in 0 1 2 3; do
  a=${arms[$(( (i + j) % 4 ))]}; A=; B=
  case $a in sfr) A=sfr;; off) A=off;; buf+sfr) A=sfr; B=327680;; esac
  d=$(mktemp -d /data/db/st.XXXXXX); sync; sleep 4
  echo "$k $a $i $(DL_AHEAD=$A DL_BUF=$B bin/rawbench-knobs $k 1 $d)" >> max2.txt; rm -rf $d
done; done; done
