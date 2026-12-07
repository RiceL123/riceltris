use crate::events::{GameEvent, SoundEvent};

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cue {
    pub name: &'static str,
    pub variant: u32,
}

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

pub const NAMES: &[&str] = &[
    "move", "rotate", "rotate_spin", "soft_drop", "hard_drop", "hold", "lock", "line_clear", "spin", "combo",
    "back_to_back", "all_clear", "top_out", "win", "countdown", "go", "garbage", "danger", "menu",
];

pub fn cue_for_file(stem: &str) -> Option<(&'static str, Option<u32>)> {
    let s = stem.trim().to_ascii_lowercase().replace(['-', ' '], "_");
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
        "danger" | "warning" | "alarm" | "topout_warning" => ("danger", None),
        "menu" | "menu_switch" | "select" | "swoosh" => ("menu", None),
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

const FADE_OUT_SAMPLES: usize = SAMPLE_RATE as usize / 200;
const ATTACK_SECS: f32 = 0.003;
const MAX_COMBO_SEMITONES: f32 = 15.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voice {
    #[default]
    Classic,
    Clean,
    Arcade,
    Chiptune,
}

impl Voice {
    pub const ALL: [Voice; 4] = [Voice::Classic, Voice::Clean, Voice::Arcade, Voice::Chiptune];

    pub fn name(self) -> &'static str {
        match self {
            Voice::Classic => "Classic",
            Voice::Clean => "Clean",
            Voice::Arcade => "Arcade",
            Voice::Chiptune => "Chiptune",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name().eq_ignore_ascii_case(name))
    }

    fn shape(self, mut t: Tone) -> Tone {
        match self {
            Voice::Classic => {}
            Voice::Clean => {
                t.square = 0.0;
                t.hz = (t.hz.0 * 1.5, t.hz.1 * 1.5);
                t.decay *= 1.6;
                t.amp *= 0.85;
            }
            Voice::Arcade => {
                t.square = (t.square + 0.45).min(0.9);
                t.decay *= 0.8;
                t.amp *= 1.1;
            }
            Voice::Chiptune => {
                t.square = 1.0;
                t.decay *= 0.55;
                t.amp *= 0.7;
            }
        }
        t
    }

    fn noise_amp(self) -> f32 {
        match self {
            Voice::Classic => 1.0,
            Voice::Clean => 0.35,
            Voice::Arcade => 1.4,
            Voice::Chiptune => 0.8,
        }
    }

    fn pitch_steps(self) -> Option<f32> {
        (self == Voice::Chiptune).then_some(12.0)
    }

    fn drive(self) -> f32 {
        match self {
            Voice::Arcade => 1.8,
            _ => 1.0,
        }
    }

    fn low_pass(self) -> Option<f32> {
        match self {
            Voice::Clean => Some(0.35),
            Voice::Arcade => Some(0.55),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Tone {
    at: f32,
    secs: f32,
    hz: (f32, f32),
    amp: f32,
    decay: f32,
    square: f32,
}

struct Synth {
    out: Vec<f32>,
    noise: u32,
    voice: Voice,
}

impl Synth {
    fn new(secs: f32) -> Self {
        Self { out: vec![0.0; (secs * SAMPLE_RATE as f32) as usize], noise: 0x1234_5678, voice: Voice::Classic }
    }

    fn rand(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn tone(&mut self, tone: Tone) {
        let Tone { at, secs, hz: (from_hz, to_hz), amp, decay, square } = self.voice.shape(tone);
        let steps = self.voice.pitch_steps();
        let sr = SAMPLE_RATE as f32;
        let s0 = (at * sr) as usize;
        let n = (secs * sr) as usize;
        let mut phase = 0f32;
        for i in 0..n {
            let Some(o) = self.out.get_mut(s0 + i) else { break };
            let t = i as f32 / sr;
            let k = i as f32 / n as f32;
            let k_pitch = steps.map_or(k, |n| (k * n).floor() / n);
            let f = from_hz + (to_hz - from_hz) * k_pitch;
            phase = (phase + f / sr).fract();
            let sine = (phase * std::f32::consts::TAU).sin();
            let sq = if phase < 0.5 { 1.0 } else { -1.0 };
            let attack = (t / ATTACK_SECS).min(1.0);
            let env = attack * (-t * decay).exp() * (1.0 - k).min(1.0).powf(0.3);
            *o += amp * env * (sine * (1.0 - square) + sq * square * 0.5);
        }
    }

    fn noise_burst(&mut self, start: f32, dur: f32, amp: f32, decay: f32, smooth: f32) {
        let amp = amp * self.voice.noise_amp();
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
        if let Some(a) = self.voice.low_pass() {
            let mut lp = 0f32;
            for s in self.out.iter_mut() {
                lp += (*s - lp) * a;
                *s = lp;
            }
        }
        let drive = self.voice.drive();
        let n = self.out.len();
        let fade = FADE_OUT_SAMPLES.min(n);
        for (i, s) in self.out.iter_mut().enumerate() {
            *s = (*s * drive).tanh();
            if i >= n - fade {
                *s *= (n - i) as f32 / fade as f32;
            }
        }
        self.out
    }
}

pub fn render(name: &str, variant: u32) -> Vec<f32> {
    render_voice(Voice::Classic, name, variant)
}

pub fn render_voice(voice: Voice, name: &str, variant: u32) -> Vec<f32> {
    let v = variant as f32;
    let new = |secs: f32| Synth { voice, ..Synth::new(secs) };
    let s = match name {
        "move" => {
            let mut s = new(0.03);
            s.tone(Tone { at: 0.0, secs: 0.03, hz: (1400.0, 1200.0), amp: 0.18, decay: 120.0, square: 0.2 });
            s
        }
        "rotate" => {
            let mut s = new(0.05);
            s.tone(Tone { at: 0.0, secs: 0.05, hz: (900.0, 1500.0), amp: 0.2, decay: 60.0, square: 0.3 });
            s
        }
        "rotate_spin" => {
            let mut s = new(0.09);
            s.tone(Tone { at: 0.0, secs: 0.04, hz: (1300.0, 1900.0), amp: 0.22, decay: 40.0, square: 0.4 });
            s.tone(Tone { at: 0.035, secs: 0.05, hz: (1900.0, 2600.0), amp: 0.2, decay: 40.0, square: 0.4 });
            s
        }
        "soft_drop" => {
            let mut s = new(0.025);
            s.tone(Tone { at: 0.0, secs: 0.025, hz: (500.0, 420.0), amp: 0.12, decay: 120.0, square: 0.0 });
            s
        }
        "hard_drop" => {
            let mut s = new(0.14);
            s.tone(Tone { at: 0.0, secs: 0.14, hz: (190.0, 55.0), amp: 0.75, decay: 25.0, square: 0.1 });
            s.noise_burst(0.0, 0.05, 0.5, 60.0, 0.35);
            s
        }
        "hold" => {
            let mut s = new(0.09);
            s.tone(Tone { at: 0.0, secs: 0.09, hz: (520.0, 880.0), amp: 0.25, decay: 25.0, square: 0.2 });
            s
        }
        "lock" => {
            let mut s = new(0.05);
            s.tone(Tone { at: 0.0, secs: 0.05, hz: (260.0, 200.0), amp: 0.3, decay: 70.0, square: 0.0 });
            s.noise_burst(0.0, 0.015, 0.15, 200.0, 0.5);
            s
        }
        "line_clear" => {
            let mut s = new(0.45);
            let n = variant.clamp(1, 4);
            let steps = [0.0, 4.0, 7.0, 12.0];
            for (i, step) in steps.iter().take(n as usize).enumerate() {
                let f = semitones(523.25, *step);
                s.tone(Tone { at: i as f32 * 0.045, secs: 0.3, hz: (f, f), amp: 0.22, decay: 9.0, square: 0.35 });
            }
            if n >= 4 {
                s.tone(Tone { at: 0.0, secs: 0.4, hz: (220.0, 880.0), amp: 0.25, decay: 5.0, square: 0.5 });
                s.noise_burst(0.0, 0.3, 0.12, 8.0, 0.1);
            }
            s
        }
        "spin" => {
            let mut s = new(0.3);
            for (i, st) in [0.0, 7.0, 12.0, 19.0].iter().enumerate() {
                let f = semitones(1046.5, *st);
                s.tone(Tone { at: i as f32 * 0.03, secs: 0.2, hz: (f, f), amp: 0.14, decay: 14.0, square: 0.15 });
            }
            s
        }
        "combo" => {
            let mut s = new(0.16);
            let f = semitones(659.25, v.min(MAX_COMBO_SEMITONES));
            s.tone(Tone { at: 0.0, secs: 0.16, hz: (f, f), amp: 0.25, decay: 16.0, square: 0.5 });
            s.tone(Tone { at: 0.0, secs: 0.16, hz: (f * 1.5, f * 1.5), amp: 0.08, decay: 18.0, square: 0.0 });
            s
        }
        "back_to_back" => {
            let mut s = new(0.25);
            s.tone(Tone { at: 0.0, secs: 0.1, hz: (784.0, 784.0), amp: 0.2, decay: 12.0, square: 0.5 });
            s.tone(Tone { at: 0.08, secs: 0.17, hz: (1175.0, 1175.0), amp: 0.2, decay: 10.0, square: 0.5 });
            s
        }
        "all_clear" => {
            let mut s = new(0.9);
            for (i, st) in [0.0, 4.0, 7.0, 11.0, 14.0, 19.0, 24.0].iter().enumerate() {
                let f = semitones(523.25, *st);
                s.tone(Tone { at: i as f32 * 0.06, secs: 0.5, hz: (f, f), amp: 0.14, decay: 4.0, square: 0.3 });
            }
            s
        }
        "top_out" => {
            let mut s = new(0.8);
            for (i, st) in [0.0, -3.0, -6.0, -10.0].iter().enumerate() {
                let f = semitones(392.0, *st);
                s.tone(Tone { at: i as f32 * 0.15, secs: 0.3, hz: (f, f * 0.97), amp: 0.25, decay: 6.0, square: 0.6 });
            }
            s
        }
        "win" => {
            let mut s = new(0.9);
            for (i, st) in [0.0, 4.0, 7.0, 12.0].iter().enumerate() {
                let f = semitones(523.25, *st);
                s.tone(Tone { at: i as f32 * 0.1, secs: 0.5, hz: (f, f), amp: 0.2, decay: 4.0, square: 0.4 });
            }
            let top = semitones(523.25, 16.0);
            s.tone(Tone { at: 0.4, secs: 0.5, hz: (top, top), amp: 0.2, decay: 3.0, square: 0.4 });
            s
        }
        "menu" => {
            let mut s = new(0.32);
            s.noise_burst(0.0, 0.22, 0.12, 9.0, 0.82);
            s.tone(Tone { at: 0.0, secs: 0.2, hz: (330.0, 990.0), amp: 0.14, decay: 9.0, square: 0.25 });
            s.tone(Tone { at: 0.12, secs: 0.18, hz: (1320.0, 1320.0), amp: 0.1, decay: 16.0, square: 0.0 });
            s
        }
        "danger" => {
            let mut s = new(0.36);
            for i in 0..2 {
                s.tone(Tone { at: i as f32 * 0.18, secs: 0.14, hz: (880.0, 700.0), amp: 0.22, decay: 8.0, square: 0.7 });
            }
            s
        }
        "countdown" => {
            let mut s = new(0.15);
            s.tone(Tone { at: 0.0, secs: 0.15, hz: (660.0, 660.0), amp: 0.25, decay: 14.0, square: 0.0 });
            s
        }
        "go" => {
            let mut s = new(0.3);
            s.tone(Tone { at: 0.0, secs: 0.3, hz: (1320.0, 1320.0), amp: 0.28, decay: 7.0, square: 0.1 });
            s
        }
        "garbage" => {
            let mut s = new(0.2);
            s.tone(Tone { at: 0.0, secs: 0.2, hz: (140.0, 90.0), amp: 0.4, decay: 12.0, square: 0.6 });
            s.noise_burst(0.0, 0.15, 0.25, 15.0, 0.2);
            s
        }
        _ => return Vec::new(),
    };
    s.finish()
}

pub fn to_s16le(samples: &[f32], volume: f32) -> Vec<u8> {
    samples.iter().flat_map(|&s| (((s * volume).clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes()).collect()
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
    fn voices_render_distinct_bounded_audio() {
        for name in NAMES {
            let classic = render_voice(Voice::Classic, name, 2);
            for voice in Voice::ALL {
                let s = render_voice(voice, name, 2);
                assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{name} {voice:?}");
                assert!(s.iter().any(|x| x.abs() > 0.01), "{name} {voice:?} is silent");
                if voice != Voice::Classic {
                    assert_ne!(s, classic, "{name} {voice:?} sounds like Classic");
                }
            }
        }
        assert_eq!(Voice::from_name("arcade"), Some(Voice::Arcade));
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
