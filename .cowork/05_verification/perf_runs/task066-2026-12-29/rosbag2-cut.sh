. /opt/ros/lyrical/setup.bash; export HOME=/tmp ROS_LOG_DIR=/tmp/log
/b/build/rb pace 20000 /r/cut crc 0 | grep -o '"found":[0-9]*'; F=$(ls /r/cut/*.mcap); S=$(stat -c %s $F); truncate -s $((S*2/3)) $F; rm /r/cut/metadata.yaml; ls /r/cut
ros2 bag reindex -s mcap /r/cut 2>&1 | tail -5; echo "reindex exit ${PIPESTATUS[0]}"; ls -la /r/cut | tail -2; ros2 bag info /r/cut 2>&1 | grep -E "Messages|Duration|Error|error"
python3 - <<'P'
import rosbag2_py as r
x = r.SequentialReader(); x.open(r.StorageOptions(uri="/r/cut", storage_id="mcap"), r.ConverterOptions("cdr", "cdr")); n = 0
while x.has_next(): x.read_next_ext(); n += 1
print("read", n)
P
