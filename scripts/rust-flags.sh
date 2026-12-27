#!/bin/bash
# Prints the compiler flags of what is published. Panic texts name source files, and these keep the
# folders of whoever builds out of them.
set -euo pipefail

cargo_home="${CARGO_HOME:-$HOME/.cargo}"
flags="--remap-path-prefix=$(rustc --print sysroot)/lib/rustlib/src/rust=/rust"
for registry in "$cargo_home"/registry/src/*/; do
  flags+=" --remap-path-prefix=${registry%/}=/crates"
done
echo "$flags --remap-path-prefix=$(pwd)=/source"
