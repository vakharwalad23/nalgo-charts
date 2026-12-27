#!/bin/bash
# Puts the libraries of dist/libraries into the React Native package, in the shapes Xcode and Gradle
# take, and writes the hashes the builds of an app compare them with.
set -euo pipefail

cd "$(dirname "$0")/.."
from=dist/libraries/nalgo_charts_ffi
package=packages/react_native
name=NalgoChartsEngine
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A dynamic library alone is not allowed in an iOS app, a framework is
framework() {
  local folder="$work/$1/$name.framework"
  mkdir -p "$folder"
  lipo -create "${@:3}" -output "$folder/$name"
  install_name_tool -id "@rpath/$name.framework/$name" "$folder/$name" 2>/dev/null
  cat >"$folder/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>io.github.vakharwalad23.$name</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleShortVersionString</key><string>$(node -p "require('./$package/package.json').version")</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleSupportedPlatforms</key><array><string>$2</string></array>
  <key>MinimumOSVersion</key><string>13.0</string>
</dict>
</plist>
END
  codesign --force --sign - --timestamp=none "$folder" 2>/dev/null
}

framework device iPhoneOS "$from-aarch64-apple-ios.dylib"
framework simulator iPhoneSimulator "$from-aarch64-apple-ios-sim.dylib" "$from-x86_64-apple-ios.dylib"
rm -rf "$package/ios/$name.xcframework" "$package/android/src/main/jniLibs"
xcodebuild -create-xcframework -framework "$work/device/$name.framework" \
  -framework "$work/simulator/$name.framework" -output "$package/ios/$name.xcframework" >/dev/null

keep() {
  mkdir -p "$package/android/src/main/jniLibs/$1"
  cp "$from-$2.so" "$package/android/src/main/jniLibs/$1/libnalgo_charts_ffi.so"
}
keep arm64-v8a aarch64-linux-android
keep armeabi-v7a armv7-linux-androideabi
keep x86_64 x86_64-linux-android

cd "$package"
find ios/$name.xcframework android/src/main/jniLibs -type f -print0 | sort -z | xargs -0 shasum -a 256 |
  node -e '
    const lines = require("fs").readFileSync(0, "utf8").trim().split("\n")
    const sha256 = Object.fromEntries(lines.map((line) => line.split("  ").reverse()))
    console.log(JSON.stringify({ sha256 }, null, 2))' >libraries.json
