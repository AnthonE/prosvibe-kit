#!/usr/bin/env bash
# The game as a web page, in dist/web, and zipped for itch.io, in dist/game.zip.
#
#   ./web.sh          small, for putting online: takes some minutes
#   ./web.sh fast     quicker and bigger, for trying
#   ./web.sh serve    fast, and then at http://localhost:8080
set -euo pipefail
cd "$(dirname "$0")"

profile=web
[[ ${1:-} == fast || ${1:-} == serve ]] && profile=release
name=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
title=$(sed -n 's/^pub const TITLE: &str = "\(.*\)";/\1/p' src/main.rs)
target=${CARGO_TARGET_DIR:-target}

# The tool that joins the game to the page has to be the very version the game
# was built with.
want=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
if [[ $(wasm-bindgen --version 2>/dev/null) != "wasm-bindgen $want" ]]; then
  echo "Getting wasm-bindgen $want, once."
  cargo install wasm-bindgen-cli --version "$want" --locked
fi
if command -v rustup > /dev/null; then
  rustup target add wasm32-unknown-unknown > /dev/null 2>&1
fi

cargo build --profile "$profile" --target wasm32-unknown-unknown
rm -rf dist && mkdir -p dist/web
wasm-bindgen --target web --no-typescript --out-dir dist/tmp --out-name game \
  "$target/wasm32-unknown-unknown/$profile/$name.wasm"
gzip -9 -n -c dist/tmp/game_bg.wasm > dist/web/game.wasm.bin
cp dist/tmp/game.js dist/web/
# The sound's own little module.
cp -r dist/tmp/snippets dist/web/
cp -r assets dist/web/
sed "s|__TITLE__|${title//&/\\&}|g" web/index.html > dist/web/index.html
rm -rf dist/tmp
python3 - <<'PY'
import pathlib, zipfile
with zipfile.ZipFile("dist/game.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for p in sorted(pathlib.Path("dist/web").rglob("*")):
        if p.is_file():
            z.write(p, p.relative_to("dist/web"))
PY
echo "dist/web is the page, dist/game.zip the same for itch.io: $(du -h dist/game.zip | cut -f1)"

if [[ ${1:-} == serve ]]; then
  echo "http://localhost:8080"
  python3 -m http.server 8080 -d dist/web
fi
