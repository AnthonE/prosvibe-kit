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
# No wasm-opt: it took 0.1% off the download, and Ubuntu's (108) breaks the
# module's function table.
# Gzipped here and unpacked by the page (index.html).
gzip -9 -n -c "$wasm" > "$t/web/demo.wasm.bin"
cp -r "$t/web-build/demo.js" "$t/web-build/snippets" demo/web/. "$t/web/"
mkdir "$t/web/assets" && cp demo/assets/*.wav "$t/web/assets/"
# The sounds: the page plays the mp3s, and there is a zip of each to take away.
mkdir "$t/web/sounds" && cp -r sounds/mp3 sounds/sounds.json "$t/web/sounds/"
for f in ogg mp3; do
  python3 - "$t/web/sounds-$f.zip" $f <<'PY'
import pathlib, sys, zipfile
out, fmt = sys.argv[1:]
with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
    z.write("sounds/LICENSE", "sounds/LICENSE.txt")
    z.write("sounds/README.md", "sounds/README.md")
    z.write("sounds/sounds.json", "sounds/sounds.json")
    for p in sorted(pathlib.Path("sounds", fmt).rglob("*." + fmt)):
        z.write(p, pathlib.Path("sounds", p.relative_to("sounds/" + fmt)))
PY
done
echo "the module: $(stat -c %s "$wasm") bytes, $(stat -c %s "$t/web/demo.wasm.bin") to download"
du -sh "$t/web"
