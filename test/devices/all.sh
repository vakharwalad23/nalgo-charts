#!/bin/bash
# Runs the whole list of steps for each example app on every device named, all devices at once:
# all.sh <simulator id or adb serial>...
# APPS="flutter plain expo" picks the apps. Pictures and logs end in build/shots/<device>/<app>.
set -uo pipefail
cd "$(dirname "$0")/../.."
[ $# -gt 0 ] || { echo "name a simulator (xcrun simctl list) or an Android device (adb devices)" >&2; exit 2; }

try() {
  local device=$1 app=$2 steps=test/devices/react-native.json run built
  local rn=build/react-native/$app out=build/shots/$1/$2
  if [[ $device =~ ^[0-9A-F]{8}-([0-9A-F]{4}-){3}[0-9A-F]{12}$ ]]; then
    run=test/devices/ios.sh
    built=$(ls -d "$rn"/build-ios/Build/Products/Release-iphonesimulator/*.app 2>/dev/null)
    [ "$app" = flutter ] && built=build/phone/build/ios/iphonesimulator/Runner.app
  else
    run=test/devices/android.sh
    built=$rn/android/app/build/outputs/apk/release/app-release.apk
    [ "$app" = flutter ] && built=build/phone/build/app/outputs/flutter-apk/app-release.apk
  fi
  [ "$app" = flutter ] && steps=test/devices/flutter.json
  rm -rf "$out" && mkdir -p "$out"
  if "$run" "$device" "$built" "$steps" "$out" >"$out/run.txt" 2>&1; then
    echo "passed  $device  $app"
  else
    echo "FAILED  $device  $app: $(grep -E 'failed:|error:' "$out/run.txt" | head -1 | cut -c1-300)"
    return 1
  fi
}

jobs=()
for device in "$@"; do
  (failed=0; for app in ${APPS:-flutter plain expo}; do try "$device" "$app" || failed=1; done; exit $failed) &
  jobs+=($!)
done
failed=0
for job in "${jobs[@]}"; do wait "$job" || failed=1; done
exit $failed
