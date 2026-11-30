//! Hold emulation for terminals that never report key releases (e.g. Konsole).
//!
//! Such terminals send one press per tap, and while a key is held, more presses
//! from the OS auto-repeat: one after the repeat *delay*, then one per repeat
//! *interval*. We act on the first press immediately as a tap. When the
//! auto-repeat pattern shows up (a press about one delay later, then another
//! within a couple of intervals), the key is treated as held since the first
//! press. It counts as released once the repeats stop.

use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
enum Phase {
    Tapped { first: Instant },
    /// A press arrived about one repeat delay after `first`: auto-repeat or a second tap?
    Candidate { first: Instant, cand: Instant },
    Holding { last: Instant },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Tap,
    /// Key confirmed held; it went down this long ago.
    Hold(Duration),
    Release,
}

pub struct RepeatEmu {
    keys: HashMap<String, Phase>,
    pub delay: Duration,
    pub interval: Duration,
}

/// OS key-repeat settings: KDE's kcminputrc if present, else desktop defaults.
fn os_repeat() -> (Duration, Duration) {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    let (mut delay, mut rate): (f64, f64) = if kde { (600.0, 25.0) } else { (500.0, 33.0) };
    if let Some(home) = std::env::var_os("HOME") {
        let path = std::path::Path::new(&home).join(".config/kcminputrc");
        if let Ok(text) = std::fs::read_to_string(path) {
            let mut in_kb = false;
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    in_kb = line == "[Keyboard]";
                } else if in_kb {
                    if let Some(v) = line.strip_prefix("RepeatDelay=") {
                        delay = v.parse().unwrap_or(delay);
                    } else if let Some(v) = line.strip_prefix("RepeatRate=") {
                        rate = v.parse().unwrap_or(rate);
                    }
                }
            }
        }
    }
    (Duration::from_secs_f64(delay / 1000.0), Duration::from_secs_f64(1.0 / rate.max(1.0)))
}

impl RepeatEmu {
    pub fn new() -> Self {
        let (delay, interval) = os_repeat();
        Self { keys: HashMap::new(), delay, interval }
    }

    /// How long without a repeat before a held key counts as released.
    fn release_after(&self) -> Duration {
        (self.interval * 5 / 2).max(Duration::from_millis(60))
    }

    fn in_delay_window(&self, gap: Duration) -> bool {
        gap >= self.delay * 3 / 4 && gap <= self.delay * 3 / 2
    }

    pub fn press(&mut self, key: &str, now: Instant) -> Option<Out> {
        let next = match self.keys.get(key).copied() {
            None => (Phase::Tapped { first: now }, Some(Out::Tap)),
            Some(Phase::Tapped { first }) if self.in_delay_window(now - first) => {
                (Phase::Candidate { first, cand: now }, None)
            }
            Some(Phase::Tapped { .. }) => (Phase::Tapped { first: now }, Some(Out::Tap)),
            Some(Phase::Candidate { first, cand }) if now - cand <= self.release_after() => {
                // Two repeats in a row: it's held. Learn the real OS timing.
                self.delay = cand - first;
                self.interval = (now - cand).max(Duration::from_millis(5));
                (Phase::Holding { last: now }, Some(Out::Hold(now - first)))
            }
            Some(Phase::Candidate { .. }) => (Phase::Tapped { first: now }, Some(Out::Tap)),
            Some(Phase::Holding { .. }) => (Phase::Holding { last: now }, None),
        };
        self.keys.insert(key.to_string(), next.0);
        next.1
    }

    /// Emits deferred taps (unconfirmed candidates) and releases (repeats stopped).
    pub fn expire(&mut self, now: Instant, out: &mut Vec<(String, Out)>) {
        let release_after = self.release_after();
        let forget_after = self.delay * 3 / 2;
        self.keys.retain(|key, phase| match *phase {
            Phase::Tapped { first } => now - first <= forget_after,
            Phase::Candidate { cand, .. } => {
                if now - cand > release_after {
                    out.push((key.clone(), Out::Tap));
                    *phase = Phase::Tapped { first: cand };
                }
                true
            }
            Phase::Holding { last } => {
                if now - last > release_after {
                    out.push((key.clone(), Out::Release));
                    false
                } else {
                    true
                }
            }
        });
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emu() -> RepeatEmu {
        RepeatEmu {
            keys: HashMap::new(),
            delay: Duration::from_millis(600),
            interval: Duration::from_millis(40),
        }
    }

    #[test]
    fn autorepeat_stream_becomes_a_hold_then_release() {
        let mut e = emu();
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        assert_eq!(e.press("Left", t0), Some(Out::Tap));
        assert_eq!(e.press("Left", ms(600)), None);
        assert_eq!(e.press("Left", ms(640)), Some(Out::Hold(Duration::from_millis(640))));
        assert_eq!(e.press("Left", ms(680)), None);
        let mut out = vec![];
        e.expire(ms(700), &mut out);
        assert!(out.is_empty());
        e.expire(ms(800), &mut out);
        assert_eq!(out, vec![("Left".to_string(), Out::Release)]);
    }

    #[test]
    fn quick_double_tap_is_two_taps() {
        let mut e = emu();
        let t0 = Instant::now();
        assert_eq!(e.press("Left", t0), Some(Out::Tap));
        assert_eq!(e.press("Left", t0 + Duration::from_millis(150)), Some(Out::Tap));
    }

    #[test]
    fn lone_tap_one_delay_later_is_emitted_late_not_lost() {
        let mut e = emu();
        let t0 = Instant::now();
        e.press("Left", t0);
        assert_eq!(e.press("Left", t0 + Duration::from_millis(600)), None);
        let mut out = vec![];
        e.expire(t0 + Duration::from_millis(720), &mut out);
        assert_eq!(out, vec![("Left".to_string(), Out::Tap)]);
    }
}
