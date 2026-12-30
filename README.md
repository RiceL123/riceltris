# riceltris

A competitive falling-block puzzle game: 40L sprint, 2-minute blitz, cheese
race, zen and versus [Cold Clear 2](https://github.com/MinusKelvin/cold-clear-2). Runs in the
browser, on the desktop (Godot) and in the terminal.

Play it in the browser at https://ricel123.github.io/riceltris/, or download it
from the [latest release](https://github.com/RiceL123/riceltris/releases/latest).

## Playing a friend

Play → LAN Match (Esc → Multiplayer in the terminal). When the desktop or
terminal game hosts, it shows one room code: everyone who pastes it joins, with
nothing to send back, and a desktop or terminal player can also join by typing
the host's address (`IP:port`, not checked like a code is). When a browser
hosts, each player pastes the host's code and sends back the code their game
shows. No server or account is involved, and any pairing of browser, desktop and
terminal works over a LAN, a VPN such as WireGuard or Tailscale, or the
internet: for the internet, the host (desktop or terminal) forwards one UDP port
on their router and enters that port and their public IP before hosting.

In the terminal the host runs a room for up to eight players, all through the
same port. Rooms play free for all (you attack whoever attacked you last),
teams, or a knockout bracket of 1v1 matches the others watch, and have a chat
(Enter to type while playing).

The host sets the room's rules in the lobby, or mid-round from the in-game
settings (Ctrl+O on the web and desktop) where they apply from the next round:
the piece bag (7-bag, 14-bag or random), damage from 0% to 300%, garbage style
(clean, messy, or bombs, where the gap holds a bomb and clearing that row sends
one extra line), gravity (from off to instant), how many next pieces are shown,
whether pieces can be held, and a starting map. Pick a preset or paste your own,
one row per line or `/` between rows, bottom row last: `.` empty, `#` garbage,
`IJLOSTZ` coloured cells, up to 16 rows.

## Desktop version

`riceltris-gui-linux-x86_64.zip`, `riceltris-gui-windows-x86_64.zip` or
`riceltris-gui-macos.zip`: unpack and run `riceltris`. The macOS app isn't
notarized, so open it with right-click → Open the first time.

When a new version is out, the menu offers it in its top right corner: press it
and the app downloads it, checks it and starts again. `riceltris --update` does
the same without opening a window. Keep the app somewhere you can write to.

## Terminal version

Download the file for your system, make it executable and run it:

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

On the web and desktop, Settings → Handling → Share a code gives all of it as one
short line starting with `RTS1-`: handling, keys, controller, theme, accent, skin,
sound and the rest, without your name or addresses. Use a code, under it, shows
what is in one and plays with it, and can be undone. Codes work both ways between
the two; a skin or sound pack of your own goes by name and has to be added there
too. The format is described in `crates/riceltris-net/src/settings_code.rs`.

## Building

```sh
cargo test --workspace --exclude riceltris-godot
cargo run -p riceltris-tui --release
cargo build -p riceltris-godot && godot --path godot
./scripts/build-site.sh   # the website, into target/site
```

The website is `crates/riceltris-web` (the Rust core through wasm-bindgen) plus
the SolidJS app in `site/`, bundled by Vite. Building it needs the
`wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.130, Node 22 (the script
runs `npm ci` in `site/` when `node_modules` is missing), and, for Cold Clear's
worker, nightly Rust with `rust-src` and an activated emsdk. After one full build,
`npm --prefix site run dev` serves the app with hot reload, taking the wasm and
worker files from `target/site`.

## Releasing

Bump `version` in `Cargo.toml`, commit, then `git tag vX.Y.Z && git push origin vX.Y.Z`.
Pushes to `main` redeploy the web build to GitHub Pages.

## License

MIT. Cold Clear 2 is MIT OR Apache-2.0 (see `vendor/cold-clear-2`). JetBrains
Mono and Barlow are under the SIL Open Font License (`godot/fonts/OFL-*.txt`,
`site/public/fonts/OFL-*.txt`).
