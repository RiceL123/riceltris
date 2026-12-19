//! Versions for the About pages, read from where they are decided: Cargo.lock for crates, site/package-lock.json
//! for the web interface's packages, the compiler for Rust and emcc (or the version the site's workflow pins) for
//! Emscripten, and the release workflow for the Godot engine the desktop app is exported with. Each becomes an environment variable that src/about.rs reads with `env!`; one that cannot be found
//! is left empty, and the pages leave its version out.
use std::path::Path;
use std::process::Command;

/// Crates as Cargo.lock names them, with the start of the version that is used where the lock holds more than one.
const CRATES: &[(&str, &str)] = &[
    ("cold-clear-2", ""),
    ("godot", ""),
    ("ratatui", ""),
    ("crossterm", ""),
    ("evdev", ""),
    ("symphonia", ""),
    ("png", ""),
    ("ureq", ""),
    ("rustls", ""),
    ("sha2", "0.10."),
    ("self-replace", ""),
    ("str0m", ""),
    ("dimpl", ""),
    ("if-addrs", ""),
    ("serde", ""),
    ("serde_json", ""),
    ("toml", ""),
    ("futures", ""),
    ("enumset", ""),
    ("wasm-bindgen", ""),
];

const PACKAGES: &[&str] = &["solid-js", "@solidjs/web", "vite"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lock = root.join("Cargo.lock");
    let npm = root.join("site/package-lock.json");
    let pages = root.join(".github/workflows/pages.yml");
    let release = root.join(".github/workflows/release.yml");
    for p in [&lock, &npm, &pages, &release] {
        println!("cargo:rerun-if-changed={}", p.display());
    }

    let lock = std::fs::read_to_string(lock).unwrap_or_default();
    for (name, start) in CRATES {
        set(name, &crate_version(&lock, name, start));
    }
    let npm = std::fs::read_to_string(npm).unwrap_or_default();
    for name in PACKAGES {
        set(name, &package_version(&npm, name));
    }
    set("rustc", &rustc_version());
    let pages = std::fs::read_to_string(pages).unwrap_or_default();
    set("emscripten", &emcc_version().unwrap_or_else(|| pinned(&pages, "EMSDK_VERSION")));
    let release = std::fs::read_to_string(release).unwrap_or_default();
    set("godot_engine", &engine_version(&release));
}

/// The Godot release the desktop app is exported with, from where the release workflow downloads it
/// (".../releases/download/4.7.2-stable").
fn engine_version(workflow: &str) -> String {
    let at = "releases/download/";
    workflow
        .lines()
        .find_map(|l| l.split_once(at).and_then(|(_, rest)| rest.split_once("-stable")).map(|(v, _)| v.to_string()))
        .unwrap_or_default()
}

fn set(name: &str, version: &str) {
    let key: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    println!("cargo:rustc-env=RICELTRIS_V_{}={}", key.trim_start_matches('_'), version);
}

/// The `version` of a `[[package]]` named `name` in Cargo.lock, without build metadata.
fn crate_version(lock: &str, name: &str, start: &str) -> String {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line != format!("name = \"{name}\"") {
            continue;
        }
        let Some(v) = lines.next().and_then(|l| l.strip_prefix("version = \"")).and_then(|l| l.strip_suffix('"')) else {
            continue;
        };
        if v.starts_with(start) {
            return v.split('+').next().unwrap_or(v).to_string();
        }
    }
    String::new()
}

/// The `version` of `node_modules/<name>` in package-lock.json: what `npm ci` installs.
fn package_version(npm: &str, name: &str) -> String {
    let Some(at) = npm.find(&format!("\"node_modules/{name}\": {{")) else { return String::new() };
    let rest = &npm[at..];
    let Some(v) = rest.find("\"version\": \"") else { return String::new() };
    let rest = &rest[v + 12..];
    rest[..rest.find('"').unwrap_or(0)].to_string()
}

/// "1.94.0" from "rustc 1.94.0 (4a4ef493e 2026-03-02)", for the compiler building this.
fn rustc_version() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let out = Command::new(rustc).arg("--version").output().ok();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    text.split_whitespace().nth(1).unwrap_or("").to_string()
}

/// "4.0.11" from emcc's first line, "emcc (Emscripten gcc/clang-like replacement + linker emulating GNU ld) 4.0.11 (…)".
fn emcc_version() -> Option<String> {
    let out = Command::new("emcc").arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next()?;
    let after = &first[first.find(')')? + 1..];
    after.split_whitespace().next().filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string)
}

/// `KEY: value` from the workflow's env.
fn pinned(workflow: &str, key: &str) -> String {
    let at = format!("{key}:");
    workflow.lines().find_map(|l| l.trim().strip_prefix(&at)).map(|v| v.trim().trim_matches('"').to_string()).unwrap_or_default()
}
