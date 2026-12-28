. /opt/ros/lyrical/setup.bash; export HOME=/tmp ROS_LOG_DIR=/tmp/log
echo "== 가득 찬 디스크"; T=$(stat -f -c %T /t); K=$(df -k --output=size /t | tail -1 | tr -d ' '); echo "fs $T size ${K}K"; [ "$T" = tmpfs ] && [ "$K" -le 40000 ] || { echo refuse; exit 9; }
/b/build/rb pace 100000 /t/full crc 0 > /tmp/o 2> /tmp/e; echo "exit $?"; cut -c1-300 /tmp/o; echo "stderr:"; tail -c 600 /tmp/e; ls -la /t/full 2>/dev/null; df -k /t | tail -1
echo "== 잘린 파일"; /b/build/rb pace 20000 /r/cut crc 0 | cut -c1-200; F=$(ls /r/cut/*.mcap); S=$(stat -c %s $F); echo "whole $S"; truncate -s $((S*2/3)) $F
cat > /tmp/read.py <<'P'
import sys, rosbag2_py as r
x = r.SequentialReader(); x.open(r.StorageOptions(uri=sys.argv[1], storage_id="mcap"), r.ConverterOptions("cdr", "cdr")); n = 0
try:
    while x.has_next(): x.read_next(); n += 1
except Exception as e: print("raised", type(e).__name__, str(e)[:200])
print("read", n)
P
echo "-- 폴더(metadata.yaml 있음)"; python3 /tmp/read.py /r/cut 2>&1 | tail -4
echo "-- metadata.yaml 없음(강제 종료처럼)"; mv /r/cut/metadata.yaml /tmp/; python3 /tmp/read.py /r/cut 2>&1 | tail -4
echo "-- reindex"; ros2 bag reindex /r/cut mcap 2>&1 | tail -4; python3 /tmp/read.py /r/cut 2>&1 | tail -3
