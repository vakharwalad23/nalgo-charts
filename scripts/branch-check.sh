#!/usr/bin/env bash
# Checks a branch name and every commit message it adds to main; the pre-push hook and CI run it.
set -euo pipefail

branch="${1:?usage: branch-check.sh <branch> [head] [base]}"
head="${2:-HEAD}"
base="${3:-origin/main}"

cd "$(git rev-parse --show-toplevel)"
status=0

if ! [[ "$branch" =~ ^(feat|fix|refactor|perf|build|docs|style|chore|test)/[a-z0-9]+(-[a-z0-9]+)*$ ]]; then
  printf 'branch: %s must be <type>/<what-it-does> in lowercase kebab-case\n' "$branch" >&2
  status=1
fi

message="$(mktemp)"
trap 'rm -f "$message"' EXIT
for sha in $(git rev-list --no-merges "$base..$head"); do
  git log -1 --format=%B "$sha" > "$message"
  scripts/commit-msg-check.sh "$message" "$sha" || status=1
done

exit "$status"
