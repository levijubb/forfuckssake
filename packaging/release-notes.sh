#!/bin/sh
# Prints one version's section of CHANGELOG.md. Fails if it is missing or empty.
# Usage: release-notes.sh VERSION
set -eu
notes=$(awk -v heading="## [$1]" '
  index($0, heading) == 1 { on = 1; next }
  /^## / || /^\[.*\]: / { on = 0 }
  on' CHANGELOG.md)
if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
  echo "CHANGELOG.md has no notes for $1" >&2
  exit 1
fi
printf '%s\n' "$notes"
