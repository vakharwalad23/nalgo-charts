#!/usr/bin/env bash
# Checks one commit message against docs/rules/git.md; the commit-msg and pre-push hooks run it.
set -euo pipefail

file="${1:?usage: commit-msg-check.sh <message-file> [label]}"
label="${2:-commit-msg}"

# Git itself makes the merge commit message when a merge is being concluded
if git_dir="$(git rev-parse --git-dir 2>/dev/null)" && [[ -f "$git_dir/MERGE_HEAD" ]]; then
  exit 0
fi

# Git drops comment lines and surrounding blank lines when it records the message
message="$(git stripspace --strip-comments < "$file")"
subject="${message%%$'\n'*}"
body=""
if [[ "$message" == *$'\n'* ]]; then
  body="${message#*$'\n'}"
fi

problems=()
if ! [[ "$subject" =~ ^(feat|fix|refactor|perf|build|docs|style|chore|test):\ [a-z0-9] ]]; then
  problems+=("subject must be '<type>: <subject>' with a lowercase start: $subject")
fi
if (( ${#subject} > 50 )); then
  problems+=("subject is ${#subject} chars, the limit is 50: $subject")
fi
if [[ "$subject" == *. ]]; then
  problems+=("subject ends with a period: $subject")
fi
while IFS= read -r line; do
  if (( ${#line} > 72 )); then
    problems+=("body line is ${#line} chars, wrap at 72: $line")
  fi
done <<< "$body"
if printf '%s\n' "$message" \
  | grep -qiE '^(co-authored-by|signed-off-by|[a-z-]*generated[a-z-]*|[a-z-]*session[a-z-]*):'; then
  problems+=("attribution or session trailer")
fi
if printf '%s\n' "$message" | grep -qiE '^[^a-z0-9]*(generated|created|written|made) (with|by) (\[|.*https?://)'; then
  problems+=("generated-with line")
fi
if printf '%s\n' "$message" | grep -qiE 'https?://[^ ]*/(code/)?(session|share|chat)[/_-]'; then
  problems+=("session link")
fi
if printf '%s\n' "$message" | LC_ALL=C grep -q '[^[:print:][:space:]]'; then
  problems+=("non-ASCII bytes")
fi

if (( ${#problems[@]} )); then
  for problem in "${problems[@]}"; do
    printf '%s: %s\n' "$label" "$problem" >&2
  done
  exit 1
fi
