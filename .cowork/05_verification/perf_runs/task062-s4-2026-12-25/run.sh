for x in "p1 1 1" "p8 8 1" "p12o4 12 4" "p12c12 12 12" "p32 32 16" "k4 1 1"; do set -- $x; c=$3; [ $1 = p12o4 ] && c=12
 echo "== $1"; for v in base new base new; do echo "-- $v"; t-$v/release/q $D/$1 $2 $c; done
 echo "$(SUM=1 t-base/release/q $D/$1 $2 $c) | $(SUM=1 t-new/release/q $D/$1 $2 $c)"; done
