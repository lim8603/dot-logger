#!/bin/bash
# in the container: topic.sh RATE SECONDS : publisher process -> ros2 bag record (default options, mcap) -> file
set -m; . /opt/ros/lyrical/setup.bash; D=/t/bag.$1; echo '/m: {reliability: reliable, history: keep_last, depth: 1000}' > /tmp/q.yaml
ros2 bag record -s mcap -o $D --qos-profile-overrides-path /tmp/q.yaml --topics /m > /tmp/rec.log 2>&1 & R=$!
sleep 2; /b/build/pub $1 $2; kill -INT $R; for i in $(seq 250); do kill -0 $R 2>/dev/null || break; sleep 0.1; done; kill -KILL $R 2>/dev/null; wait $R 2>/dev/null
python3 - $D <<'P'
import sys,yaml,json; m=yaml.safe_load(open(sys.argv[1]+'/metadata.yaml'))['rosbag2_bagfile_information']; print(json.dumps({"recorded":m['message_count']}))
P
grep -iE 'lost|drop|error' /tmp/rec.log | tail -3; rm -rf $D
