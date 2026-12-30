//! Settings codes: a player's settings as one short line to share. `RTS1-` followed by base 62 (letters and digits
//! only, as chat apps turn `_` into italics and `--` into a dash) of
//!
//! | bytes    | field                                                                                  |
//! |----------|----------------------------------------------------------------------------------------|
//! | 1        | always 1, so that no zero byte leads the number                                        |
//! | 3        | checksum of the prefix and all that follows                                            |
//! | repeated | field: id (high 5 bits) and length (low 3; 7: a varint with the length follows), bytes |
//!
//! Only what differs from BASELINE is written. That table belongs to version 1 of the format and never changes, whatever
//! the game's own defaults become, so an old code goes on meaning what it did. Neither do ids, names or the order of the
//! tables here: they are only added to. A reader passes over ids it does not know, and leaves alone a setting whose value
//! it does not know. What a platform has no setting for is listed as lacking, and is left alone where the code is read.
//! A field added later is absent from older codes, so it has to be written always, and left alone where it is absent.
//! Anything else is a new version, `RTS2-`.
//!
//! Outside the code, settings are JSON as the website keeps them: keys are KeyboardEvent.code names, the buttons and
//! axes of a controller those of the standard Gamepad. Everything read from a code is checked and brought into range.

use riceltris_core::{GameAction, Randomizer};
use serde_json::{Map, Value, json};
use std::fmt;

pub const PREFIX: &str = "RTS1-";
const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
/// Far more than any settings come to: longer ones are not worth reading.
const MAX_DIGITS: usize = 4000;
const CHECKSUM_LEN: usize = 3;
const MAX_NAME: usize = 255;
const SDF_INSTANT: f64 = 10_000.0;
const MAX_KEYS: usize = 7;

const BASELINE: &str = r##"{
    "das": 120, "arr": 5, "sdf": 300, "volume": 40, "randomizer": 0, "theme": "system", "accent": "#ffe100",
    "skin": "Classic", "voice": "Classic", "pack": "", "touch": "gestures", "bot_pps": 1.5, "bot_think": 0, "bot_params": {},
    "input_hud": true, "shake": true, "effects": true, "parallax": true, "versus_intro": true, "scuffed": false, "bot_turn_based": true,
    "keys": {
        "move_left": ["ArrowLeft"], "move_right": ["ArrowRight"], "soft_drop": ["ArrowDown"], "hard_drop": ["Space"],
        "rotate_ccw": ["KeyZ"], "rotate_cw": ["KeyX", "ArrowUp"], "rotate_180": ["KeyA"],
        "hold": ["KeyC", "ShiftLeft", "ShiftRight"], "restart": ["KeyR"]
    },
    "pad": {
        "move_left": ["b14", "a0-"], "move_right": ["b15", "a0+"], "soft_drop": ["b13", "a1+"], "hard_drop": ["b12"],
        "rotate_ccw": ["b0"], "rotate_cw": ["b1"], "rotate_180": ["b3"], "hold": ["b4", "b5"], "restart": ["b8"]
    },
    "shortcuts": { "search": "Mod+KeyK", "settings": "Mod+KeyO" }
}"##;

enum Kind {
    /// From the first to the second, to two decimals.
    Number(f64, f64),
    /// Up to this.
    Whole(f64),
    Pick(&'static [&'static str]),
    Colour,
    Skin,
    Name,
    Keys,
    Pad,
    Shortcuts,
    Weights,
}

/// Ids 1 to 17, in this order.
const FIELDS: [(&str, Kind); 17] = [
    ("das", Kind::Number(0.0, 5000.0)),
    ("arr", Kind::Number(0.0, 5000.0)),
    ("sdf", Kind::Number(1.0, SDF_INSTANT)),
    ("volume", Kind::Number(0.0, 100.0)),
    ("randomizer", Kind::Whole(2.0)),
    ("theme", Kind::Pick(&["system", "light", "dark"])),
    ("accent", Kind::Colour),
    ("skin", Kind::Skin),
    ("voice", Kind::Pick(&["Classic", "Clean", "Arcade", "Chiptune"])),
    ("pack", Kind::Name),
    ("touch", Kind::Pick(&["gestures", "buttons"])),
    ("keys", Kind::Keys),
    ("pad", Kind::Pad),
    ("shortcuts", Kind::Shortcuts),
    ("bot_pps", Kind::Number(0.2, 100.0)),
    ("bot_think", Kind::Number(0.0, 60_000.0)),
    ("bot_params", Kind::Weights),
];
/// The switches that are not as in BASELINE, a bit each.
const SWITCHES_ID: usize = 18;
/// The fields and the switches that the writer has no setting for, a bit each.
const LACKING_ID: usize = 19;
const LACKING_SWITCHES_ID: usize = 20;

const SWITCHES: [&str; 7] = ["input_hud", "shake", "effects", "parallax", "versus_intro", "scuffed", "bot_turn_based"];
const SKINS: [&str; 9] = ["Classic", "Glossy", "Outline", "Pastel", "Neon", "Gem", "Mono", "Pebble", "Sunset"];
const FILE: &str = "file:";
const SHORTCUTS: [&str; 2] = ["search", "settings"];
const CHORD: [&str; 3] = ["Mod", "Alt", "Shift"];
/// Cold Clear's weights, with how far each goes. Only those the player has set are written: the rest are the engine's own.
const WEIGHTS: [(&str, f64, f64); 10] = [
    ("node_limit", 0.0, 3_000_000.0),
    ("exploration", 0.0, 1000.0),
    ("holes", -1000.0, 1000.0),
    ("height", -1000.0, 1000.0),
    ("well_depth", -1000.0, 1000.0),
    ("quad", -1000.0, 1000.0),
    ("tspin_double", -1000.0, 1000.0),
    ("combo", -1000.0, 1000.0),
    ("back_to_back", -1000.0, 1000.0),
    ("all_clear", -1000.0, 1000.0),
];
/// A key is its place here in one byte. One that is not here is written out after OTHER.
const KEYS: &str = "KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV \
    KeyW KeyX KeyY KeyZ Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 ArrowLeft ArrowRight ArrowUp \
    ArrowDown Space ShiftLeft ShiftRight ControlLeft ControlRight AltLeft AltRight MetaLeft MetaRight Enter Tab Backspace \
    Backquote Minus Equal BracketLeft BracketRight Backslash Semicolon Quote Comma Period Slash CapsLock Insert Delete Home \
    End PageUp PageDown ContextMenu Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9 NumpadAdd \
    NumpadSubtract NumpadMultiply NumpadDivide NumpadDecimal NumpadEnter NumLock ScrollLock Pause PrintScreen F1 F2 F3 F4 F5 \
    F6 F7 F8 F9 F10 F11 F12 IntlBackslash IntlRo IntlYen";
const OTHER: u8 = 255;
const MAX_KEY: usize = 24;
const PAD_AXES: u8 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsError {
    NotCode,
    RoomCode,
    Newer,
    Damaged,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::NotCode => write!(f, "That is not a settings code. One starts with {PREFIX}"),
            SettingsError::RoomCode => write!(f, "That is the code of a room. It goes on the LAN Room page."),
            SettingsError::Newer => write!(f, "That code is from a newer version of the game. Update this one to use it."),
            SettingsError::Damaged => write!(f, "The code is damaged or cut short. Copy all of it and paste it again."),
        }
    }
}

impl std::error::Error for SettingsError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Shared {
    pub settings: Map<String, Value>,
    /// Settings with a value this version does not know.
    pub skipped: Vec<&'static str>,
}

fn baseline() -> Value {
    serde_json::from_str(BASELINE).unwrap_or_default()
}

/// The code of `settings`. Whatever is missing or makes no sense counts as something this platform lacks.
pub fn encode(settings: &Value) -> String {
    let base = baseline();
    let mut out = Vec::new();
    let (mut lacking, mut switches, mut no_switches) = (0u32, 0u32, 0u32);
    for (i, (name, kind)) in FIELDS.iter().enumerate() {
        match write(kind, &settings[name], &base[name]) {
            None => lacking |= 1 << i,
            Some(b) if Some(&b) == write(kind, &base[name], &base[name]).as_ref() => {}
            Some(b) => put(&mut out, i + 1, &b),
        }
    }
    for (i, name) in SWITCHES.iter().enumerate() {
        match settings[name].as_bool() {
            None => no_switches |= 1 << i,
            Some(on) => switches |= u32::from(Some(on) != base[name].as_bool()) << i,
        }
    }
    for (id, bytes) in [(SWITCHES_ID, small(switches)), (LACKING_ID, small(lacking)), (LACKING_SWITCHES_ID, small(no_switches))] {
        if !bytes.is_empty() {
            put(&mut out, id, &bytes);
        }
    }
    seal(&out)
}

fn seal(fields: &[u8]) -> String {
    let mut bytes = vec![1];
    bytes.extend_from_slice(&checksum(fields));
    bytes.extend_from_slice(fields);
    let digits = rebase(&bytes, 256, 62);
    format!("{PREFIX}{}", digits.iter().map(|&d| DIGITS[d as usize] as char).collect::<String>())
}

/// The settings in a code, which may have other text around it or be broken over lines.
pub fn decode(text: &str) -> Result<Shared, SettingsError> {
    let Some(at) = text.find(PREFIX) else {
        return Err(if text.contains(crate::code::PREFIX) {
            SettingsError::RoomCode
        } else if text.trim_start().strip_prefix("RTS").is_some_and(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('-')) {
            SettingsError::Newer
        } else {
            SettingsError::NotCode
        });
    };
    let rest = &text[at + PREFIX.len()..];
    let digits = |joined: bool| -> Vec<u8> {
        rest.bytes().filter(|b| !(joined && b.is_ascii_whitespace())).map_while(|b| DIGITS.iter().position(|&d| d == b)).map(|d| d as u8).take(MAX_DIGITS + 1).collect()
    };
    let fields = open(&digits(false)).or_else(|| open(&digits(true))).ok_or(SettingsError::Damaged)?;
    read_fields(&fields).ok_or(SettingsError::Damaged)
}

fn open(digits: &[u8]) -> Option<Vec<u8>> {
    if digits.len() > MAX_DIGITS {
        return None;
    }
    let bytes = rebase(digits, 62, 256);
    let (sum, fields) = bytes.strip_prefix(&[1])?.split_at_checked(CHECKSUM_LEN)?;
    (sum == checksum(fields)).then(|| fields.to_vec())
}

fn read_fields(fields: &[u8]) -> Option<Shared> {
    let base = baseline();
    let mut found: [Option<&[u8]>; LACKING_SWITCHES_ID + 1] = [None; LACKING_SWITCHES_ID + 1];
    let mut r = Reader(fields);
    while !r.0.is_empty() {
        let head = r.byte()?;
        let len = match head & 7 {
            7 => r.varint()? as usize,
            n => n as usize,
        };
        let bytes = r.take(len)?;
        if let Some(f) = found.get_mut(head as usize >> 3) {
            *f = Some(bytes);
        }
    }
    let bits = |id: usize| found[id].map_or(Some(0), whole);
    let (lacking, switches, no_switches) = (bits(LACKING_ID)?, bits(SWITCHES_ID)?, bits(LACKING_SWITCHES_ID)?);
    let mut settings = Map::new();
    let mut skipped = Vec::new();
    for (i, (name, kind)) in FIELDS.iter().enumerate() {
        if lacking >> i & 1 == 1 {
            continue;
        }
        let value = match found[i + 1] {
            Some(bytes) => read(kind, bytes, &base[name])?,
            None => Some(base[name].clone()),
        };
        match value {
            Some(v) => drop(settings.insert(name.to_string(), v)),
            None => skipped.push(*name),
        }
    }
    for (i, name) in SWITCHES.iter().enumerate() {
        if no_switches >> i & 1 == 0 {
            settings.insert(name.to_string(), json!((switches >> i & 1 == 1) != (base[name] == true)));
        }
    }
    Some(Shared { settings, skipped })
}

/// `value` in bytes, or None if it is not one that can be written.
fn write(kind: &Kind, value: &Value, base: &Value) -> Option<Vec<u8>> {
    match kind {
        Kind::Number(lo, hi) => {
            let cents = (finite(value)?.clamp(*lo, *hi) * 100.0).round() as u32;
            Some(small(if cents % 100 == 0 { cents / 100 * 2 } else { cents * 2 + 1 }))
        }
        Kind::Whole(hi) => Some(small(finite(value)?.clamp(0.0, *hi) as u32)),
        Kind::Pick(names) => Some(small(place(names, value.as_str()?)? as u32)),
        Kind::Colour => {
            let hex = value.as_str()?.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
            Some(u32::from_str_radix(hex, 16).ok()?.to_be_bytes()[1..].to_vec())
        }
        Kind::Skin => {
            let skin = value.as_str()?;
            match skin.strip_prefix(FILE) {
                Some(file) if named(file) && !file.is_empty() => Some([&[OTHER], file.as_bytes()].concat()),
                Some(_) => None,
                None => Some(vec![place(&SKINS, skin)? as u8]),
            }
        }
        Kind::Name => value.as_str().filter(|n| named(n)).map(|n| n.as_bytes().to_vec()),
        Kind::Keys | Kind::Pad => {
            let map = value.as_object()?;
            let mut out = Vec::new();
            for action in GameAction::ALL {
                let list = |of: &Value| -> Vec<u8> {
                    let names = of.as_array().into_iter().flatten().filter_map(Value::as_str);
                    let codes: Vec<Vec<u8>> =
                        names.filter_map(|n| if matches!(kind, Kind::Keys) { key_code(n) } else { Some(vec![pad_code(n)?]) }).take(MAX_KEYS).collect();
                    [vec![(action as u8) << 4 | codes.len() as u8], codes.concat()].concat()
                };
                let Some(own) = map.get(action.id()).filter(|v| v.is_array()).map(list) else { continue };
                if own != list(&base[action.id()]) {
                    out.extend(own);
                }
            }
            Some(out)
        }
        Kind::Shortcuts => {
            let map = value.as_object()?;
            let mut out = Vec::new();
            for (i, id) in SHORTCUTS.iter().enumerate() {
                let Some(chord) = map.get(*id).and_then(Value::as_str) else { continue };
                if Some(chord) == base[id].as_str() {
                    continue;
                }
                let (held, key) = chord.rsplit_once('+').unwrap_or(("", chord));
                let mods = CHORD.iter().enumerate().fold(0, |m, (n, name)| m | u8::from(held.split('+').any(|h| h == *name)) << n);
                let key = key_code(key);
                out.push((i as u8) << 4 | if key.is_some() { 8 | mods } else { 0 });
                out.extend(key.unwrap_or_default());
            }
            Some(out)
        }
        Kind::Weights => {
            let map = value.as_object()?;
            let mut out = Vec::new();
            for (i, (name, lo, hi)) in WEIGHTS.iter().enumerate() {
                let Some(v) = map.get(*name).and_then(finite) else { continue };
                let cents = (v.clamp(*lo, *hi) * 100.0).round() as i32;
                out.push(i as u8);
                put_varint(&mut out, (cents << 1 ^ cents >> 31) as u32);
            }
            Some(out)
        }
    }
}

/// The value of `bytes`: None if they are not one at all, and Some(None) for one this version does not know.
fn read(kind: &Kind, bytes: &[u8], base: &Value) -> Option<Option<Value>> {
    let mut r = Reader(bytes);
    let value = match kind {
        Kind::Number(lo, hi) => {
            let n = whole(bytes)?;
            let v = if n % 2 == 0 { (n / 2) as f64 } else { (n / 2) as f64 / 100.0 };
            Some(number(v.clamp(*lo, *hi)))
        }
        Kind::Whole(hi) => Some(whole(bytes)? as f64).filter(|n| n <= hi).map(number),
        Kind::Pick(names) => names.get(whole(bytes)? as usize).map(|n| json!(n)),
        Kind::Colour => {
            let [red, green, blue]: [u8; 3] = bytes.try_into().ok()?;
            Some(json!(format!("#{red:02x}{green:02x}{blue:02x}")))
        }
        Kind::Skin => match r.byte()? {
            OTHER => Some(std::str::from_utf8(r.0).ok()?).filter(|n| named(n) && !n.is_empty()).map(|n| json!(format!("{FILE}{n}"))),
            i => SKINS.get(i as usize).map(|n| json!(n)),
        },
        Kind::Name => Some(std::str::from_utf8(bytes).ok()?).filter(|n| named(n)).map(|n| json!(n)),
        Kind::Keys | Kind::Pad => {
            let mut map = base.as_object()?.clone();
            while !r.0.is_empty() {
                let head = r.byte()?;
                let mut names = Vec::new();
                for _ in 0..head & 15 {
                    let name = if matches!(kind, Kind::Keys) { r.key()? } else { pad_name(r.byte()?) };
                    names.extend(name.map(Value::String));
                }
                names.truncate(MAX_KEYS);
                if let Some(action) = GameAction::from_u8(head >> 4) {
                    map.insert(action.id().into(), names.into());
                }
            }
            // A key does one thing: the first that has it keeps it.
            let mut used: Vec<Value> = Vec::new();
            for action in GameAction::ALL {
                if let Some(list) = map.get_mut(action.id()).and_then(Value::as_array_mut) {
                    list.retain(|k| !used.contains(k));
                    used.extend_from_slice(list);
                }
            }
            Some(map.into())
        }
        Kind::Shortcuts => {
            let mut map = base.as_object()?.clone();
            while !r.0.is_empty() {
                let head = r.byte()?;
                let key = if head & 8 != 0 { r.key()? } else { None };
                let Some(id) = SHORTCUTS.get(head as usize >> 4) else { continue };
                let mut chord = String::new();
                if let Some(key) = key {
                    for (_, name) in CHORD.iter().enumerate().filter(|(n, _)| head >> n & 1 == 1) {
                        chord += name;
                        chord.push('+');
                    }
                    chord += &key;
                }
                map.insert(id.to_string(), chord.into());
            }
            Some(map.into())
        }
        Kind::Weights => {
            let mut map = Map::new();
            while !r.0.is_empty() {
                let i = r.byte()? as usize;
                let n = r.varint()?;
                let v = ((n >> 1) as i32 ^ -((n & 1) as i32)) as f64 / 100.0;
                if let Some((name, lo, hi)) = WEIGHTS.get(i) {
                    map.insert(name.to_string(), number(v.clamp(*lo, *hi)));
                }
            }
            Some(map.into())
        }
    };
    Some(value)
}

/// `encode`, from JSON.
pub fn code_of(settings: &str) -> String {
    encode(&serde_json::from_str(settings).unwrap_or_default())
}

/// `decode`, as JSON: {settings, skipped, about}, with `about` as rows of what the code holds, or {error}.
pub fn read_code(text: &str) -> String {
    match decode(text) {
        Ok(s) => json!({ "about": about(&s.settings), "settings": s.settings, "skipped": s.skipped }),
        Err(e) => json!({ "error": e.to_string() }),
    }
    .to_string()
}

/// What settings come to, in a few words: rows of a name and what it is.
fn about(s: &Map<String, Value>) -> Vec<[String; 2]> {
    let base = baseline();
    let of = |name: &str| s.get(name).unwrap_or(&Value::Null);
    let num = |name: &str| of(name).as_f64().unwrap_or_default();
    let ms = |v: f64| if v > 0.0 { format!("{v} ms") } else { "instant".into() };
    let sdf = if num("sdf") >= SDF_INSTANT { "instant".into() } else { format!("{}×", num("sdf")) };
    let mut rows = vec![["Handling", &format!("DAS {} ms · ARR {} · SDF {sdf}", num("das"), ms(num("arr")))].map(String::from)];
    let mut row = |name: &str, parts: Vec<String>| {
        if !parts.is_empty() {
            rows.push([name.to_string(), parts.join(" · ")]);
        }
    };
    let changed = |name: &str| GameAction::ALL.iter().filter(|a| of(name)[a.id()] != base[name][a.id()]).count();
    let moves = |n: usize, what: &str| match n {
        0 => format!("standard {what}"),
        1 => format!("{what} for 1 move changed"),
        n => format!("{what} for {n} moves changed"),
    };
    row("Controls", vec![moves(changed("keys"), "keys"), moves(changed("pad"), "buttons")]);
    row("Pieces", of("randomizer").as_u64().and_then(|i| Randomizer::ALL.get(i as usize)).map(|r| r.name().to_string()).into_iter().collect());
    let text = |name: &str| of(name).as_str().filter(|t| !t.is_empty()).map(|t| t.strip_prefix(FILE).unwrap_or(t).to_string());
    let theme = text("theme").map(|t| format!("{t} theme"));
    row("Look", theme.into_iter().chain(text("skin").map(|t| format!("{t} skin"))).collect());
    let volume = if num("volume") > 0.0 { format!("{}%", num("volume")) } else { "muted".into() };
    row("Sound", text("pack").or(text("voice")).into_iter().chain([volume]).collect());
    rows
}

fn finite(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// Whole numbers without a fraction, so that they read as the settings do.
fn number(v: f64) -> Value {
    if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
}

fn place(names: &[&str], name: &str) -> Option<usize> {
    names.iter().position(|n| *n == name)
}

/// Whether it can be the name of a skin's file or a sound pack: never a path, as it comes from a stranger.
fn named(n: &str) -> bool {
    n.len() <= MAX_NAME && n != "." && n != ".." && !n.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
}

fn key_code(name: &str) -> Option<Vec<u8>> {
    if let Some(i) = KEYS.split_ascii_whitespace().position(|k| k == name) {
        return Some(vec![i as u8]);
    }
    key_named(name).then(|| [&[OTHER, name.len() as u8], name.as_bytes()].concat())
}

/// Esc leaves whatever is open, and is never a key to play with.
fn key_named(name: &str) -> bool {
    (1..=MAX_KEY).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric()) && name != "Escape" && name != "Unidentified"
}

fn pad_code(name: &str) -> Option<u8> {
    if let Some(n) = name.strip_prefix('b') {
        return n.parse().ok().filter(|n| *n < PAD_AXES);
    }
    let axis = name.strip_prefix('a')?;
    let (n, up) = axis.strip_suffix('+').map(|n| (n, 1)).or(axis.strip_suffix('-').map(|n| (n, 0)))?;
    n.parse::<u8>().ok().filter(|n| *n < 32).map(|n| PAD_AXES + n * 2 + up)
}

fn pad_name(code: u8) -> Option<String> {
    match code {
        0..PAD_AXES => Some(format!("b{code}")),
        PAD_AXES..128 => Some(format!("a{}{}", (code - PAD_AXES) / 2, if code % 2 == 1 { '+' } else { '-' })),
        _ => None,
    }
}

/// A number in as few bytes as it takes, low ones first: none for 0.
fn small(n: u32) -> Vec<u8> {
    let used = 4 - n.leading_zeros() as usize / 8;
    n.to_le_bytes()[..used].to_vec()
}

fn whole(bytes: &[u8]) -> Option<u32> {
    let mut b = [0; 4];
    b.get_mut(..bytes.len())?.copy_from_slice(bytes);
    Some(u32::from_le_bytes(b))
}

fn put(out: &mut Vec<u8>, id: usize, bytes: &[u8]) {
    if bytes.len() < 7 {
        out.push((id as u8) << 3 | bytes.len() as u8);
    } else {
        out.push((id as u8) << 3 | 7);
        put_varint(out, bytes.len() as u32);
    }
    out.extend_from_slice(bytes);
}

fn put_varint(out: &mut Vec<u8>, mut n: u32) {
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

/// FNV-1a.
fn checksum(fields: &[u8]) -> [u8; CHECKSUM_LEN] {
    let h = PREFIX.bytes().chain(fields.iter().copied()).fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    let b = (h ^ h >> 24).to_le_bytes();
    [b[0], b[1], b[2]]
}

/// The digits of a number written in base `from`, highest first, in base `to`.
fn rebase(digits: &[u8], from: u32, to: u32) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &d in digits {
        let mut carry = d as u32;
        for o in out.iter_mut() {
            carry += *o as u32 * from;
            *o = (carry % to) as u8;
            carry /= to;
        }
        while carry > 0 {
            out.push((carry % to) as u8);
            carry /= to;
        }
    }
    out.reverse();
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn varint(&mut self) -> Option<u32> {
        let mut n = 0u64;
        for i in 0..5 {
            let b = self.byte()?;
            n |= (b as u64 & 127) << (7 * i);
            if b < 128 {
                return u32::try_from(n).ok();
            }
        }
        None
    }

    /// A key, or Some(None) for one this version does not know.
    fn key(&mut self) -> Option<Option<String>> {
        let i = self.byte()?;
        if i != OTHER {
            return Some(KEYS.split_ascii_whitespace().nth(i as usize).map(String::from));
        }
        let n = self.byte()? as usize;
        let name = std::str::from_utf8(self.take(n)?).ok()?;
        Some(key_named(name).then(|| name.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use riceltris_core::{sfx::Voice, skin::BUILTIN};

    /// The defaults before these.
    fn before() -> Value {
        let mut s = baseline();
        (s["das"], s["arr"], s["sdf"], s["volume"]) = (json!(100), json!(0), json!(10_000), json!(60));
        s
    }

    /// Everything changed from the baseline, with every kind of value.
    fn odd() -> Value {
        json!({
            "das": 133.33, "arr": 0, "sdf": 10_000, "volume": 0, "randomizer": 2, "theme": "light", "accent": "#22d0ee",
            "skin": "file:my skin é.png", "voice": "Chiptune", "pack": "tetr io", "touch": "buttons", "bot_pps": 2.7, "bot_think": 50,
            "bot_params": { "node_limit": 300_000, "exploration": 0.65, "holes": -4.5, "all_clear": 0 },
            "input_hud": false, "shake": false, "effects": false, "parallax": false, "versus_intro": false, "scuffed": true, "bot_turn_based": false,
            "keys": {
                "move_left": ["KeyA"], "move_right": ["KeyD"], "soft_drop": ["KeyS", "Numpad2"], "hard_drop": ["Space"], "rotate_ccw": [],
                "rotate_cw": ["ArrowRight"], "rotate_180": ["LaunchMail"], "hold": ["ShiftLeft"], "restart": ["F4"]
            },
            "pad": {
                "move_left": ["b14"], "move_right": ["b15"], "soft_drop": ["a5+"], "hard_drop": ["b12"], "rotate_ccw": ["b0", "b2"],
                "rotate_cw": ["b1"], "rotate_180": [], "hold": ["b6", "a2-"], "restart": ["b8"]
            },
            "shortcuts": { "search": "Mod+Alt+Shift+Slash", "settings": "" }
        })
    }

    fn back(s: &Value) -> Value {
        Value::Object(decode(&encode(s)).unwrap().settings)
    }

    fn close(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| close(v, w))),
            _ => a == b,
        }
    }

    #[test]
    fn settings_round_trip_in_one_plain_word() {
        for s in [baseline(), before(), odd()] {
            let code = encode(&s);
            assert!(close(&back(&s), &s), "{code}\n{}\n{s}", back(&s));
            assert!(code.strip_prefix(PREFIX).unwrap().bytes().all(|b| b.is_ascii_alphanumeric()), "{code}");
        }
        assert!(encode(&baseline()).len() <= 12);
        assert!(encode(&before()).len() <= 24);
    }

    /// Codes already in players' hands: these must never change, nor what they mean.
    #[test]
    fn known_codes_keep_their_meaning() {
        for (code, s) in [(BASE_CODE, baseline()), (BEFORE_CODE, before()), (ODD_CODE, odd())] {
            assert_eq!(encode(&s), code);
            assert!(close(&Value::Object(decode(code).unwrap().settings), &s), "{code}");
        }
    }

    #[test]
    fn a_code_is_found_in_what_was_pasted() {
        let code = encode(&odd());
        let want = decode(&code).unwrap();
        let (a, b) = code.split_at(20);
        for text in [format!("  {code}\n"), format!("mine: {code} try it"), format!("`{code}`"), format!("{a}\n  {b}\r\n")] {
            assert_eq!(decode(&text), Ok(want.clone()), "{text}");
        }
    }

    #[test]
    fn what_is_no_code_says_so() {
        assert_eq!(decode(""), Err(SettingsError::NotCode));
        assert_eq!(decode("das 120"), Err(SettingsError::NotCode));
        assert_eq!(decode("RT1-AAarxmvZ"), Err(SettingsError::RoomCode));
        assert_eq!(decode("RTS2-abc"), Err(SettingsError::Newer));
        assert_eq!(decode(PREFIX), Err(SettingsError::Damaged));
        assert_eq!(decode(&format!("{PREFIX}{}", "z".repeat(100_000))), Err(SettingsError::Damaged));
        assert!(read_code("x").contains("error"));
    }

    #[test]
    fn a_damaged_code_is_turned_away() {
        for code in [encode(&before()), encode(&odd())] {
            for i in PREFIX.len()..code.len() {
                assert_eq!(decode(&code[..i]), Err(SettingsError::Damaged), "cut at {i}");
                for d in DIGITS.iter().filter(|&&d| d != code.as_bytes()[i]) {
                    let bad = format!("{}{}{}", &code[..i], *d as char, &code[i + 1..]);
                    assert_eq!(decode(&bad), Err(SettingsError::Damaged), "{bad}");
                }
                if i + 1 < code.len() && code.as_bytes()[i] != code.as_bytes()[i + 1] {
                    let mut bad = code.clone().into_bytes();
                    bad.swap(i, i + 1);
                    assert_eq!(decode(std::str::from_utf8(&bad).unwrap()), Err(SettingsError::Damaged));
                }
            }
        }
    }

    /// Fields nobody's game would write, under a checksum that is right.
    #[test]
    fn hostile_fields_are_checked() {
        let one = |id: usize, bytes: &[u8]| {
            let mut f = Vec::new();
            put(&mut f, id, bytes);
            decode(&seal(&f))
        };
        let of = |id: usize, bytes: &[u8]| one(id, bytes).unwrap().settings;
        let id = |name: &str| FIELDS.iter().position(|f| f.0 == name).unwrap() + 1;
        assert_eq!(of(id("das"), &[255; 4])["das"], json!(5000));
        assert_eq!(of(id("sdf"), &[])["sdf"], json!(1));
        assert_eq!(of(id("volume"), &[255, 255])["volume"], json!(100));
        assert_eq!(one(id("das"), &[1; 5]), Err(SettingsError::Damaged));
        assert_eq!(one(id("accent"), &[1, 2]), Err(SettingsError::Damaged));
        assert_eq!(one(id("pack"), &[0xff, 0xfe]), Err(SettingsError::Damaged));
        for name in ["../../etc/passwd", "a\\b", "..", "a\nb", "voice:Clean"] {
            assert_eq!(one(id("pack"), name.as_bytes()).unwrap().skipped, ["pack"], "{name}");
            assert_eq!(one(id("skin"), &[&[OTHER], name.as_bytes()].concat()).unwrap().skipped, ["skin"], "{name}");
        }
        // Seven keys promised and none there; a length past the end; a varint without one.
        assert_eq!(one(id("keys"), &[7]), Err(SettingsError::Damaged));
        assert_eq!(decode(&seal(&[8 | 5, 1])), Err(SettingsError::Damaged));
        assert_eq!(decode(&seal(&[8 | 7, 255, 255, 255, 255, 255, 255])), Err(SettingsError::Damaged));
        // A key given to two moves stays with the first, and Esc or markup is no key.
        let keys = of(id("keys"), &[0x01, 40, 0x11, 40])["keys"].clone();
        assert_eq!((&keys["move_left"], &keys["move_right"], &keys["hard_drop"]), (&json!(["Space"]), &json!([]), &json!([])));
        let named = |n: &str| of(id("keys"), &[&[0x01, OTHER, n.len() as u8], n.as_bytes()].concat())["keys"]["move_left"].clone();
        assert_eq!((named("Escape"), named("<b>"), named("LaunchMail")), (json!([]), json!([]), json!(["LaunchMail"])));
        assert_eq!(of(id("bot_params"), &[2, 255, 255, 255, 255, 15])["bot_params"]["holes"], json!(-1000));
    }

    #[test]
    fn no_fields_at_all_make_it_panic() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as u8
        };
        for n in 0..20_000 {
            let fields: Vec<u8> = (0..n % 60).map(|_| next()).collect();
            let _ = read_code(&seal(&fields));
        }
    }

    #[test]
    fn what_a_newer_version_adds_is_passed_over() {
        let mut fields = Vec::new();
        put(&mut fields, 1, &small(90 * 2));
        put(&mut fields, 30, b"something longer than seven");
        put(&mut fields, 6, &[9]);
        put(&mut fields, SWITCHES_ID, &small(1 << 1 | 1 << 20));
        put(&mut fields, LACKING_ID, &small(1 << 30));
        // A key, an action, a shortcut and a weight from longer tables.
        put(&mut fields, 12, &[0x02, 0, 250, 0xf1, 3]);
        put(&mut fields, 14, &[0x78, 3]);
        put(&mut fields, 17, &[200, 4]);
        let s = decode(&seal(&fields)).unwrap();
        assert_eq!(s.skipped, ["theme"]);
        assert!(!s.settings.contains_key("theme"));
        assert_eq!((&s.settings["das"], &s.settings["shake"], &s.settings["arr"]), (&json!(90), &json!(false), &json!(5)));
        assert_eq!(s.settings["keys"]["move_left"], json!(["KeyA"]));
        assert_eq!(s.settings["shortcuts"], baseline()["shortcuts"]);
        assert_eq!(s.settings["bot_params"], json!({}));
    }

    #[test]
    fn what_a_platform_lacks_is_left_alone() {
        let mut s = baseline();
        for name in ["accent", "touch", "scuffed"] {
            s.as_object_mut().unwrap().remove(name);
        }
        s["name"] = json!("someone");
        s["volume_unmuted"] = json!(80);
        s["theme"] = json!(7);
        let got = decode(&encode(&s)).unwrap();
        assert_eq!(got.skipped, [""; 0]);
        for name in ["accent", "touch", "scuffed", "name", "volume_unmuted", "theme"] {
            assert!(!got.settings.contains_key(name), "{name}");
        }
        assert!(got.settings.contains_key("shake"));
    }

    #[test]
    fn every_built_in_has_its_place() {
        assert_eq!(BUILTIN.iter().map(|s| s.name).collect::<Vec<_>>(), SKINS);
        let voices = json!(Voice::ALL.map(|v| v.name()));
        assert!(matches!(FIELDS[8], ("voice", Kind::Pick(names)) if json!(names) == voices));
        assert!(matches!(FIELDS[4], ("randomizer", Kind::Whole(n)) if n as usize + 1 == Randomizer::ALL.len()));
        assert!(KEYS.split_ascii_whitespace().count() < OTHER as usize);
        let base = baseline();
        assert!(FIELDS.iter().map(|f| f.0).chain(SWITCHES).all(|n| !base[n].is_null()));
    }

    #[test]
    fn it_says_what_it_holds() {
        let s: Value = serde_json::from_str(&read_code(&encode(&odd()))).unwrap();
        assert_eq!(s["about"][0], json!(["Handling", "DAS 133.33 ms · ARR instant · SDF instant"]));
        assert_eq!(s["about"][1], json!(["Controls", "keys for 8 moves changed · buttons for 6 moves changed"]));
        assert_eq!(s["about"][4], json!(["Sound", "tetr io · muted"]));
    }

    const BASE_CODE: &str = "RTS1-1lGbt";
    const BEFORE_CODE: &str = "RTS1-ZEgS1IWYVvvRglM";
    const ODD_CODE: &str = "RTS1-tGJdz2TdMSczLmyC2z2myWsrbi3XIlhJfQ7UJsUommWGBwKCvQLv2JfmvMeNQ415pQzZzRm29uhkkClo04agfPFex3dl5EcFiRlkYe7Ey4XTu7t8CBEuNBhXOqTVB08biGXqCWuoxM3uSVTPI8XGaZJm3sqXqzuB";
}
