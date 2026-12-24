#!/bin/bash
# dk.sh CMD... : run in the ROS image as this user; /b = this folder, /t = $T (a tmpfs folder)
exec docker run --rm --network none --shm-size 2g -u $(id -u):$(id -g) -e HOME=/tmp -e ROS_LOG_DIR=/tmp/log -v /data/build/logcmp/bench/ros:/b -v ${T:-/dev/shm}:/t ros:lyrical-ros-base bash -c ". /opt/ros/lyrical/setup.bash; $*"
