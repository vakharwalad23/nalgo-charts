#!/bin/bash
# Builds the driver with the tools of the Android SDK alone, into build/driver-android.apk.
set -euo pipefail
cd "$(dirname "$0")"
root=$(cd ../../.. && pwd)
tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$ANDROID_HOME"/platforms/* | sort -V | tail -1)/android.jar
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac -nowarn -Xlint:-options -source 11 -target 11 -classpath "$jar" -d "$work/classes" src/*.java
"$tools/d8" --min-api 24 --lib "$jar" --output "$work" $(find "$work/classes" -name '*.class')
"$tools/aapt2" link -o "$work/driver.apk" --manifest AndroidManifest.xml -I "$jar"
(cd "$work" && zip -q driver.apk classes.dex)
"$tools/zipalign" -f 4 "$work/driver.apk" "$work/aligned.apk"
key="$root/build/driver.keystore"
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android \
  -alias driver -dname CN=Driver -keyalg RSA -validity 10000 2>/dev/null
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$root/build/driver-android.apk" \
  "$work/aligned.apk"
