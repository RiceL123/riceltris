# riceltris

Competitive falling-block puzzle game. All rules, input handling, stats and
frontend events live in one Rust crate; the terminal and Godot frontends only
render and forward input.

```
crates/
  riceltris-core/   rules, 7-bag, DAS/ARR/SDF, multi-source input, stats, events (no deps)
  riceltris-tui/    ratatui terminal frontend  (binary: riceltris)
  riceltris-godot/  GDExtension bridge (gdext 0.5) -> class RiceltrisGame
  riceltris-bot/    Cold Clear 2 opponent driver (thread or external engine)
  riceltris-cc-worker/  Cold Clear compiled for a browser Web Worker
web/cc-worker.js    the Web Worker script
scripts/build-web.sh  builds the whole web version
vendor/cold-clear-2  vendored bot engine (upstream licenses kept)
godot/              Godot 4.4+ project (main.gd draws the board)
```

## Install (terminal version)

Download the file for your system from the
[latest release](https://github.com/RiceL123/riceltris/releases/latest), make it
executable and run it. Each file is a single self-contained executable with no
installer and no dependencies (the Linux builds are static):

| System | File |
|---|---|
| Linux x86-64 | `riceltris-linux-x86_64` |
| Linux ARM64 | `riceltris-linux-aarch64` |
| macOS Apple Silicon / Intel | `riceltris-macos-aarch64` / `riceltris-macos-x86_64` |
| Windows | `riceltris-windows-x86_64.exe` |

```sh
chmod +x riceltris-linux-x86_64 && mv riceltris-linux-x86_64 ~/.local/bin/riceltris
```

**Updating:** Esc → **Update**. riceltris checks for a new release at startup;
when there is one, the menu row reads *Update to vX.Y.Z*. Enter downloads it,
checks it against the release's `SHA256SUMS` and replaces the executable in
place. Enter again restarts into the new version. `riceltris --update` does
the same from a shell. The executable must be in a directory you can write to
(e.g. `~/.local/bin`, not `/usr/local/bin`).

### Making a release

Bump `version` in the root `Cargo.toml`, commit, then
`git tag vX.Y.Z && git push origin vX.Y.Z`. `.github/workflows/release.yml`
builds every platform and publishes the release; existing installs pick it up
through Update.

## Toolchain

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # stable >= 1.94
rustup toolchain install nightly --component rust-src            # web build only
rustup target add wasm32-unknown-emscripten --toolchain nightly
```

Web builds also need the emsdk version that matches your Godot release (see
Godot's "Compiling for the Web" docs), activated so `emcc` is on `PATH`.

## Run

```sh
cargo test --workspace --exclude riceltris-godot
cargo run -p riceltris-tui --release          # Esc = menu, Ctrl+C = quit
cargo build -p riceltris-godot && godot --path godot   # desktop Godot build
```

### Terminal frontend

- Board scales to the terminal (half-block rendering): make the window big.
- **Esc** (or **Start** on a controller) opens the menu: mode (40L Sprint,
  Cheese Race 10/18/100, Zen), DAS / ARR (ms), SDF (41 = ∞), and bindings.
  Enter/A on a binding row adds the next key or button pressed; Backspace/X
  clears the row. Settings save to `~/.config/riceltris/settings.toml`.
- Defaults: DAS 100 ms, ARR 0, SDF ∞. Keys follow TETR.IO (←/→ move, ↓ soft,
  Space hard, Z ccw, X/↑ cw, A 180, C/Shift hold, R retry).
- Controllers are read from evdev on Linux (`/dev/input/event*`, hot-plug).
  Default: D-pad/left stick move, D-pad up hard drop, A ccw, B cw, Y 180,
  LB/RB hold, Back retry.
- Holding keys (DAS, soft drop) needs a terminal that reports key releases
  (kitty keyboard protocol: kitty, foot, WezTerm, Ghostty, recent Alacritty).
  Elsewhere the HUD shows "tap mode" and every key press is a tap.

### Pieces, sound, skins, replays

- **Randomizer** (Menu → Randomizer / Pieces): 7-bag, 14-bag or fully random.
  Cold Clear is told the randomizer (it only models 7-bag; others are "unknown").
- **Sound effects** are synthesized (`riceltris-core/src/sfx.rs`), same in
  every frontend. The terminal streams them through `pw-cat`, `aplay` or
  `paplay` (macOS: `afplay`; Windows: none yet). Menu → Sound sets the volume.
- **Sound packs**: a folder of audio files (wav, ogg, mp3; flac in the
  terminal) named after the sound they replace, like TETR.IO PLUS packs:
  `harddrop.ogg`, `clearquad.wav`, `combo_5.mp3`, `allclear.ogg`, `topout.wav`
  ... (full list of accepted names: `cue_for_file` in `sfx.rs`). Missing
  sounds stay built in. Put packs in `~/.config/riceltris/sounds/PACK/`
  (terminal) or `user://sounds/PACK/` (Godot: Menu → Open sounds folder; web:
  Import sounds…).
- **Skins**: image skins in the Jstris layout (a 9:1 strip: ghost Z L O S I J
  T garbage) or the legacy TETR.IO layout (372x30: Z L O S I J T ghost - garbage
  ...). The layout is detected from the image size; a `NAME.txt` (Godot) or
  `NAME.toml` (terminal) can set `format = "jstris"` and `order = "..."`
  when a skin uses another order. TETR.IO's newer 256x256 format isn't
  supported. The terminal draws colors, not textures: a skin there is a
  palette, either taken from an image skin (each tile's average color) or
  written as a `.toml` (see `crates/riceltris-tui/src/skins.rs`). Locations:
  `~/.config/riceltris/skins/` and `user://skins/`.
- **Replays**: every finished round (sprint/cheese finish, top out, versus
  win or loss) is saved: `~/.local/share/riceltris/replays/*.rrp` (terminal),
  `user://replays/` (Godot; in the browser that is the site's local storage,
  and each replay has a Save button to download it). Menu → Replays to watch:
  Space pause, ←/→ seek 5 s, ↑/↓ speed, Esc exit. `riceltris --replay FILE`
  plays a file directly. Versus replays include Cold Clear's board. The format
  is plain text (seed, settings, and every input with its simulation step).
- **Touch** (Godot / web on phones and tablets): on-screen buttons appear on
  touchscreens. The left cluster is the d-pad (hard drop on top); the right
  cluster has hold, 180, CCW and CW. Slide a finger between buttons to switch.
  When the round is over, tap the board to retry. The web build takes
  `?mode=versus` (or sprint, cheese10, cheese18, cheese100, zen) in the URL.

### Versus Cold Clear

Pick **Versus Cold Clear** under Mode (terminal, Godot desktop and web). You and the bot get the same piece
order; attacks cancel incoming garbage first and the rest is sent (red bar
next to each board = incoming). The bot is **turn-based** by default (`bot_turn_based`): it
places one piece each time you place one. Its APM and stats are in the panel
beside its board. Menu → Versus switches it to real-time at a
fixed PPS. Menu → Cold Clear tunes the bot: think time, search limit (lower =
weaker), exploration and its main evaluation weights; every weight is also in
`settings.toml` under `[cold_clear.config.freestyle_weights]`. R = rematch.

The bot is [Cold Clear 2](https://github.com/MinusKelvin/cold-clear-2)
(MIT OR Apache-2.0), vendored in `vendor/cold-clear-2` and driven in-process
by `crates/riceltris-bot` (background thread natively, Web Worker on the web).

### Godot frontend

Same modes, settings and callouts. Esc / Start opens the menu; bindings use
Godot's InputMap (keyboard + any SDL-known controller) and are saved to
`user://settings.cfg`.

## Web build

```sh
source ~/.local/opt/emsdk/emsdk_env.sh   # emsdk on PATH
./scripts/build-web.sh                   # game wasm + Godot export + Cold Clear worker
python3 -m http.server 8000 -d godot/export   # any static file server works
```

Open http://localhost:8000. The build is single-threaded (Godot export:
Extensions Support on, Thread Support off), so it needs no COOP/COEP headers
and works on GitHub Pages / itch.io as-is. Browsers won't load wasm or workers
from `file://`, hence the static server.

Versus Cold Clear on the web runs the bot in a **Web Worker**:
`crates/riceltris-cc-worker` builds Cold Clear as its own Emscripten module
(`cold_clear.js` / `.wasm`), `web/cc-worker.js` hosts it, and the game relays
TBP JSON messages to it through Godot's `JavaScriptBridge`. Native builds
(terminal, Godot desktop) run the bot on a background thread instead.

## Core API contract

| Call | Notes |
|---|---|
| `tick(dt)` | wall-clock seconds; fixed 240 Hz internal steps |
| `push_input(action, pressed, source_id)` | `source_id` unique per physical key/button |
| `board_bytes()` | 10×20, top row first. 0 empty, 1–7 piece, 8 garbage, `|0x40` ghost, `|0x80` active |
| `drain_events()` / `pop_events()` | sounds, spawn/lock, line clears, top out |
| `stats()` / `get_stats()` | time, pieces, lines, PPS, APM, KPP, KPS, hold, next |

## Roadmap

- **Phase 1 (this commit):** workspace, minimal playable core, TUI + Godot smoke frontends, WASM pipeline.
- **Phase 2:** SRS + 180° kick tables, lock-reset limits, 40-line sprint, cheese race, attack/APM, B2B/combo, finesse.
- **Phase 3:** half-block TUI renderer, gamepad input via gilrs, settings.
- **Phase 4:** visual-effect timelines + sound routing in both frontends, Godot polish.
