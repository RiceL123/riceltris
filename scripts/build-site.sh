#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/site
# The menu's themes place nothing the menu's motion measures (site/src/themes.js): checked first, as it is quick.
node site/scripts/check-themes.mjs
rm -rf "$out"
mkdir -p "$out"
cargo build --profile web -p riceltris-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out/pkg" target/wasm32-unknown-unknown/web/riceltris_web.wasm
# rustc leaves a few percent of speed that Binaryen finds. Its wasm-opt comes with emsdk, beside emcc's folder.
"$(dirname "$(command -v emcc)")/../bin/wasm-opt" -O4 "$out/pkg/riceltris_web_bg.wasm" -o "$out/pkg/riceltris_web_bg.wasm"
link() { printf -- "-C link-arg=%s " "$@"; }
RUSTFLAGS="-C panic=abort $(link \
  -sMODULARIZE=1 -sEXPORT_NAME=createColdClear -sENVIRONMENT=worker \
  -sALLOW_MEMORY_GROWTH=1 -sMAXIMUM_MEMORY=4GB \
  -sEXPORTED_FUNCTIONS=_cc_send,_cc_work,_cc_poll,_malloc,_free \
  -sEXPORTED_RUNTIME_METHODS=UTF8ToString,stringToUTF8,lengthBytesUTF8)" \
cargo +nightly build -Zbuild-std=std,panic_abort -p riceltris-cc-worker \
  --target wasm32-unknown-emscripten --release --target-dir target/cc-worker
cc=target/cc-worker/wasm32-unknown-emscripten/release
[ -d site/node_modules ] || npm --prefix site ci --no-audit --no-fund
npm --prefix site run build -- --outDir "$PWD/$out" --emptyOutDir false
cp "$out/index.html" "$out/404.html"
# GitHub Pages answers /play with play.html. The app opens from 404.html too, but with an error status, and link
# previews and search engines skip those. These are the PAGES in site/src/router.js.
for page in play settings replays lan scoring about search; do cp "$out/index.html" "$out/$page.html"; done
cp "$cc/cold_clear.js" "$cc/cold_clear.wasm" web/cc-worker.js web/rtc.js "$out/"
echo "Built $out (serve it: python3 -m http.server 8000 -d $out)"
