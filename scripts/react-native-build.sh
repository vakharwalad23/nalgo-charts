#!/bin/bash
# Builds an example app made by `make react-native-apps` as a release, for simulators or as an APK:
# react-native-build.sh plain|expo ios|android [abi]
set -euo pipefail
cd "$(dirname "$0")/.."
app=$PWD/build/react-native/$1
log=$app/build-$2.log
example=packages/react_native/example
cp "$example"/*.ts "$example"/*.tsx "$example/$1"/* "$app/"
npm install --prefix "$app" --no-audit --no-fund --no-package-lock --install-links --silent \
  "$PWD/dist/nalgo-charts-react-native.tgz"
if [ "$2" = ios ]; then
  cd "$app/ios"
  pod install >"$log" 2>&1 || { tail -20 "$log"; exit 1; }
  workspace=$(ls -d ./*.xcworkspace)
  xcodebuild -workspace "$workspace" -scheme "$(basename "$workspace" .xcworkspace)" \
    -configuration Release -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
    -derivedDataPath "$app/build-ios" ARCHS=arm64 COMPILER_INDEX_STORE_ENABLE=NO -quiet build \
    >"$log" 2>&1 || { grep -E 'rror:' "$log" | head -20; exit 1; }
  ls -d "$app"/build-ios/Build/Products/Release-iphonesimulator/*.app
else
  cd "$app/android"
  # The 512 MB for classes in React Native's template run out when one daemon builds both apps
  ./gradlew -Dorg.gradle.jvmargs="-Xmx4g -XX:MaxMetaspaceSize=2g" assembleRelease ${3:+-PreactNativeArchitectures=$3} >"$log" 2>&1 ||
    { grep -E 'error:|FAILED|went wrong' -A 5 "$log" | cut -c1-400 | head -40; exit 1; }
  ls "$app"/android/app/build/outputs/apk/release/*.apk
fi
