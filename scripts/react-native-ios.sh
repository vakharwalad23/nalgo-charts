#!/bin/bash
# Builds the app of a React Native project as a release for iOS simulators and prints where it is:
# react-native-ios.sh <project> <log>
set -euo pipefail
app=$(cd "$1" && pwd) log=$2
cd "$app/ios"
pod install >"$log" 2>&1 || { tail -20 "$log"; exit 1; }
workspace=$(ls -d ./*.xcworkspace)
xcodebuild -workspace "$workspace" -scheme "$(basename "$workspace" .xcworkspace)" \
  -configuration Release -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
  -derivedDataPath "$app/build-ios" ARCHS=arm64 COMPILER_INDEX_STORE_ENABLE=NO -quiet build \
  >"$log" 2>&1 || { grep -E 'rror:' "$log" | head -20; exit 1; }
ls -d "$app"/build-ios/Build/Products/Release-iphonesimulator/*.app
