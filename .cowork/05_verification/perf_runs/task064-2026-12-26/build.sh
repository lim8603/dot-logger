#!/bin/bash
# build.sh SRC OUT [dot-logger|profile]: build every bench into OUT (or only the dot-logger one, or that one with symbols and frame
# pointers as bin/rsbench-prof). The other loggers are fetched into SRC when missing. Needs g++, cargo and docker.
set -e; [ $# -ge 2 ] || { sed -n 2,3p "$0"; exit 2; }; mkdir -p "$1" "$2/bin"; S=$(realpath "$1"); O=$(realpath "$2"); cd "$(dirname "$0")"
rust() { (cd rs && cargo +1.96.0 build --release --locked --target-dir "$O/$1" && cp "$O/$1/release/rsbench" "$O/bin/$2"); }
if [ "$3" = dot-logger ]; then rust target rsbench; exit; fi
if [ "$3" = profile ]; then export CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="-C force-frame-pointers=yes"; rust target-prof rsbench-prof; exit; fi
get() { [ -d "$S/$1" ] || { git clone -q "$2" "$S/$1" && git -C "$S/$1" checkout -q "$3" && git -C "$S/$1" submodule update -q --init $4; }; }
get quill https://github.com/odygrd/quill v14.1.0; get spdlog https://github.com/gabime/spdlog v1.17.0
get fmtlog https://github.com/MengRao/fmtlog v2.3.0 fmt; get nanolog https://github.com/PlatformLab/NanoLog 2a94d70
N=$S/nanolog/runtime; F="-O3 -DNDEBUG -pthread -I. -include cstdint -include array"; NS="$N/Cycles.cc $N/Util.cc $N/Log.cc $N/NanoLog.cc $N/RuntimeLogger.cc $N/TimeTrace.cc"
g++ -std=c++20 $F null.cpp -o "$O/bin/null" & P="$!"
g++ -std=c++20 $F -I$S/quill/include quill.cpp -o "$O/bin/quill" & P="$P $!"
g++ -std=c++20 $F -I$S/spdlog/include spdlog.cpp -o "$O/bin/spdlog" & P="$P $!"
g++ -std=c++17 $F -I$S/fmtlog -I$S/fmtlog/fmt/include fmtlog.cpp -o "$O/bin/fmtlog" & P="$P $!"
for x in nanolog nanodec; do g++ -std=c++17 $F -I$N $NS gen.cpp $x.cpp -o "$O/bin/$x" -lrt & P="$P $!"; done
mkdir -p "$O/ros"; cp ros/CMakeLists.txt ros/rb.cpp common.h "$O/ros/"
docker run --rm --network none -u $(id -u):$(id -g) -e HOME=/tmp -v "$O/ros:/b" ros:lyrical-ros-base bash -c '. /opt/ros/lyrical/setup.bash; cmake -S /b -B /b/build -DCMAKE_BUILD_TYPE=Release && cmake --build /b/build --target rb' > "$O/ros/build.log" 2>&1 & P="$P $!"
rust target rsbench & P="$P $!"
for p in $P; do wait $p || { echo "build failed"; exit 1; }; done; (cd "$O" && sha256sum bin/* ros/build/rb) # build `profile` before this, so that the list has it
