#!/bin/bash
# build.sh SRC : build every bench; SRC holds the quill, fmtlog, spdlog and nanolog sources
cd "$(dirname "$0")"; S=$1; N=$S/nanolog/runtime; F="-O3 -DNDEBUG -pthread -I. -include cstdint -include array"; NS="$N/Cycles.cc $N/Util.cc $N/Log.cc $N/NanoLog.cc $N/RuntimeLogger.cc $N/TimeTrace.cc"
g++ -std=c++20 $F -I$S/quill/include quill.cpp -o bin/quill & P="$P $!"
g++ -std=c++20 $F -I$S/spdlog/include spdlog.cpp -o bin/spdlog & P="$P $!"
g++ -std=c++17 $F -I$S/fmtlog -I$S/fmtlog/fmt/include fmtlog.cpp -o bin/fmtlog & P="$P $!"
for x in nanolog nanodec; do g++ -std=c++17 $F -I$N $NS gen.cpp $x.cpp -o bin/$x -lrt & P="$P $!"; done
cp common.h ros/; docker run --rm --network none -u $(id -u):$(id -g) -e HOME=/tmp -v $PWD/ros:/b ros:lyrical-ros-base bash -c '. /opt/ros/lyrical/setup.bash; cmake -S /b -B /b/build -DCMAKE_BUILD_TYPE=Release && cmake --build /b/build --target rb' > ros/build.log 2>&1 & P="$P $!"
(cd rs && cargo +1.96.0 build --release --locked --target-dir ../target && cp ../target/release/rsbench ../bin/) & P="$P $!"
for p in $P; do wait $p || { echo "build failed"; exit 1; }; done; ls -la bin
