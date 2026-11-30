#!/usr/bin/env bash
# Builds the web version into godot/export:
#   1. the game's GDExtension (single-threaded wasm side module),
#   2. the Godot web export,
#   3. Cold Clear as a standalone wasm module for a Web Worker.
# Requires: rustup nightly + rust-src, emsdk on PATH (source emsdk_env.sh), godot.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo +nightly build -Zbuild-std=std,panic_abort -p riceltris-godot --features web \
  --target wasm32-unknown-emscripten --release

mkdir -p godot/export # gitignored, and Godot won't create it
godot --headless --path godot --export-release Web export/index.html

# The worker is a normal (main) Emscripten module, so it must not inherit the
# side-module flags from .cargo/config.toml: RUSTFLAGS overrides them. A
# separate target dir avoids rebuilding the game each time the flags differ.
link() { printf -- "-C link-arg=%s " "$@"; }
RUSTFLAGS="-C panic=abort $(link \
  -sMODULARIZE=1 -sEXPORT_NAME=createColdClear -sENVIRONMENT=worker \
  -sALLOW_MEMORY_GROWTH=1 -sMAXIMUM_MEMORY=4GB \
  -sEXPORTED_FUNCTIONS=_cc_send,_cc_work,_cc_poll,_malloc,_free \
  -sEXPORTED_RUNTIME_METHODS=UTF8ToString,stringToUTF8,lengthBytesUTF8)" \
cargo +nightly build -Zbuild-std=std,panic_abort -p riceltris-cc-worker \
  --target wasm32-unknown-emscripten --release --target-dir target/cc-worker

out=target/cc-worker/wasm32-unknown-emscripten/release
cp "$out/cold_clear.js" "$out/cold_clear.wasm" web/cc-worker.js godot/export/
echo "Built godot/export (serve it: python3 -m http.server 8000 -d godot/export)"
