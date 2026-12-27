#!/bin/bash
# Runs a list of steps on an app on an Android device: android.sh <serial> <apk> <steps> <out>
set -euo pipefail
cd "$(dirname "$0")/../.."
serial=$1 apk=$2 steps=$3 out=$4
sdk=${ANDROID_HOME:-$PWD/build/android-sdk}
adb="$sdk/platform-tools/adb -s $serial"
driver=io.github.vakharwalad23.nalgocharts.driver
folder=/sdcard/Android/data/$driver/files
mkdir -p "$out"
if [ test/devices/android/src/Driver.java -nt build/driver-android.apk ]; then
  test/devices/android/build.sh
fi
app=$("$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)/aapt2" dump packagename "$apk")
# What an earlier run saved must not help or hurt this one
$adb uninstall "$app" >/dev/null 2>&1 || true
$adb install -r -t "$apk" >/dev/null
$adb install -r -t build/driver-android.apk >/dev/null
$adb shell am force-stop "$app"
$adb shell "rm -rf $folder; mkdir -p $folder"
$adb push "$steps" /data/local/tmp/steps.json >/dev/null
$adb shell chmod 644 /data/local/tmp/steps.json
$adb logcat -c || true
$adb shell am instrument -w -e app "$app" -e steps /data/local/tmp/steps.json "$driver/.Driver" \
  >"$out/log.txt" 2>&1
$adb logcat -d >"$out/logcat.txt"
$adb pull "$folder/." "$out" >/dev/null 2>&1 || true
grep -q '^passed' "$out/log.txt" || {
  tail -5 "$out/log.txt"
  grep -E 'FATAL|AndroidRuntime|ReactNativeJS|DEBUG   :' "$out/logcat.txt" | tail -20
  exit 1
}
