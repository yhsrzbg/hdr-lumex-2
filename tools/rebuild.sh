#!/usr/bin/env bash
# Exercise the corresponding source without a pre-existing Cargo or media cache.
set -euo pipefail
work=$(mktemp -d "$PWD/.build/rc.XXXXXX")
trap 'rm -rf "$work"' EXIT
python3 -m zipfile -e out/*-source.zip "$work/source"
cmp assets/icon.png "$work/source/assets/icon.png"
cmp src/timelines.rs "$work/source/src/timelines.rs"
cd "$work/source"
mkdir "$work/cargo"
export CARGO_HOME="$work/cargo" CARGO_NET_OFFLINE=true MEDIA_CACHE_HIT=false JOBS=3
if [[ "$RUNNER_OS" == Windows ]]; then
  export CARGO_HOME="$(cygpath -m "$CARGO_HOME")"
fi
bash tools/ci.sh
