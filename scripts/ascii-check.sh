#!/usr/bin/env bash
# Fails when any tracked or staged text file contains a byte outside 7-bit ASCII.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

binary_globs=(
  ':!:*.png' ':!:*.jpg' ':!:*.jpeg' ':!:*.gif' ':!:*.webp' ':!:*.ico' ':!:*.pdf' ':!:*.zip'
  ':!:*.gz' ':!:*.woff' ':!:*.woff2' ':!:*.ttf' ':!:*.otf' ':!:*.parquet' ':!:*.mp4'
)

report="$(
  { git ls-files -z -- . "${binary_globs[@]}"; git diff --cached --name-only -z --diff-filter=AM -- . "${binary_globs[@]}"; } \
  | sort -zu \
  | xargs -0 -r perl -ne 'while (/([^\x00-\x7F]+)/g) { printf("%s:%d: non-ASCII bytes [%s]\n", $ARGV, $., unpack("H*", $1)); } close ARGV if eof;' \
  || true
)"

names="$(git ls-files | LC_ALL=C grep -n '[^ -~]' || true)"

if [[ -n "$report" || -n "$names" ]]; then
  [[ -n "$report" ]] && printf '%s\n' "$report"
  [[ -n "$names" ]] && printf 'non-ASCII file name: %s\n' "$names"
  exit 1
fi
