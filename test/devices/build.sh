#!/bin/bash
# Builds the three example apps for iOS simulators and for Android phones, into build/.
# Set ANDROID_HOME, and run `make libraries` before when the engine changed.
set -euo pipefail
cd "$(dirname "$0")/../.."
make react-native-apps phone-app >build/device-apps.log 2>&1 || { tail -20 build/device-apps.log; exit 1; }
(cd build/phone && flutter build ios --simulator --debug >../flutter-ios.log 2>&1) ||
  { tail -20 build/flutter-ios.log; exit 1; }
(cd build/phone && flutter build apk --release --target-platform android-arm64 >../flutter-android.log 2>&1) ||
  { tail -20 build/flutter-android.log; exit 1; }
for system in ios android; do
  (for kind in plain expo; do
    scripts/react-native-build.sh "$kind" "$system" "$([ "$system" = ios ] || echo arm64-v8a)"
  done) &
  jobs[${#jobs[@]}]=$!
done
for job in "${jobs[@]}"; do wait "$job"; done
