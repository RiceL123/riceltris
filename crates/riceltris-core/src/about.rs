pub const NAME: &str = "riceltris";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AUTHOR: &str = "RiceL123";
pub const LICENSE: &str = "MIT";
pub const REPOSITORY: &str = "https://github.com/RiceL123/riceltris";
pub const LANGUAGES: &[&str] = &["Rust", "GDScript", "JavaScript"];

/// Which clients a credit is part of, as bits of `Credit::clients`.
pub const TERMINAL: u8 = 1;
/// The Godot client on the desktop.
pub const DESKTOP: u8 = 2;
/// The Godot client exported for the browser.
pub const DESKTOP_WEB: u8 = 4;
/// The browser client (site/).
pub const WEB: u8 = 8;
const GODOT: u8 = DESKTOP | DESKTOP_WEB;
const ALL: u8 = TERMINAL | GODOT | WEB;

/// The name of the engine's credit. Its version is the one the release workflow exports with; the Godot client gives the
/// running engine's.
pub const GODOT_ENGINE: &str = "Godot Engine";

pub struct Credit {
    pub name: &'static str,
    pub role: &'static str,
    pub author: &'static str,
    pub license: &'static str,
    pub url: &'static str,
    /// The version used, from build.rs: empty where it is not known when this is built.
    pub version: &'static str,
    pub clients: u8,
}

impl Credit {
    pub fn used_by(&self, client: u8) -> bool {
        self.clients & client != 0
    }

    /// Where it is used, for a client's About page that credits it though it does not use it: "The terminal app",
    /// "The desktop app and the website", "Every version".
    pub fn used_in(&self) -> String {
        let places: Vec<&str> = [(TERMINAL, "the terminal app"), (GODOT, "the desktop app"), (WEB, "the website")]
            .into_iter()
            .filter(|&(bits, _)| self.clients & bits != 0)
            .map(|(_, name)| name)
            .collect();
        let said = match places.as_slice() {
            [_, _, _] => return "Every version".into(),
            [one] => one.to_string(),
            [a, b] => format!("{a} and {b}"),
            _ => return String::new(),
        };
        let mut c = said.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

const fn credit(
    name: &'static str,
    role: &'static str,
    author: &'static str,
    license: &'static str,
    url: &'static str,
    version: &'static str,
    clients: u8,
) -> Credit {
    Credit { name, role, author, license, url, version, clients }
}

/// The libraries the other clients use and `client` does not, which its About page credits after its own: every
/// client credits the whole project.
pub fn others(client: u8) -> impl Iterator<Item = &'static Credit> {
    LIBRARIES.iter().filter(move |c| !c.used_by(client))
}

/// The libraries used by a client, in the order they are credited.
pub fn libraries(client: u8) -> impl Iterator<Item = &'static Credit> {
    LIBRARIES.iter().filter(move |c| c.used_by(client))
}

pub const BOT: Credit = credit(
    "Cold Clear 2",
    "The versus opponent. Vendored with small changes so it can run in a browser worker and bound its memory.",
    "MinusKelvin",
    "MIT OR Apache-2.0",
    "https://github.com/MinusKelvin/cold-clear-2",
    env!("RICELTRIS_V_COLD_CLEAR_2"),
    ALL,
);

// Versions come from build.rs. The fonts' are the font revisions in the files themselves (godot/fonts/, site/public/fonts/
// and site/public/themes/light/fonts/): change them with the files.
pub const LIBRARIES: &[Credit] = &[
    credit("Rust", "Language and compiler of the core", "The Rust Project Developers", "MIT OR Apache-2.0", "https://www.rust-lang.org", env!("RICELTRIS_V_RUSTC"), ALL),
    credit(GODOT_ENGINE, "Desktop frontend", "Juan Linietsky, Ariel Manzur and contributors", "MIT", "https://godotengine.org", env!("RICELTRIS_V_GODOT_ENGINE"), GODOT),
    credit("godot-rust (gdext)", "Rust bindings for Godot", "godot-rust contributors", "MPL-2.0", "https://github.com/godot-rust/gdext", env!("RICELTRIS_V_GODOT"), GODOT),
    credit("Emscripten", "Cold Clear in the browser", "Emscripten contributors", "MIT OR NCSA", "https://emscripten.org", env!("RICELTRIS_V_EMSCRIPTEN"), DESKTOP_WEB | WEB),
    credit("ratatui", "Terminal UI", "ratatui developers", "MIT", "https://github.com/ratatui/ratatui", env!("RICELTRIS_V_RATATUI"), TERMINAL),
    credit("crossterm", "Terminal input and output", "crossterm developers", "MIT", "https://github.com/crossterm-rs/crossterm", env!("RICELTRIS_V_CROSSTERM"), TERMINAL),
    credit("evdev", "Linux gamepad input", "evdev developers", "Apache-2.0 OR MIT", "https://github.com/emberian/evdev", env!("RICELTRIS_V_EVDEV"), TERMINAL),
    credit("Symphonia", "Sound pack decoding", "Philip Deljanov and contributors", "MPL-2.0", "https://github.com/pdeljanov/Symphonia", env!("RICELTRIS_V_SYMPHONIA"), TERMINAL),
    credit("png", "Image skin decoding", "image-rs developers", "MIT OR Apache-2.0", "https://github.com/image-rs/image-png", env!("RICELTRIS_V_PNG"), TERMINAL),
    credit("ureq", "Update downloads", "Martin Algesten and contributors", "MIT OR Apache-2.0", "https://github.com/algesten/ureq", env!("RICELTRIS_V_UREQ"), TERMINAL),
    credit("rustls", "TLS", "rustls developers", "Apache-2.0 OR ISC OR MIT", "https://github.com/rustls/rustls", env!("RICELTRIS_V_RUSTLS"), TERMINAL),
    credit("RustCrypto sha2", "Update verification", "RustCrypto developers", "MIT OR Apache-2.0", "https://github.com/RustCrypto/hashes", env!("RICELTRIS_V_SHA2"), TERMINAL),
    credit("self-replace", "In-place updates", "Armin Ronacher", "Apache-2.0", "https://github.com/mitsuhiko/self-replace", env!("RICELTRIS_V_SELF_REPLACE"), TERMINAL),
    credit("str0m", "LAN multiplayer (WebRTC)", "Martin Algesten and contributors", "MIT OR Apache-2.0", "https://github.com/algesten/str0m", env!("RICELTRIS_V_STR0M"), TERMINAL | DESKTOP),
    credit("dimpl, RustCrypto", "DTLS and its cryptography", "dimpl and RustCrypto developers", "MIT OR Apache-2.0", "https://github.com/RustCrypto", concat!("dimpl ", env!("RICELTRIS_V_DIMPL")), TERMINAL | DESKTOP),
    credit("if-addrs", "Local network addresses", "if-addrs developers", "MIT OR BSD-3-Clause", "https://github.com/messense/if-addrs", env!("RICELTRIS_V_IF_ADDRS"), TERMINAL | DESKTOP),
    credit("serde, serde_json", "Settings and messages", "serde developers", "MIT OR Apache-2.0", "https://serde.rs", concat!("serde ", env!("RICELTRIS_V_SERDE"), ", serde_json ", env!("RICELTRIS_V_SERDE_JSON")), ALL),
    credit("toml", "Settings files", "toml-rs developers", "MIT OR Apache-2.0", "https://github.com/toml-rs/toml", env!("RICELTRIS_V_TOML"), TERMINAL),
    credit("futures, enumset", "Bot plumbing", "rust-lang and Lymia", "MIT OR Apache-2.0", "https://github.com/rust-lang/futures-rs", concat!("futures ", env!("RICELTRIS_V_FUTURES"), ", enumset ", env!("RICELTRIS_V_ENUMSET")), ALL),
    credit("wasm-bindgen", "Rust in the browser", "Rust and WebAssembly working group", "MIT OR Apache-2.0", "https://github.com/rustwasm/wasm-bindgen", env!("RICELTRIS_V_WASM_BINDGEN"), WEB),
    credit("SolidJS 2 (solid-js, @solidjs/web)", "Web interface", "Ryan Carniato and contributors", "MIT", "https://github.com/solidjs/solid", concat!("solid-js ", env!("RICELTRIS_V_SOLID_JS"), ", @solidjs/web ", env!("RICELTRIS_V_SOLIDJS_WEB")), WEB),
    credit("Vite", "Web build", "Evan You and Vite contributors", "MIT", "https://github.com/vitejs/vite", env!("RICELTRIS_V_VITE"), WEB),
    credit("JetBrains Mono", "Monospace typeface", "JetBrains", "OFL-1.1", "https://github.com/JetBrains/JetBrainsMono", "2.211", GODOT | WEB),
    credit("Barlow", "Display and text typeface", "Jeremy Tribby", "OFL-1.1", "https://github.com/jpt/barlow", "1.408", GODOT | WEB),
    credit("Anybody", "Display typeface of the light theme", "Etcetera Type Co", "OFL-1.1", "https://github.com/Etcetera-Type-Co/Anybody", "1.113", WEB),
    credit("Outfit", "Text typeface of the light theme", "Rodrigo Fuenzalida", "OFL-1.1", "https://github.com/Outfitio/Outfit-Fonts", "1.100", WEB),
];
