#!/usr/bin/env bash
# The two demo pages into target/web: index.html (effects and sound) and
# yard.html (weathered boxes). Serve that folder over http.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p demo
t=${CARGO_TARGET_DIR:-target}
rm -rf "$t/web" && mkdir -p "$t/web"
for bin in demo yard; do
  wasm-bindgen --target web --no-typescript --remove-name-section --out-dir "$t/web" --out-name $bin "$t/wasm32-unknown-unknown/release/$bin.wasm"
done
cp -r demo/web/. demo/assets "$t/web/"
sed "s/demo\.js/yard.js/; s/<title>.*</<title>Weathered</" demo/web/index.html > "$t/web/yard.html"
ls -l "$t/web"
