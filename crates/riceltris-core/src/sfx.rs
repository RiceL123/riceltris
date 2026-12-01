//! Procedural sound effects. Every cue is synthesized here (no audio assets),
//! so the terminal and Godot frontends sound the same and nothing needs a
//! license. Frontends call [`cue`] on each event and [`render`] the cue once,
//! caching the samples.

use crate::events::{GameEvent, SoundEvent};

pub const SAMPLE_RATE: u32 = 44_100;

/// A sound to play: `name` plus a variant (lines cleared, combo count, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cue {
    pub name: &'static str,
    pub variant: u32,
}

/// The sound (if any) for a game event. Line clears with a spin, back-to-back
/// or all clear emit several sound events; frontends may play them all.
pub fn cue(ev: &GameEvent) -> Option<Cue> {
    let (name, variant) = match ev {
        GameEvent::Sound(s) => match *s {
            SoundEvent::LineClear(n) => ("line_clear", n as u32),
            SoundEvent::Combo(n) => ("combo", n),
            s => (s.name(), 0),
        },
        GameEvent::Countdown(_) => ("countdown", 0),
        GameEvent::Started => ("go", 0),
        GameEvent::GarbageReceived { lines } => ("garbage", *lines),
        _ => return None,
    };
    Some(Cue { name, variant })
}

/// Every cue name `render` knows (for preloading).
pub const NAMES: &[&str] = &[
    "move", "rotate", "rotate_spin", "soft_drop", "hard_drop", "hold", "lock", "line_clear", "spin", "combo",
    "back_to_back", "all_clear", "top_out", "win", "countdown", "go", "garbage",
];

/// Which cue a sound-pack file replaces, from its file name without the
/// extension. Returns the cue name and the variant it is for (`None` = every
/// variant). Accepts riceltris names (`hard_drop`, `line_clear_4`, `combo_3`)
/// and the names TETR.IO / TETR.IO PLUS and Jstris packs commonly use
/// (`harddrop`, `clearquad`, `combo_3`, `allclear`, ...). Unknown names: `None`.
pub fn cue_for_file(stem: &str) -> Option<(&'static str, Option<u32>)> {
    let s = stem.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    // Numbered variants: combo_5, combo_5_power, line_clear_2, countdown3, ...
    let split_num = |prefix: &str| -> Option<u32> {
        let rest = s.strip_prefix(prefix)?;
        let rest = rest.strip_prefix('_').unwrap_or(rest);
        rest.split('_').next()?.parse().ok()
    };
    if let Some(n) = split_num("combo") {
        return Some(("combo", Some(n)));
    }
    if let Some(n) = split_num("line_clear") {
        return Some(("line_clear", Some(n)));
    }
    if s.starts_with("countdown") {
        return Some(("countdown", None));
    }
    if s.starts_with("btb_") && s != "btb_break" {
        return Some(("back_to_back", None));
    }
    Some(match s.as_str() {
        "move" | "shift" => ("move", None),
        "rotate" | "rotation" => ("rotate", None),
        "rotate_spin" | "spin" | "tspin" | "t_spin" | "spinend" => ("rotate_spin", None),
        "soft_drop" | "softdrop" => ("soft_drop", None),
        "hard_drop" | "harddrop" | "drop" => ("hard_drop", None),
        "hold" => ("hold", None),
        "lock" | "land" | "landing" | "floor" => ("lock", None),
        "line_clear" | "clearline" | "clear" | "linefall" | "erase" => ("line_clear", None),
        "single" | "clear1" | "erase1" => ("line_clear", Some(1)),
        "double" | "clear2" | "erase2" => ("line_clear", Some(2)),
        "triple" | "clear3" | "erase3" => ("line_clear", Some(3)),
        "clearquad" | "quad" | "tetris" | "clear4" | "erase4" => ("line_clear", Some(4)),
        "clearspin" | "spin_clear" | "tspin_clear" => ("spin", None),
        "combo" => ("combo", None),
        "back_to_back" | "b2b" | "clearbtb" | "btb" => ("back_to_back", None),
        "all_clear" | "allclear" | "perfect_clear" | "perfectclear" | "pc" => ("all_clear", None),
        "top_out" | "topout" | "gameover" | "game_over" | "lose" | "death" | "failure" => ("top_out", None),
        "win" | "finish" | "victory" | "complete" => ("win", None),
        "go" | "start" | "ready_go" => ("go", None),
        "garbage" | "garbagerise" | "garbage_in_small" | "garbage_in_medium" | "garbage_in_large" | "receive" => {
            ("garbage", None)
        }
        _ => return None,
    })
}

fn semitones(base: f32, n: f32) -> f32 {
    base * 2f32.powf(n / 12.0)
}

struct Synth {
    out: Vec<f32>,
    noise: u32,
}

impl Synth {
    fn new(secs: f32) -> Self {
        Self { out: vec![0.0; (secs * SAMPLE_RATE as f32) as usize], noise: 0x1234_5678 }
    }

    fn rand(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// A tone from `start` s lasting `dur` s, frequency sliding f0 -> f1,
    /// with a short attack and exponential decay. `square` mixes in a
    /// brighter square-ish wave (0..1).
    fn tone(&mut self, start: f32, dur: f32, f0: f32, f1: f32, amp: f32, decay: f32, square: f32) {
        let sr = SAMPLE_RATE as f32;
        let s0 = (start * sr) as usize;
        let n = (dur * sr) as usize;
        let mut phase = 0f32;
        for i in 0..n {
            let Some(o) = self.out.get_mut(s0 + i) else { break };
            let t = i as f32 / sr;
            let k = i as f32 / n as f32;
            let f = f0 + (f1 - f0) * k;
            phase = (phase + f / sr).fract();
            let sine = (phase * std::f32::consts::TAU).sin();
            let sq = if phase < 0.5 { 1.0 } else { -1.0 };
            let attack = (t / 0.003).min(1.0);
            let env = attack * (-t * decay).exp() * (1.0 - k).min(1.0).powf(0.3);
            *o += amp * env * (sine * (1.0 - square) + sq * square * 0.5);
        }
    }

    fn noise_burst(&mut self, start: f32, dur: f32, amp: f32, decay: f32, smooth: f32) {
        let sr = SAMPLE_RATE as f32;
        let s0 = (start * sr) as usize;
        let n = (dur * sr) as usize;
        let mut lp = 0f32;
        for i in 0..n {
            let r = self.rand();
            lp += (r - lp) * smooth;
            let Some(o) = self.out.get_mut(s0 + i) else { break };
            let t = i as f32 / sr;
            *o += amp * lp * (-t * decay).exp() * (1.0 - i as f32 / n as f32);
        }
    }

    fn finish(mut self) -> Vec<f32> {
        // Soft clip and a short fade-out so nothing clicks.
        let n = self.out.len();
        let fade = (SAMPLE_RATE as usize / 200).min(n);
        for (i, s) in self.out.iter_mut().enumerate() {
            *s = s.tanh();
            if i >= n - fade {
                *s *= (n - i) as f32 / fade as f32;
            }
        }
        self.out
    }
}

/// Mono f32 samples at [`SAMPLE_RATE`] for a cue (empty if unknown).
pub fn render(name: &str, variant: u32) -> Vec<f32> {
    let v = variant as f32;
    let s = match name {
        "move" => {
            let mut s = Synth::new(0.03);
            s.tone(0.0, 0.03, 1400.0, 1200.0, 0.18, 120.0, 0.2);
            s
        }
        "rotate" => {
            let mut s = Synth::new(0.05);
            s.tone(0.0, 0.05, 900.0, 1500.0, 0.2, 60.0, 0.3);
            s
        }
        "rotate_spin" => {
            let mut s = Synth::new(0.09);
            s.tone(0.0, 0.04, 1300.0, 1900.0, 0.22, 40.0, 0.4);
            s.tone(0.035, 0.05, 1900.0, 2600.0, 0.2, 40.0, 0.4);
            s
        }
        "soft_drop" => {
            let mut s = Synth::new(0.025);
            s.tone(0.0, 0.025, 500.0, 420.0, 0.12, 120.0, 0.0);
            s
        }
        "hard_drop" => {
            let mut s = Synth::new(0.14);
            s.tone(0.0, 0.14, 190.0, 55.0, 0.75, 25.0, 0.1);
            s.noise_burst(0.0, 0.05, 0.5, 60.0, 0.35);
            s
        }
        "hold" => {
            let mut s = Synth::new(0.09);
            s.tone(0.0, 0.09, 520.0, 880.0, 0.25, 25.0, 0.2);
            s
        }
        "lock" => {
            let mut s = Synth::new(0.05);
            s.tone(0.0, 0.05, 260.0, 200.0, 0.3, 70.0, 0.0);
            s.noise_burst(0.0, 0.015, 0.15, 200.0, 0.5);
            s
        }
        "line_clear" => {
            // A rising arpeggio: one note per line, a full chord + sweep for quads.
            let mut s = Synth::new(0.45);
            let n = variant.clamp(1, 4);
            let steps = [0.0, 4.0, 7.0, 12.0];
            for i in 0..n as usize {
                let f = semitones(523.25, steps[i]);
                s.tone(i as f32 * 0.045, 0.3, f, f, 0.22, 9.0, 0.35);
            }
            if n >= 4 {
                s.tone(0.0, 0.4, 220.0, 880.0, 0.25, 5.0, 0.5);
                s.noise_burst(0.0, 0.3, 0.12, 8.0, 0.1);
            }
            s
        }
        "spin" => {
            let mut s = Synth::new(0.3);
            for (i, st) in [0.0, 7.0, 12.0, 19.0].iter().enumerate() {
                let f = semitones(1046.5, *st);
                s.tone(i as f32 * 0.03, 0.2, f, f, 0.14, 14.0, 0.15);
            }
            s
        }
        "combo" => {
            // Climbs a semitone per combo step (capped).
            let mut s = Synth::new(0.16);
            let f = semitones(659.25, v.min(15.0));
            s.tone(0.0, 0.16, f, f, 0.25, 16.0, 0.5);
            s.tone(0.0, 0.16, f * 1.5, f * 1.5, 0.08, 18.0, 0.0);
            s
        }
        "back_to_back" => {
            let mut s = Synth::new(0.25);
            s.tone(0.0, 0.1, 784.0, 784.0, 0.2, 12.0, 0.5);
            s.tone(0.08, 0.17, 1175.0, 1175.0, 0.2, 10.0, 0.5);
            s
        }
        "all_clear" => {
            let mut s = Synth::new(0.9);
            for (i, st) in [0.0, 4.0, 7.0, 11.0, 14.0, 19.0, 24.0].iter().enumerate() {
                let f = semitones(523.25, *st);
                s.tone(i as f32 * 0.06, 0.5, f, f, 0.14, 4.0, 0.3);
            }
            s
        }
        "top_out" => {
            let mut s = Synth::new(0.8);
            for (i, st) in [0.0, -3.0, -6.0, -10.0].iter().enumerate() {
                let f = semitones(392.0, *st);
                s.tone(i as f32 * 0.15, 0.3, f, f * 0.97, 0.25, 6.0, 0.6);
            }
            s
        }
        "win" => {
            let mut s = Synth::new(0.9);
            for (i, st) in [0.0, 4.0, 7.0, 12.0].iter().enumerate() {
                let f = semitones(523.25, *st);
                s.tone(i as f32 * 0.1, 0.5, f, f, 0.2, 4.0, 0.4);
            }
            s.tone(0.4, 0.5, semitones(523.25, 16.0), semitones(523.25, 16.0), 0.2, 3.0, 0.4);
            s
        }
        "countdown" => {
            let mut s = Synth::new(0.15);
            s.tone(0.0, 0.15, 660.0, 660.0, 0.25, 14.0, 0.0);
            s
        }
        "go" => {
            let mut s = Synth::new(0.3);
            s.tone(0.0, 0.3, 1320.0, 1320.0, 0.28, 7.0, 0.1);
            s
        }
        "garbage" => {
            let mut s = Synth::new(0.2);
            s.tone(0.0, 0.2, 140.0, 90.0, 0.4, 12.0, 0.6);
            s.noise_burst(0.0, 0.15, 0.25, 15.0, 0.2);
            s
        }
        _ => return Vec::new(),
    };
    s.finish()
}

/// Little-endian signed 16-bit PCM of `samples` scaled by `volume` (0..1).
pub fn to_s16le(samples: &[f32], volume: f32) -> Vec<u8> {
    samples.iter().flat_map(|&s| (((s * volume).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_renders_bounded_audio() {
        for name in NAMES {
            for v in [0, 1, 4, 20] {
                let s = render(name, v);
                assert!(!s.is_empty(), "{name}");
                assert!(s.len() < SAMPLE_RATE as usize, "{name} longer than 1 s");
                assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{name}");
                assert!(s.iter().any(|x| x.abs() > 0.01), "{name} is silent");
            }
        }
        assert!(render("nope", 0).is_empty());
    }

    #[test]
    fn pack_file_names_map_to_cues() {
        assert_eq!(cue_for_file("harddrop"), Some(("hard_drop", None)));
        assert_eq!(cue_for_file("hard_drop"), Some(("hard_drop", None)));
        assert_eq!(cue_for_file("clearquad"), Some(("line_clear", Some(4))));
        assert_eq!(cue_for_file("combo_7_power"), Some(("combo", Some(7))));
        assert_eq!(cue_for_file("Combo-3"), Some(("combo", Some(3))));
        assert_eq!(cue_for_file("allclear"), Some(("all_clear", None)));
        assert_eq!(cue_for_file("btb_2"), Some(("back_to_back", None)));
        assert_eq!(cue_for_file("countdown3"), Some(("countdown", None)));
        assert_eq!(cue_for_file("menu_hover"), None);
        for (name, _) in ["move", "harddrop", "clearline", "topout", "garbage_in_large"].map(|n| cue_for_file(n).unwrap()) {
            assert!(NAMES.contains(&name), "{name}");
        }
    }

    #[test]
    fn events_map_to_known_cues() {
        let evs = [
            GameEvent::Sound(SoundEvent::LineClear(4)),
            GameEvent::Sound(SoundEvent::Combo(3)),
            GameEvent::Sound(SoundEvent::HardDrop),
            GameEvent::Countdown(3),
            GameEvent::Started,
            GameEvent::GarbageReceived { lines: 2 },
        ];
        for ev in evs {
            let c = cue(&ev).unwrap();
            assert!(NAMES.contains(&c.name), "{}", c.name);
        }
        assert_eq!(cue(&GameEvent::Sound(SoundEvent::LineClear(4))).unwrap().variant, 4);
    }
}
