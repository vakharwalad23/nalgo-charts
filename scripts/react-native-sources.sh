#!/bin/bash
# Copies what the React Native package shares with the web package: everything about a chart that
# knows no platform.
set -euo pipefail
cd "$(dirname "$0")/.."
to=packages/react_native
shared=(base bars calls drawings events follow indicators look options part plugins settings shapes
  summary theme timeframe trading)
for name in "${shared[@]}"; do
  cp "packages/web/src/$name.ts" "$to/src/"
done
mkdir -p "$to/wasm"
cp "$to/locale.mjs" crates/nalgo-charts-ffi/web/{locale,nalgo_chart}.d.mts "$to/wasm/"
cp crates/nalgo-charts-indicators/examples/built_ins.d.mts "$to/wasm/"
cargo run -q -p nalgo-charts-indicators --example built_ins --locked >"$to/wasm/built_ins.mjs"
cp LICENSE NOTICE "$to/"
