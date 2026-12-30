use std::collections::BTreeMap;
use std::path::PathBuf;

use riceltris_bot::{BotConfig, MAX_NODES_PER_MOVE};
use riceltris_core::{Config, GameAction, GameMode, Randomizer};
use serde::{Deserialize, Serialize};

pub const SDF_INSTANT: f64 = 10_000.0;
pub const MAX_DAS_MS: f64 = 500.0;
pub const MAX_ARR_MS: f64 = 100.0;
pub const MIN_BOT_PPS: f64 = 0.2;
pub const MAX_BOT_PPS: f64 = 10.0;
const LEGACY_SDF_INSTANT: f64 = 41.0;
pub const SDF_STEPS: [f64; 22] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0, 40.0, 60.0, 80.0, 100.0, 150.0, 200.0,
    300.0, 500.0, SDF_INSTANT,
];

fn migrate_legacy_sdf(sdf: f64) -> f64 {
    if sdf == LEGACY_SDF_INSTANT { SDF_INSTANT } else { sdf }
}

pub fn step_sdf(sdf: f64, dir: i32) -> f64 {
    let i = SDF_STEPS.iter().rposition(|&v| v <= sdf + 1e-9).unwrap_or(0) as i32;
    SDF_STEPS[(i + dir).clamp(0, SDF_STEPS.len() as i32 - 1) as usize]
}

const MAX_BINDINGS: usize = 4;

pub const MODES: &[(&str, GameMode)] = &[
    ("sprint40", GameMode::Sprint { lines: 40 }),
    ("blitz", GameMode::BLITZ_2MIN),
    ("cheese100", GameMode::Cheese { rows: 100 }),
    ("zen", GameMode::Zen),
    ("versus", GameMode::Versus),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default = "Settings::before")]
pub struct Settings {
    pub name: String,
    pub passthrough: riceltris_net::protocol::Passthrough,
    pub host_port: u16,
    pub public_ip: String,
    pub mode: String,
    pub randomizer: String,
    pub das_ms: f64,
    pub arr_ms: f64,
    pub sdf: f64,
    pub volume: f64,
    pub sound_pack: String,
    pub skin: String,
    pub bot_turn_based: bool,
    pub bot_pps: f64,
    pub cold_clear: ColdClearSettings,
    pub keys: BTreeMap<String, Vec<String>>,
    pub gamepad: BTreeMap<String, Vec<String>>,
    pub input_display: bool,
    /// Whether the countdown of a versus game announces who plays whom.
    pub versus_intro: bool,
}

fn table(pairs: &[(GameAction, &[&str])]) -> BTreeMap<String, Vec<String>> {
    pairs.iter().map(|(a, k)| (a.id().to_string(), k.iter().map(|s| s.to_string()).collect())).collect()
}

pub fn default_keys() -> BTreeMap<String, Vec<String>> {
    use GameAction::*;
    table(&[
        (MoveLeft, &["Left"]),
        (MoveRight, &["Right"]),
        (SoftDrop, &["Down"]),
        (HardDrop, &["Space"]),
        (RotateCcw, &["z"]),
        (RotateCw, &["x", "Up"]),
        (Rotate180, &["a"]),
        (Hold, &["c", "LShift", "RShift"]),
        (Restart, &["r"]),
    ])
}

pub fn default_gamepad() -> BTreeMap<String, Vec<String>> {
    use GameAction::*;
    table(&[
        (MoveLeft, &["DpadLeft", "LStickLeft"]),
        (MoveRight, &["DpadRight", "LStickRight"]),
        (SoftDrop, &["DpadDown", "LStickDown"]),
        (HardDrop, &["DpadUp"]),
        (RotateCcw, &["A"]),
        (RotateCw, &["B"]),
        (Rotate180, &["Y"]),
        (Hold, &["LB", "RB"]),
        (Restart, &["Back"]),
    ])
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: String::new(),
            passthrough: Default::default(),
            host_port: 0,
            public_ip: String::new(),
            mode: "versus".into(),
            randomizer: Randomizer::SevenBag.id().into(),
            das_ms: 120.0,
            arr_ms: 5.0,
            sdf: 300.0,
            volume: 40.0,
            sound_pack: String::new(),
            skin: String::new(),
            bot_turn_based: true,
            bot_pps: 1.5,
            cold_clear: ColdClearSettings::default(),
            keys: default_keys(),
            gamepad: default_gamepad(),
            input_display: true,
            versus_intro: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ColdClearSettings {
    pub think_ms: f64,
    pub config: BotConfig,
}

impl Default for ColdClearSettings {
    fn default() -> Self {
        Self { think_ms: 0.0, config: BotConfig::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CcField {
    ThinkMs,
    NodeLimit,
    Exploration,
    Holes,
    Height,
    WellDepth,
    Quad,
    TSpinDouble,
    Combo,
    BackToBack,
    PerfectClear,
}

pub const CC_FIELDS: [CcField; 11] = [
    CcField::ThinkMs,
    CcField::NodeLimit,
    CcField::Exploration,
    CcField::Holes,
    CcField::Height,
    CcField::WellDepth,
    CcField::Quad,
    CcField::TSpinDouble,
    CcField::Combo,
    CcField::BackToBack,
    CcField::PerfectClear,
];

const NODE_LADDER: [u64; 11] = [1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 300_000, 500_000, 1_000_000, MAX_NODES_PER_MOVE];

impl CcField {
    pub fn label(self) -> &'static str {
        match self {
            CcField::ThinkMs => "Think time",
            CcField::NodeLimit => "Search limit",
            CcField::Exploration => "Exploration",
            CcField::Holes => "Holes",
            CcField::Height => "Height",
            CcField::WellDepth => "Well depth",
            CcField::Quad => "Quad",
            CcField::TSpinDouble => "T-spin double",
            CcField::Combo => "Combo",
            CcField::BackToBack => "Back-to-back",
            CcField::PerfectClear => "All clear",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            CcField::ThinkMs => "pause before each move",
            CcField::NodeLimit => "lower = weaker",
            CcField::Exploration => "search breadth",
            CcField::Holes | CcField::Height => "penalty weight",
            _ => "reward weight",
        }
    }

    pub fn value(self, cc: &ColdClearSettings) -> String {
        let w = &cc.config.freestyle_weights;
        match self {
            CcField::ThinkMs => format!("{:.0} ms", cc.think_ms),
            CcField::NodeLimit => match cc.config.node_limit {
                MAX_NODES_PER_MOVE.. => "max (3M)".into(),
                n if n >= 1_000_000 => format!("{}M nodes", n / 1_000_000),
                n => format!("{}k nodes", n as f64 / 1000.0),
            },
            CcField::Exploration => format!("{:.2}", cc.config.freestyle_exploitation),
            CcField::Holes => format!("{:.1}", w.holes),
            CcField::Height => format!("{:.1}", w.height),
            CcField::WellDepth => format!("{:.1}", w.tetris_well_depth),
            CcField::Quad => format!("{:.1}", w.normal_clears[4]),
            CcField::TSpinDouble => format!("{:.1}", w.spin_clears[2]),
            CcField::Combo => format!("{:.1}", w.combo_attack),
            CcField::BackToBack => format!("{:.1}", w.back_to_back_clear),
            CcField::PerfectClear => format!("{:.1}", w.perfect_clear),
        }
    }

    pub fn adjust(self, cc: &mut ColdClearSettings, dir: i32, fine: bool) -> bool {
        let d = dir as f32 * if fine { 0.1 } else { 0.5 };
        let round = |v: f32| (v * 10.0).round() / 10.0;
        let w = &mut cc.config.freestyle_weights;
        match self {
            CcField::ThinkMs => {
                cc.think_ms = (cc.think_ms + dir as f64 * if fine { 10.0 } else { 100.0 }).clamp(0.0, 5000.0);
                return false;
            }
            CcField::NodeLimit => {
                let i = NODE_LADDER.iter().position(|&n| n >= cc.config.node_limit).unwrap_or(NODE_LADDER.len() - 1) as i32;
                let i = (i + dir).clamp(0, NODE_LADDER.len() as i32 - 1);
                cc.config.node_limit = NODE_LADDER[i as usize];
            }
            CcField::Exploration => {
                let step = if fine { 0.01 } else { 0.05 };
                cc.config.freestyle_exploitation =
                    ((cc.config.freestyle_exploitation + dir as f64 * step) * 100.0).round() / 100.0;
                cc.config.freestyle_exploitation = cc.config.freestyle_exploitation.clamp(0.0, 5.0);
            }
            CcField::Holes => w.holes = round(w.holes + d),
            CcField::Height => w.height = round(w.height + d),
            CcField::WellDepth => w.tetris_well_depth = round(w.tetris_well_depth + d),
            CcField::Quad => w.normal_clears[4] = round(w.normal_clears[4] + d),
            CcField::TSpinDouble => w.spin_clears[2] = round(w.spin_clears[2] + d),
            CcField::Combo => w.combo_attack = round(w.combo_attack + d),
            CcField::BackToBack => w.back_to_back_clear = round(w.back_to_back_clear + d),
            CcField::PerfectClear => w.perfect_clear = round(w.perfect_clear + d),
        }
        true
    }
}

pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("riceltris").join("settings.toml"))
}

/// Settings from the text of their file. A value that can't be used gets its default, and the rest are kept.
fn parse(text: &str) -> Result<(Settings, Vec<String>), toml::de::Error> {
    if let Ok(s) = toml::from_str(text) {
        return Ok((s, Vec::new()));
    }
    let mut table: toml::Table = toml::from_str(text)?;
    let mut bad = Vec::new();
    table.retain(|k, v| {
        let good = toml::Table::from_iter([(k.to_string(), v.clone())]).try_into::<Settings>().is_ok();
        if !good {
            bad.push(k.to_string());
        }
        good
    });
    Ok((table.try_into()?, bad))
}

impl Settings {
    /// What a file that leaves something out means by it: the defaults from before they were made easier for new
    /// players, so that nobody's handling or volume changes under them.
    fn before() -> Self {
        Self { das_ms: 100.0, arr_ms: 0.0, sdf: SDF_INSTANT, volume: 60.0, ..Self::default() }
    }

    pub fn load() -> (Self, Option<String>) {
        let Some(p) = path() else { return (Self::default(), None) };
        match std::fs::read_to_string(&p) {
            Ok(text) => match parse(&text) {
                Ok((mut s, bad)) => {
                    s.sanitize();
                    (s, (!bad.is_empty()).then(|| format!("{} has values that can't be used, using defaults for: {}", p.display(), bad.join(", "))))
                }
                Err(e) => (Self::default(), Some(format!("{} is invalid, using defaults: {e}", p.display()))),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(e) => (Self::default(), Some(format!("could not read {}, using defaults: {e}", p.display()))),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let p = path().ok_or("no HOME directory")?;
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, text).map_err(|e| e.to_string())
    }

    fn sanitize(&mut self) {
        self.das_ms = self.das_ms.clamp(0.0, MAX_DAS_MS);
        self.arr_ms = self.arr_ms.clamp(0.0, MAX_ARR_MS);
        self.sdf = migrate_legacy_sdf(self.sdf).clamp(1.0, SDF_INSTANT);
        self.bot_pps = self.bot_pps.clamp(MIN_BOT_PPS, MAX_BOT_PPS);
        // No limit used to be the default, and was saved as 0 whether or not anyone had picked it.
        if self.cold_clear.config.node_limit == 0 {
            self.cold_clear.config.node_limit = BotConfig::default().node_limit;
        }
        if !MODES.iter().any(|(id, _)| *id == self.mode) {
            self.mode = "sprint40".into();
        }
        for a in GameAction::ALL {
            self.keys.entry(a.id().into()).or_default();
            self.gamepad.entry(a.id().into()).or_default();
        }
    }

    pub fn mode(&self) -> GameMode {
        MODES.iter().find(|(id, _)| *id == self.mode).map(|m| m.1).unwrap_or(GameMode::SPRINT_40)
    }

    pub fn sdf_value(&self) -> f64 {
        if self.sdf >= SDF_INSTANT { f64::INFINITY } else { self.sdf }
    }

    pub fn apply_handling(&self, c: &mut Config) {
        c.das_ms = self.das_ms;
        c.arr_ms = self.arr_ms;
        c.sdf = self.sdf_value();
    }

    pub fn randomizer(&self) -> Randomizer {
        Randomizer::from_id(&self.randomizer).unwrap_or_default()
    }

    pub fn cycle_randomizer(&mut self, dir: i32) {
        let all = Randomizer::ALL;
        let i = all.iter().position(|&r| r == self.randomizer()).unwrap_or(0) as i32;
        self.randomizer = all[(i + dir).rem_euclid(all.len() as i32) as usize].id().into();
    }

    pub fn host_options(&self) -> Result<riceltris_net::native::HostOptions, String> {
        let ip = self.public_ip.trim();
        let public_ip = if ip.is_empty() {
            None
        } else {
            Some(ip.parse().map_err(|_| format!("public IP {ip:?} is not an IP address"))?)
        };
        Ok(riceltris_net::native::HostOptions { port: self.host_port, public_ip })
    }

    pub fn config(&self) -> Config {
        let mut c = Config { mode: self.mode(), randomizer: self.randomizer(), ..Config::default() };
        self.apply_handling(&mut c);
        c
    }

    fn lookup(map: &BTreeMap<String, Vec<String>>, name: &str) -> Option<GameAction> {
        map.iter().find(|(_, v)| v.iter().any(|k| k == name)).and_then(|(a, _)| GameAction::from_id(a))
    }

    pub fn key_action(&self, name: &str) -> Option<GameAction> {
        Self::lookup(&self.keys, name)
    }

    pub fn pad_action(&self, name: &str) -> Option<GameAction> {
        Self::lookup(&self.gamepad, name)
    }

    fn bind(map: &mut BTreeMap<String, Vec<String>>, action: GameAction, name: &str) {
        for v in map.values_mut() {
            v.retain(|k| k != name);
        }
        let list = map.entry(action.id().into()).or_default();
        if list.len() >= MAX_BINDINGS {
            list.remove(0);
        }
        list.push(name.into());
    }

    pub fn bind_key(&mut self, action: GameAction, name: &str) {
        Self::bind(&mut self.keys, action, name);
    }

    pub fn bind_pad(&mut self, action: GameAction, name: &str) {
        Self::bind(&mut self.gamepad, action, name);
    }

    pub fn clear_bindings(&mut self, action: GameAction) {
        self.keys.entry(action.id().into()).or_default().clear();
        self.gamepad.entry(action.id().into()).or_default().clear();
    }

    pub fn reset_bindings(&mut self) {
        self.keys = default_keys();
        self.gamepad = default_gamepad();
    }

    pub fn keys_for(&self, action: GameAction) -> &[String] {
        self.keys.get(action.id()).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn pad_for(&self, action: GameAction) -> &[String] {
        self.gamepad.get(action.id()).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

pub fn key_label(name: &str) -> String {
    match name {
        "Left" => "←".into(),
        "Right" => "→".into(),
        "Up" => "↑".into(),
        "Down" => "↓".into(),
        n if n.chars().count() == 1 => n.to_uppercase(),
        n => n.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_files_get_turn_based_bot() {
        let s: Settings = toml::from_str("mode = \"versus\"\nbot_pps = 1.5\n").unwrap();
        assert!(s.bot_turn_based);
    }

    #[test]
    fn new_defaults_are_for_new_players_only() {
        let of = |s: &Settings| (s.das_ms, s.arr_ms, s.sdf, s.volume);
        assert_eq!(of(&Settings::default()), (120.0, 5.0, 300.0, 40.0));
        assert_eq!(of(&parse("name = \"ann\"\n").unwrap().0), (100.0, 0.0, SDF_INSTANT, 60.0));
        assert_eq!(of(&parse("das_ms = 87.0\nvolume = 15.0\n").unwrap().0), (87.0, 0.0, SDF_INSTANT, 15.0));
        let new = toml::to_string_pretty(&Settings::default()).unwrap();
        assert_eq!(of(&parse(&new).unwrap().0), (120.0, 5.0, 300.0, 40.0));
    }

    #[test]
    fn a_bad_value_leaves_the_rest() {
        let (s, bad) = parse("das_ms = \"fast\"\narr_ms = 2.0\nskin = \"Neon\"\n[keys]\nhold = [\"q\"]\n").unwrap();
        assert_eq!((s.das_ms, s.arr_ms, s.skin.as_str(), s.keys_for(GameAction::Hold)), (100.0, 2.0, "Neon", &["q".to_string()][..]));
        assert_eq!(bad, ["das_ms"]);
        assert!(parse("das_ms = = 3").is_err());
    }

    #[test]
    fn legacy_instant_sdf_still_means_instant() {
        let mut s: Settings = toml::from_str("sdf = 41.0\n").unwrap();
        s.sanitize();
        assert!(s.sdf_value().is_infinite());
        assert_eq!(step_sdf(SDF_INSTANT, -1), 500.0);
        assert_eq!(step_sdf(40.0, 1), 60.0);
        assert_eq!(step_sdf(7.0, 1), 8.0);
    }

    #[test]
    fn a_saved_search_without_a_limit_gets_the_default() {
        let mut s = Settings::default();
        assert_eq!(CcField::NodeLimit.value(&s.cold_clear), "300k nodes");
        s.cold_clear.config.node_limit = 0;
        let mut back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        back.sanitize();
        assert_eq!(back.cold_clear.config.node_limit, 300_000);
        for _ in 0..NODE_LADDER.len() {
            CcField::NodeLimit.adjust(&mut back.cold_clear, 1, false);
        }
        assert_eq!(CcField::NodeLimit.value(&back.cold_clear), "max (3M)");
        back.sanitize();
        assert_eq!(back.cold_clear.config.node_limit, MAX_NODES_PER_MOVE);
    }

    #[test]
    fn rebinding_moves_a_key_between_actions() {
        let mut s = Settings::default();
        assert_eq!(s.key_action("x"), Some(GameAction::RotateCw));
        s.bind_key(GameAction::Hold, "x");
        assert_eq!(s.key_action("x"), Some(GameAction::Hold));
        assert_eq!(s.keys_for(GameAction::RotateCw), ["Up"]);
    }

    #[test]
    fn settings_roundtrip_through_toml() {
        let s = Settings { sdf: 20.0, arr_ms: 5.0, ..Settings::default() };
        let back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.sdf_value(), 20.0);
        assert_eq!(Settings::default().sdf_value(), 300.0);
        assert_eq!(back.keys, s.keys);
        assert_eq!(back.cold_clear.config.freestyle_weights.holes, BotConfig::default().freestyle_weights.holes);
    }
}
