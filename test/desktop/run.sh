#!/bin/bash
# Runs the whole list of steps in the example as an app for this computer: run.sh macos|windows|linux
# It opens one window. Pictures end in build/shots/<system>. The library is the one of dist/libraries.
set -euo pipefail
cd "$(dirname "$0")/../.."
system=$1

rm -rf build/desktop
mkdir -p build/desktop "build/shots/$system"
(cd build/desktop && flutter create . --project-name nalgo_charts_desktop \
  --org io.github.vakharwalad23 --platforms "$system" --empty >/dev/null)
rm -rf build/desktop/lib
cp -R packages/flutter_ui/example/lib build/desktop/lib
mkdir build/desktop/integration_test
cp test/desktop/steps_test.dart build/desktop/integration_test/
sed -e 's#^name: .*#name: nalgo_charts_desktop#' \
  -e 's#path: \.\./\.\./flutter#path: ../../packages/flutter#' \
  -e 's#path: \.\./$#path: ../../packages/flutter_ui#' \
  packages/flutter_ui/example/pubspec.yaml >build/desktop/pubspec.yaml
cat >>build/desktop/pubspec.yaml <<'YAML'
hooks:
  user_defines:
    nalgo_charts:
      libraries: ../../dist/libraries/
YAML

# Dart on Windows wants its own kind of paths
here=$(pwd -W 2>/dev/null || pwd)
cd build/desktop
flutter pub add 'dev:integration_test:{"sdk":"flutter"}' 'dev:flutter_test:{"sdk":"flutter"}' >/dev/null
if [ "$system" = macos ]; then
  # In its sandbox the app could not write the pictures
  for file in macos/Runner/*.entitlements; do
    /usr/libexec/PlistBuddy -c 'Set :com.apple.security.app-sandbox false' "$file"
  done
fi
flutter test integration_test -d "$system" \
  --dart-define="STEPS=$here/test/devices/flutter.json" --dart-define="OUT=$here/build/shots/$system"
