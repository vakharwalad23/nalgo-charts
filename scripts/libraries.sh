#!/bin/bash
# Builds the native libraries the Flutter package downloads, and writes their hashes into it.
# Run on a Mac with Xcode, the Android NDK and Docker. Everything ends in dist/libraries.
# With the targets of Linux or Windows named, it builds only those, which needs just Docker, and prints
# their hashes, to compare with those of a release.
set -euo pipefail

cd "$(dirname "$0")/.."
out=dist/libraries
apple=(aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
android=(aarch64-linux-android armv7-linux-androideabi x86_64-linux-android)
version=$(sed -n 's/^version: //p' packages/flutter/pubspec.yaml)

# Linked against the C library of Ubuntu 20.04, the oldest one Flutter runs on
in_docker() {
  docker build --quiet --tag nalgo-charts-libraries scripts/libraries >/dev/null
  docker run --rm --volume "$PWD:/source:ro" --volume nalgo-charts-libraries:/build \
    nalgo-charts-libraries /build.sh "$@"
  docker run --rm --volume "$PWD/$out:/out" --volume nalgo-charts-libraries:/build:ro \
    nalgo-charts-libraries sh -c 'cp /build/out/* /out/'
}

list=packages/flutter/libraries.json
write_list() {
  {
    echo '{'
    echo "  \"version\": \"$version\","
    echo '  "sha256": {'
    (cd "$out" && shasum -a 256 -- *) | awk '{ printf "%s    \"%s\": \"%s\"", sep, $2, $1; sep = ",\n" }'
    printf '\n  }\n}\n'
  } >"$list"
}

if [ $# -gt 0 ]; then
  mkdir -p "$out"
  in_docker "$@"
  for target in "$@"; do
    hash=$(shasum -a 256 "$out/nalgo_charts_ffi-$target".*)
    echo "$hash"
    if [ -f "$list" ]; then
      grep -q "${hash%% *}" "$list" || echo "$list has another hash for $target"
    fi
  done
  # An app takes a library only when the list has its hash
  [ -f "$list" ] || write_list
  exit
fi

ndk="${ANDROID_NDK_HOME:-}"
if [ -z "$ndk" ]; then
  ndk=$(find "${ANDROID_HOME:?set ANDROID_HOME or ANDROID_NDK_HOME}/ndk" -mindepth 1 -maxdepth 1 | sort -V | tail -1)
fi
clang=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)

rm -rf "$out"
mkdir -p "$out"
rustup --quiet target add "${apple[@]}" "${android[@]}"
cargo fetch --locked --quiet
flags=$(scripts/rust-flags.sh)

on_this_mac() {
  local args=()
  for target in "${apple[@]}" "${android[@]}"; do
    args+=(--target "$target")
  done
  # The oldest systems Flutter runs on. Apple libraries hold their own name, which an app replaces by
  # a longer one, and Android pages may be of 16 KB
  local named="-Clink-arg=-Wl,-install_name,@rpath/libnalgo_charts_ffi.dylib"
  export IPHONEOS_DEPLOYMENT_TARGET=13.0 MACOSX_DEPLOYMENT_TARGET=10.15
  for target in "${apple[@]}"; do
    export "CARGO_TARGET_$(name "$target")_RUSTFLAGS=$flags $named -Clink-arg=-Wl,-headerpad_max_install_names"
  done
  for target in "${android[@]}"; do
    export "CARGO_TARGET_$(name "$target")_RUSTFLAGS=$flags -Clink-arg=-Wl,-z,max-page-size=16384"
    export "CARGO_TARGET_$(name "$target")_LINKER=$clang/${target/armv7-/armv7a-}21-clang"
  done
  cargo build --quiet --release --locked -p nalgo-charts-ffi --lib --target-dir target/libraries \
    "${args[@]}"
  for target in "${apple[@]}"; do
    keep "target/libraries/$target" "$target" libnalgo_charts_ffi.dylib
  done
  for target in "${android[@]}"; do
    keep "target/libraries/$target" "$target" libnalgo_charts_ffi.so
  done
}

name() {
  echo "$1" | tr 'a-z-' 'A-Z_'
}

keep() {
  cp "$1/release/$3" "$out/nalgo_charts_ffi-$2.${3##*.}"
}

on_this_mac &
mac=$!
in_docker
wait "$mac"

if grep -rlaE '/Users/|/home/|/root/|\.cargo/registry' "$out"; then
  echo "these libraries name folders of this machine" >&2
  exit 1
fi
node scripts/android-pages.mjs "$out"

write_list
ls -l "$out" | awk 'NR > 1 { print $5, $9 }'
