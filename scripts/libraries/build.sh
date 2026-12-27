#!/bin/bash
# Runs in the container: builds into the volume at /build, which keeps the toolchain and crates too.
# Every library, or those of the targets named.
set -euo pipefail

export CARGO_HOME=/build/cargo RUSTUP_HOME=/build/rustup CARGO_TARGET_DIR=/build/target
targets=(aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu x86_64-pc-windows-gnu)
[ $# -eq 0 ] || targets=("$@")

cd /source
rustup toolchain install "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" \
  --profile minimal --no-self-update >/dev/null 2>&1
rustup --quiet target add "${targets[@]}"
cargo fetch --locked --quiet
flags=$(scripts/rust-flags.sh)
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS=$flags
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS=$flags
# Without the time in it, the same source gives the same file
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="$flags -Lnative=/windows -Clink-arg=-Wl,--no-insert-timestamp"

args=()
for target in "${targets[@]}"; do
  args+=(--target "$target")
done
cargo build --quiet --release --locked -p nalgo-charts-ffi --lib "${args[@]}"

rm -rf /build/out
mkdir /build/out
for target in "${targets[@]}"; do
  case $target in
    *windows*) file=nalgo_charts_ffi.dll ;;
    *) file=libnalgo_charts_ffi.so ;;
  esac
  cp "$CARGO_TARGET_DIR/$target/release/$file" "/build/out/nalgo_charts_ffi-$target.${file##*.}"
done

# Windows refuses a library that looks for a function in the wrong DLL, and no test here runs on Windows
library=/build/out/nalgo_charts_ffi-x86_64-pc-windows-gnu.dll
if [ -f "$library" ] && x86_64-w64-mingw32-objdump -p "$library" |
  awk '/DLL Name:/ { dll = tolower($3) } /WaitOnAddress|WakeByAddress/ && dll == "kernel32.dll" { bad = 1 } END { exit !bad }'; then
  echo "the Windows library looks for WaitOnAddress in kernel32.dll" >&2
  exit 1
fi

# Runs each Linux library, the one of the other processor through Docker's emulation
for cpu in aarch64 x86_64; do
  library="/build/out/nalgo_charts_ffi-$cpu-unknown-linux-gnu.so"
  [ -f "$library" ] || continue
  mkdir -p "/build/smoke/$cpu"
  cp "$library" "/build/smoke/$cpu/libnalgo_charts_ffi.so"
  "$cpu-linux-gnu-gcc" /smoke.c -o "/build/smoke/$cpu/smoke" -L"/build/smoke/$cpu" \
    -lnalgo_charts_ffi -lm
  loader=(/lib/ld-linux-*.so.*)
  roots="/usr/$cpu-linux-gnu/lib:/lib/$cpu-linux-gnu:/build/smoke/$cpu"
  [ "$cpu" = "$(uname -m)" ] || loader=("/usr/$cpu-linux-gnu"/lib/ld-linux-*.so.*)
  echo "$cpu: $("${loader[0]}" --library-path "$roots" "/build/smoke/$cpu/smoke")"
done
