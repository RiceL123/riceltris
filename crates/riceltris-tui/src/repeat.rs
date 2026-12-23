use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
enum Phase {
    Tapped { first: Instant },
    Candidate { first: Instant, second_press: Instant },
    Holding { last: Instant },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Tap,
    Hold(Duration),
    Release,
}

const KDE_DEFAULT_DELAY_MS: f64 = 600.0;
const KDE_DEFAULT_RATE_HZ: f64 = 25.0;
const DEFAULT_DELAY_MS: f64 = 500.0;
const DEFAULT_RATE_HZ: f64 = 33.0;

pub struct RepeatEmu {
    keys: HashMap<String, Phase>,
    pub delay: Duration,
    pub interval: Duration,
}

fn os_key_repeat() -> (Duration, Duration) {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    let (mut delay_ms, mut rate_hz) =
        if kde { (KDE_DEFAULT_DELAY_MS, KDE_DEFAULT_RATE_HZ) } else { (DEFAULT_DELAY_MS, DEFAULT_RATE_HZ) };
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
                        delay_ms = v.parse().unwrap_or(delay_ms);
                    } else if let Some(v) = line.strip_prefix("RepeatRate=") {
                        rate_hz = v.parse().unwrap_or(rate_hz);
                    }
                }
            }
        }
    }
    (Duration::from_secs_f64(delay_ms / 1000.0), Duration::from_secs_f64(1.0 / rate_hz.max(1.0)))
}

impl RepeatEmu {
    pub fn new() -> Self {
        let (delay, interval) = os_key_repeat();
        Self { keys: HashMap::new(), delay, interval }
    }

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
                (Phase::Candidate { first, second_press: now }, None)
            }
            Some(Phase::Tapped { .. }) => (Phase::Tapped { first: now }, Some(Out::Tap)),
            Some(Phase::Candidate { first, second_press }) if now - second_press <= self.release_after() => {
                self.delay = second_press - first;
                self.interval = (now - second_press).max(Duration::from_millis(5));
                (Phase::Holding { last: now }, Some(Out::Hold(now - first)))
            }
            Some(Phase::Candidate { .. }) => (Phase::Tapped { first: now }, Some(Out::Tap)),
            Some(Phase::Holding { .. }) => (Phase::Holding { last: now }, None),
        };
        self.keys.insert(key.to_string(), next.0);
        next.1
    }

    pub fn expire(&mut self, now: Instant, out: &mut Vec<(String, Out)>) {
        let release_after = self.release_after();
        let forget_after = self.delay * 3 / 2;
        self.keys.retain(|key, phase| match *phase {
            Phase::Tapped { first } => now - first <= forget_after,
            Phase::Candidate { second_press, .. } => {
                if now - second_press > release_after {
                    out.push((key.clone(), Out::Tap));
                    *phase = Phase::Tapped { first: second_press };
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

    /// Whether a key is being followed, whose release is told by the time.
    pub fn busy(&self) -> bool {
        !self.keys.is_empty()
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
