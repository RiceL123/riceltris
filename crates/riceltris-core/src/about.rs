pub const NAME: &str = "riceltris";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LICENSE: &str = "MIT";
pub const REPOSITORY: &str = "https://github.com/RiceL123/riceltris";
pub const LANGUAGES: &[&str] = &["Rust", "GDScript", "JavaScript"];

pub struct Credit {
    pub name: &'static str,
    pub role: &'static str,
    pub author: &'static str,
    pub license: &'static str,
    pub url: &'static str,
}

const fn credit(
    name: &'static str,
    role: &'static str,
    author: &'static str,
    license: &'static str,
    url: &'static str,
) -> Credit {
    Credit { name, role, author, license, url }
}

pub const BOT: Credit = credit(
    "Cold Clear 2",
    "The versus opponent. Vendored with small changes so it can run in a browser worker and bound its memory.",
    "MinusKelvin",
    "MIT OR Apache-2.0",
    "https://github.com/MinusKelvin/cold-clear-2",
);

pub const LIBRARIES: &[Credit] = &[
    credit("Godot Engine", "Desktop frontend", "Juan Linietsky, Ariel Manzur and contributors", "MIT", "https://godotengine.org"),
    credit("godot-rust (gdext)", "Rust bindings for Godot", "godot-rust contributors", "MPL-2.0", "https://github.com/godot-rust/gdext"),
    credit("Emscripten", "Cold Clear in the browser", "Emscripten contributors", "MIT OR NCSA", "https://emscripten.org"),
    credit("ratatui", "Terminal UI", "ratatui developers", "MIT", "https://github.com/ratatui/ratatui"),
    credit("crossterm", "Terminal input and output", "crossterm developers", "MIT", "https://github.com/crossterm-rs/crossterm"),
    credit("evdev", "Linux gamepad input", "evdev developers", "Apache-2.0 OR MIT", "https://github.com/emberian/evdev"),
    credit("Symphonia", "Sound pack decoding", "Philip Deljanov and contributors", "MPL-2.0", "https://github.com/pdeljanov/Symphonia"),
    credit("png", "Image skin decoding", "image-rs developers", "MIT OR Apache-2.0", "https://github.com/image-rs/image-png"),
    credit("ureq", "Update downloads", "Martin Algesten and contributors", "MIT OR Apache-2.0", "https://github.com/algesten/ureq"),
    credit("rustls", "TLS", "rustls developers", "Apache-2.0 OR ISC OR MIT", "https://github.com/rustls/rustls"),
    credit("RustCrypto sha2", "Update verification", "RustCrypto developers", "MIT OR Apache-2.0", "https://github.com/RustCrypto/hashes"),
    credit("self-replace", "In-place updates", "Armin Ronacher", "Apache-2.0", "https://github.com/mitsuhiko/self-replace"),
    credit("str0m", "LAN multiplayer (WebRTC)", "Martin Algesten and contributors", "MIT OR Apache-2.0", "https://github.com/algesten/str0m"),
    credit("dimpl, RustCrypto", "DTLS and its cryptography", "dimpl and RustCrypto developers", "MIT OR Apache-2.0", "https://github.com/RustCrypto"),
    credit("if-addrs", "Local network addresses", "if-addrs developers", "MIT OR BSD-3-Clause", "https://github.com/messense/if-addrs"),
    credit("serde, serde_json, toml", "Settings and messages", "serde and toml-rs developers", "MIT OR Apache-2.0", "https://serde.rs"),
    credit("futures, enumset", "Bot plumbing", "rust-lang and Lymia", "MIT OR Apache-2.0", "https://github.com/rust-lang/futures-rs"),
    credit("wasm-bindgen", "Rust in the browser", "Rust and WebAssembly working group", "MIT OR Apache-2.0", "https://github.com/rustwasm/wasm-bindgen"),
    credit("SolidJS 2 (solid-js, @solidjs/web)", "Web interface", "Ryan Carniato and contributors", "MIT", "https://github.com/solidjs/solid"),
    credit("Vite", "Web build", "Evan You and Vite contributors", "MIT", "https://github.com/vitejs/vite"),
    credit("JetBrains Mono", "Monospace typeface", "JetBrains", "OFL-1.1", "https://github.com/JetBrains/JetBrainsMono"),
    credit("Barlow", "Display and text typeface", "Jeremy Tribby", "OFL-1.1", "https://github.com/jpt/barlow"),
];
