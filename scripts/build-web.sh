#!/usr/bin/env bash
# Requires rustup nightly + rust-src, emsdk on PATH (source emsdk_env.sh), and godot.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo +nightly build -Zbuild-std=std,panic_abort -p riceltris-godot --features web \
  --target wasm32-unknown-emscripten --release

mkdir -p godot/export
godot --headless --path godot --export-release Web export/index.html

# The worker is a main Emscripten module: RUSTFLAGS replaces the side-module flags from .cargo/config.toml.
link() { printf -- "-C link-arg=%s " "$@"; }
RUSTFLAGS="-C panic=abort $(link \
  -sMODULARIZE=1 -sEXPORT_NAME=createColdClear -sENVIRONMENT=worker \
  -sALLOW_MEMORY_GROWTH=1 -sMAXIMUM_MEMORY=4GB \
  -sEXPORTED_FUNCTIONS=_cc_send,_cc_work,_cc_poll,_malloc,_free \
  -sEXPORTED_RUNTIME_METHODS=UTF8ToString,stringToUTF8,lengthBytesUTF8)" \
cargo +nightly build -Zbuild-std=std,panic_abort -p riceltris-cc-worker \
  --target wasm32-unknown-emscripten --release --target-dir target/cc-worker

out=target/cc-worker/wasm32-unknown-emscripten/release
cp "$out/cold_clear.js" "$out/cold_clear.wasm" web/cc-worker.js web/rtc.js godot/export/
grep -q 'src="rtc.js"' godot/export/index.html || sed -i 's|</head>|<script src="rtc.js"></script></head>|' godot/export/index.html
echo "Built godot/export (serve it: python3 -m http.server 8000 -d godot/export)"
