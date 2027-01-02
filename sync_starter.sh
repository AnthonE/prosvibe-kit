#!/usr/bin/env bash
# The starter, from here to the repository people copy it from:
#   ./sync_starter.sh [../prosvibe-starter]
# It is written here, in starter/, beside the plugins it is tested with. Commit and
# push in the other one yourself.
set -euo pipefail
cd "$(dirname "$0")"
to=${1:-../prosvibe-starter}
[[ -d $to/.git ]] || { echo "no clone of prosvibe-starter at $to"; exit 1; }
git diff --quiet HEAD -- starter || { echo "commit starter/ first"; exit 1; }
git -C "$to" rm -rq --cached .
find "$to" -mindepth 1 -maxdepth 1 ! -name .git ! -name target ! -name dist -exec rm -r {} +
git archive HEAD:starter | tar x -C "$to"
git -C "$to" add -A
git -C "$to" status --short
