#!/bin/bash
# Makes an example app of the React Native package in build/react-native, with the packed package
# installed as a user would: react-native-app.sh plain|expo
set -euo pipefail
cd "$(dirname "$0")/.."
kind=$1
root=$PWD
example=packages/react_native/example
app=build/react-native/$kind
name=NalgoChartsExample
id=io.github.vakharwalad23.nalgocharts.example
native=$(node -p "require('./$example/$kind/package.json').dependencies['react-native']")

mkdir -p "$app"
if [ "$kind" = plain ] && [ ! -d "$app/ios" ]; then
  # The folders of Xcode and Gradle come from React Native's own template
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  (cd "$work" && npx --yes @react-native-community/cli@21.1.2 init $name --version "$native" \
    --package-name $id --skip-install --skip-git-init >/dev/null)
  mv "$work/$name/ios" "$work/$name/android" "$app/"
  # There is no engine for 32-bit x86
  sed -i.bak 's/^reactNativeArchitectures=.*/reactNativeArchitectures=arm64-v8a,armeabi-v7a,x86_64/' \
    "$app/android/gradle.properties"
  sed -i.bak "s/PRODUCT_BUNDLE_IDENTIFIER = .*/PRODUCT_BUNDLE_IDENTIFIER = $id;/" \
    "$app/ios/$name.xcodeproj/project.pbxproj"
  # The template keeps an iPhone upright
  for way in Left Right; do
    /usr/libexec/PlistBuddy -c "Add :UISupportedInterfaceOrientations: string UIInterfaceOrientationLandscape$way" \
      "$app/ios/$name/Info.plist"
  done
fi
cp "$example"/*.ts "$example"/*.tsx "$example/$kind"/* "$app/"
cd "$app"
npm install --no-audit --no-fund --no-package-lock --install-links \
  "$root/dist/nalgo-charts-react-native.tgz"
if [ "$kind" = expo ]; then
  npx expo prebuild --no-install --clean
fi
