//! Gamepad input. Linux: reads evdev devices directly (hot-plug via periodic
//! rescans). Other platforms: no gamepad support yet.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadEvent {
    /// Stable per-connection index, used to keep source ids distinct.
    pub pad: usize,
    pub button: &'static str,
    pub pressed: bool,
}

#[cfg(target_os = "linux")]
pub use linux::Gamepads;

#[cfg(not(target_os = "linux"))]
pub struct Gamepads;

#[cfg(not(target_os = "linux"))]
impl Gamepads {
    pub fn new() -> Self {
        Gamepads
    }
    pub fn poll(&mut self, _out: &mut Vec<PadEvent>) {}
    pub fn names(&self) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::PadEvent;
    use evdev::{AbsoluteAxisCode, Device, EventSummary, KeyCode};
    use std::collections::HashMap;
    use std::io::ErrorKind;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    const RESCAN: Duration = Duration::from_secs(2);
    const PRESS: f32 = 0.5;
    const RELEASE: f32 = 0.35;

    fn button_name(code: u16) -> Option<&'static str> {
        Some(match code {
            0x130 => "A",
            0x131 => "B",
            0x133 => "X",
            0x134 => "Y",
            0x136 => "LB",
            0x137 => "RB",
            0x138 => "LT",
            0x139 => "RT",
            0x13a => "Back",
            0x13b => "Start",
            0x13c => "Guide",
            0x13d => "LS",
            0x13e => "RS",
            0x220 => "DpadUp",
            0x221 => "DpadDown",
            0x222 => "DpadLeft",
            0x223 => "DpadRight",
            _ => return None,
        })
    }

    #[derive(Clone, Copy)]
    struct Range {
        min: f32,
        max: f32,
    }

    impl Range {
        /// -1..1 for sticks.
        fn centered(self, v: i32) -> f32 {
            let mid = (self.min + self.max) / 2.0;
            let half = ((self.max - self.min) / 2.0).max(1.0);
            (v as f32 - mid) / half
        }
        /// 0..1 for triggers.
        fn unit(self, v: i32) -> f32 {
            (v as f32 - self.min) / (self.max - self.min).max(1.0)
        }
    }

    struct Pad {
        id: usize,
        path: PathBuf,
        dev: Device,
        name: String,
        ranges: HashMap<u16, Range>,
        virt: HashMap<&'static str, bool>,
    }

    impl Pad {
        fn set(&mut self, button: &'static str, pressed: bool, out: &mut Vec<PadEvent>) {
            let was = self.virt.insert(button, pressed).unwrap_or(false);
            if was != pressed {
                out.push(PadEvent { pad: self.id, button, pressed });
            }
        }

        /// Analog value with hysteresis -> virtual button.
        fn analog(&mut self, button: &'static str, amount: f32, out: &mut Vec<PadEvent>) {
            let held = self.virt.get(button).copied().unwrap_or(false);
            if !held && amount > PRESS {
                self.set(button, true, out);
            } else if held && amount < RELEASE {
                self.set(button, false, out);
            }
        }

        fn handle_abs(&mut self, axis: u16, v: i32, out: &mut Vec<PadEvent>) {
            let r = self.ranges.get(&axis).copied().unwrap_or(Range { min: -1.0, max: 1.0 });
            match axis {
                0x10 => {
                    self.set("DpadLeft", v < 0, out);
                    self.set("DpadRight", v > 0, out);
                }
                0x11 => {
                    self.set("DpadUp", v < 0, out);
                    self.set("DpadDown", v > 0, out);
                }
                0x00 => {
                    let n = r.centered(v);
                    self.analog("LStickLeft", -n, out);
                    self.analog("LStickRight", n, out);
                }
                0x01 => {
                    let n = r.centered(v);
                    self.analog("LStickUp", -n, out);
                    self.analog("LStickDown", n, out);
                }
                0x02 => self.analog("LT", r.unit(v), out),
                0x05 => self.analog("RT", r.unit(v), out),
                _ => {}
            }
        }

        fn release_all(&mut self, out: &mut Vec<PadEvent>) {
            let held: Vec<_> = self.virt.iter().filter(|(_, p)| **p).map(|(b, _)| *b).collect();
            for b in held {
                self.set(b, false, out);
            }
        }
    }

    pub struct Gamepads {
        pads: Vec<Pad>,
        last_scan: Option<Instant>,
        next_id: usize,
    }

    impl Gamepads {
        pub fn new() -> Self {
            Self { pads: Vec::new(), last_scan: None, next_id: 0 }
        }

        pub fn names(&self) -> Vec<String> {
            self.pads.iter().map(|p| p.name.clone()).collect()
        }

        fn scan(&mut self) {
            let Ok(dir) = std::fs::read_dir("/dev/input") else { return };
            for entry in dir.flatten() {
                let path = entry.path();
                let is_event = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("event"));
                if !is_event || self.pads.iter().any(|p| p.path == path) {
                    continue;
                }
                let Ok(dev) = Device::open(&path) else { continue };
                let is_pad = dev.supported_keys().is_some_and(|k| k.contains(KeyCode::new(0x130)));
                if !is_pad || dev.set_nonblocking(true).is_err() {
                    continue;
                }
                let mut ranges = HashMap::new();
                if let Ok(infos) = dev.get_absinfo() {
                    for (code, info) in infos {
                        let AbsoluteAxisCode(c) = code;
                        ranges.insert(c, Range { min: info.minimum() as f32, max: info.maximum() as f32 });
                    }
                }
                let name = dev.name().unwrap_or("Gamepad").to_string();
                self.pads.push(Pad { id: self.next_id, path, dev, name, ranges, virt: HashMap::new() });
                self.next_id += 1;
            }
        }

        pub fn poll(&mut self, out: &mut Vec<PadEvent>) {
            if self.last_scan.is_none_or(|t| t.elapsed() >= RESCAN) {
                self.last_scan = Some(Instant::now());
                self.scan();
            }
            let mut dead = Vec::new();
            for (i, pad) in self.pads.iter_mut().enumerate() {
                let events: Vec<_> = match pad.dev.fetch_events() {
                    Ok(evs) => evs.collect(),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => continue,
                    Err(_) => {
                        dead.push(i);
                        continue;
                    }
                };
                for ev in events {
                    match ev.destructure() {
                        EventSummary::Key(_, KeyCode(code), value) if value != 2 => {
                            if let Some(name) = button_name(code) {
                                pad.set(name, value == 1, out);
                            }
                        }
                        EventSummary::AbsoluteAxis(_, AbsoluteAxisCode(axis), value) => {
                            pad.handle_abs(axis, value, out);
                        }
                        _ => {}
                    }
                }
            }
            for i in dead.into_iter().rev() {
                let mut pad = self.pads.remove(i);
                pad.release_all(out);
            }
        }
    }
}
