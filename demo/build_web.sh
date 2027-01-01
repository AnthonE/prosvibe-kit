#!/usr/bin/env bash
# The demo's page into target/web: everything a host needs, and nothing else.
#   demo/build_web.sh          small, a few minutes
#   FAST=1 demo/build_web.sh   quick, for looking
#   FEATURES=compare …         with Bevy's own audio, for check.mjs gaps
set -euo pipefail
cd "$(dirname "$0")/.."
t=${CARGO_TARGET_DIR:-target}
profile=web
[[ -n ${FAST:-} ]] && profile=release
cargo build --profile $profile --target wasm32-unknown-unknown -p demo --features "${FEATURES:-}"
rm -rf "$t/web" "$t/web-build" && mkdir -p "$t/web"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir "$t/web-build" --out-name demo "$t/wasm32-unknown-unknown/$profile/demo.wasm"
wasm=$t/web-build/demo_bg.wasm
if [[ -z ${FAST:-} ]] && command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue "$wasm" -o "$wasm.small"
  mv "$wasm.small" "$wasm"
fi
# Gzipped here and unpacked by the page (index.html).
gzip -9 -n -c "$wasm" > "$t/web/demo.wasm.bin"
cp -r "$t/web-build/demo.js" "$t/web-build/snippets" demo/web/. "$t/web/"
mkdir "$t/web/assets" && cp demo/assets/*.wav "$t/web/assets/"
echo "the module: $(stat -c %s "$wasm") bytes, $(stat -c %s "$t/web/demo.wasm.bin") to download"
du -sh "$t/web"
