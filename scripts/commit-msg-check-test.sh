#!/usr/bin/env bash
# Feeds messages the commit message check must accept or reject; $1 swaps in another checker.
set -euo pipefail

check="$(realpath "${1:-$(dirname "$0")/commit-msg-check.sh}")"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
# Outside the repository, where a merge in progress would make the check accept everything
cd "$dir"
failures=0

expect() {
  local want="$1" name="$2" message="$3" got
  printf '%s\n' "$message" > "$dir/message"
  if "$check" "$dir/message" > /dev/null 2>&1; then got=accept; else got=reject; fi
  if [[ "$got" != "$want" ]]; then
    printf 'FAIL %s: expected %s, got %s\n' "$name" "$want" "$got"
    failures=$((failures + 1))
  fi
}

wrapped="The base was drawn again on every tick that moved the scale, so a kept"
long="$(printf 'x%.0s' {1..73})"

expect accept "subject only" "fix: keep the newest bar on the pixel grid"
expect accept "subject of 50 chars" "fix: $(printf 'a%.0s' {1..45})"
expect accept "wrapped body" $'fix: keep the base while a bar forms\n\n'"$wrapped"$'\nCloses #42'
expect accept "comment lines from the editor" $'docs: note the layer order\n# Please enter the commit message\n# '"$long"
expect accept "a body that mentions generated files" $'build: pin the toolchain\n\ngenerated with make docs, as before'
expect reject "no type" "keep the newest bar on the pixel grid"
expect reject "unknown type" "feature: add a thing"
expect reject "capital after the colon" "fix: Keep the newest bar"
expect reject "subject of 51 chars" "fix: $(printf 'a%.0s' {1..46})"
expect reject "subject ending in a period" "fix: keep the newest bar."
expect reject "body line over 72 chars" $'fix: keep the base\n\n'"$long"
expect reject "co-author trailer" $'fix: keep the base\n\nCo-Authored-By: A Person <a@example.invalid>'
expect reject "sign-off trailer" $'fix: keep the base\n\nSigned-off-by: A Person <a@example.invalid>'
expect reject "generated-by trailer" $'fix: keep the base\n\nGenerated-by: a tool'
expect reject "session trailer" $'fix: keep the base\n\nTool-Session: https://example.invalid/s/1'
expect reject "session link" $'fix: keep the base\n\nSee https://example.invalid/code/session_01'
expect reject "generated-with line" $'fix: keep the base\n\nGenerated with [A Tool](https://example.invalid)'
expect reject "non-ASCII subject" $'fix: keep the caf\xc3\xa9 lock'

if (( failures )); then
  exit 1
fi
echo "commit message check: every case behaves"
