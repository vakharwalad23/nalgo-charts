#!/bin/bash
# Runs a list of steps on an app in an iOS simulator: ios.sh <simulator> <app folder> <steps> <out>
set -euo pipefail
cd "$(dirname "$0")/../.."
device=$1 app=$2 steps=$(realpath "$3") out=$4
mkdir -p "$out"
id=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app/Info.plist")
xcrun simctl bootstatus "$device" -b >/dev/null
# What an earlier run saved must not help or hurt this one
xcrun simctl uninstall "$device" "$id" 2>/dev/null || true
xcrun simctl install "$device" "$app"
if [ -z "$(ls build/driver-ios/Build/Products/*.xctestrun 2>/dev/null)" ] ||
  [ test/devices/ios/Driver/Driver.swift -nt build/driver-ios/Build/Products ]; then
  xcodebuild build-for-testing -project test/devices/ios/Driver.xcodeproj -scheme Driver \
    -destination "id=$device" -derivedDataPath build/driver-ios >build/driver-ios.log 2>&1 ||
    { grep error: build/driver-ios.log; exit 1; }
  touch build/driver-ios/Build/Products
fi
run=$(ls build/driver-ios/Build/Products/*.xctestrun)
rm -rf "$out/result.xcresult" "$out/look"
while sleep 0.3; do
  [ -f "$out/look" ] || continue
  xcrun simctl ui "$device" appearance "$(cat "$out/look")" && rm "$out/look"
done &
looks=$!
trap 'kill $looks' EXIT
TEST_RUNNER_APP=$id TEST_RUNNER_STEPS=$steps TEST_RUNNER_OUT=$(realpath "$out") \
  xcodebuild test-without-building -xctestrun "$run" -destination "id=$device" \
  -resultBundlePath "$out/result.xcresult" >"$out/log.txt" 2>&1 ||
  { grep -E "error:|^step" "$out/log.txt" | tail -5; exit 1; }
