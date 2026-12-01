# riceltris

A competitive falling-block puzzle game: 40L sprint, cheese race, zen and
versus [Cold Clear 2](https://github.com/MinusKelvin/cold-clear-2). Runs in the
browser, on the desktop (Godot) and in the terminal.

Two players on the same network can play each other from any of them (Esc →
Multiplayer in the terminal): the host's game shows a code, the other player
pastes it and sends back the code their game shows. No server or account is
involved.

## Install the terminal version

Download the file for your system from the
[latest release](https://github.com/RiceL123/riceltris/releases/latest), make it
executable and run it:

```sh
chmod +x riceltris-linux-x86_64 && mv riceltris-linux-x86_64 ~/.local/bin/riceltris
```

Update from the game (Esc → Update) or with `riceltris --update`.

## Customizing

| | Terminal | Godot / web |
|---|---|---|
| Settings | `~/.config/riceltris/settings.toml` | Settings page |
| Sound packs | `~/.config/riceltris/sounds/PACK/` | `user://sounds/PACK/` or Import sounds |
| Skins | `~/.config/riceltris/skins/` (`.png` or `.toml`) | `user://skins/` or Import skin |
| Replays | `~/.local/share/riceltris/replays/` | Replays page |

Built in: four sound voices (Classic, Clean, Arcade, Chiptune) and nine skins
(Classic, Glossy, Outline, Pastel, Neon, Gem, Mono, Pebble, Sunset). Sound packs use
TETR.IO PLUS file names (`harddrop.ogg`, `clearquad.wav`,
`combo_5.mp3`). Skins are Jstris (9:1) or legacy TETR.IO (372x30) strips. The
terminal uses each tile's average color.

## Building

```sh
cargo test --workspace --exclude riceltris-godot
cargo run -p riceltris-tui --release
cargo build -p riceltris-godot && godot --path godot
source ~/.local/opt/emsdk/emsdk_env.sh && ./scripts/build-web.sh   # web, into godot/export
```

The web build needs nightly Rust with `rust-src`, the `wasm32-unknown-emscripten`
target and the emsdk matching your Godot version.

## Releasing

Bump `version` in `Cargo.toml`, commit, then `git tag vX.Y.Z && git push origin vX.Y.Z`.
Pushes to `main` redeploy the web build to GitHub Pages.

## License

MIT. Cold Clear 2 is MIT OR Apache-2.0 (see `vendor/cold-clear-2`). Space
Grotesk is under the SIL Open Font License (`godot/fonts/OFL.txt`).
