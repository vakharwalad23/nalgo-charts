#!/bin/bash
# Makes an Android emulator in build/, starts it without a window and waits until it is ready:
# emulator.sh <name> <port> <system image> [device]
set -euo pipefail
cd "$(dirname "$0")/../.."
export ANDROID_HOME=$PWD/build/android-sdk ANDROID_AVD_HOME=$PWD/build/avd
export ANDROID_USER_HOME=$PWD/build/android-user
name=$1 port=$2 image=$3 device=${4:-pixel_9}
adb="$ANDROID_HOME/platform-tools/adb -s emulator-$port"
mkdir -p "$ANDROID_AVD_HOME" "$ANDROID_USER_HOME"
[ -f "$ANDROID_AVD_HOME/$name.ini" ] ||
  echo no | "$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" --silent create avd -n "$name" \
    -k "$image" -d "$device" >/dev/null
nohup "$ANDROID_HOME/emulator/emulator" -avd "$name" -port "$port" -no-window -no-audio \
  -no-boot-anim -no-snapshot -gpu host >"build/$name.log" 2>&1 &
for _ in $(seq 90); do
  if [ "$($adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then
    for scale in window_animation transition_animation animator_duration; do
      $adb shell settings put global "${scale}_scale" 0
    done
    exit 0
  fi
  kill -0 $! 2>/dev/null || break
  sleep 1
done
tail -5 "build/$name.log" >&2
exit 1
