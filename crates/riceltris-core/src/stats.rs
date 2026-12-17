pub const NO_CHAIN: i32 = -1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub elapsed_ms: f64,
    pub pieces: u32,
    pub lines: u32,
    pub attack: u32,
    pub inputs: u32,
    pub finesse_faults: u32,
    pub garbage_cleared: u32,
    pub combo: i32,
    pub max_combo: u32,
    pub b2b: i32,
    pub max_b2b: u32,
    pub quads: u32,
    pub spins: u32,
    pub all_clears: u32,
    pub score: u64,
}

impl Stats {
    pub fn new() -> Self {
        Self { combo: NO_CHAIN, b2b: NO_CHAIN, ..Default::default() }
    }

    pub fn level(&self) -> u32 {
        1 + self.lines / crate::game::LINES_PER_LEVEL
    }

    fn secs(&self) -> f64 {
        self.elapsed_ms / 1000.0
    }

    pub fn pps(&self) -> f64 {
        if self.secs() > 0.0 { self.pieces as f64 / self.secs() } else { 0.0 }
    }

    pub fn apm(&self) -> f64 {
        if self.secs() > 0.0 { self.attack as f64 * 60.0 / self.secs() } else { 0.0 }
    }

    pub fn kps(&self) -> f64 {
        if self.secs() > 0.0 { self.inputs as f64 / self.secs() } else { 0.0 }
    }

    pub fn kpp(&self) -> f64 {
        if self.pieces > 0 { self.inputs as f64 / self.pieces as f64 } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub t_ms: f64,
    pub pps: f64,
    pub apm: f64,
}

pub const PPS_WINDOW_MS: f64 = 3_000.0;
pub const APM_WINDOW_MS: f64 = 6_000.0;
const SAMPLE_MS: f64 = 200.0;
const MAX_SAMPLES: usize = 1500;

#[derive(Clone, Debug)]
pub struct History {
    samples: Vec<Sample>,
    interval_ms: f64,
    next_ms: f64,
    raw: std::collections::VecDeque<(f64, u32, u32)>,
}

impl Default for History {
    fn default() -> Self {
        Self { samples: Vec::new(), interval_ms: SAMPLE_MS, next_ms: SAMPLE_MS, raw: Default::default() }
    }
}

impl History {
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// When the next sample is due.
    pub(crate) fn next_ms(&self) -> f64 {
        self.next_ms
    }

    pub fn record(&mut self, stats: &Stats) {
        let t = stats.elapsed_ms;
        if t < self.next_ms {
            return;
        }
        self.raw.push_back((t, stats.pieces, stats.attack));
        while self.raw.front().is_some_and(|&(t0, _, _)| t - t0 > APM_WINDOW_MS + SAMPLE_MS) {
            self.raw.pop_front();
        }
        let rate = |window: f64, pick: fn(&(f64, u32, u32)) -> u32| {
            let (t0, v0) = self
                .raw
                .iter()
                .find(|s| t - s.0 <= window)
                .map(|s| (s.0, pick(s)))
                .unwrap_or((t, pick(&(t, stats.pieces, stats.attack))));
            let (t0, v0) = if t <= window { (0.0, 0) } else { (t0, v0) };
            let now = pick(&(t, stats.pieces, stats.attack));
            if t - t0 > 0.0 { (now - v0) as f64 / ((t - t0) / 1000.0) } else { 0.0 }
        };
        let pps = rate(PPS_WINDOW_MS, |s| s.1);
        let apm = rate(APM_WINDOW_MS, |s| s.2) * 60.0;
        self.samples.push(Sample { t_ms: t, pps, apm });
        self.next_ms = t + self.interval_ms;
        if self.samples.len() > MAX_SAMPLES {
            self.samples = self.samples.iter().step_by(2).copied().collect();
            self.interval_ms *= 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_pps_tracks_recent_pace() {
        let mut h = History::default();
        let mut s = Stats::new();
        for ms in (0..=20_000).step_by(100) {
            s.elapsed_ms = ms as f64;
            s.pieces = if ms <= 10_000 { ms / 500 } else { 20 + (ms - 10_000) / 1000 };
            h.record(&s);
        }
        let at = |t: f64| h.samples().iter().find(|x| x.t_ms >= t).unwrap().pps;
        assert!((at(9_000.0) - 2.0).abs() < 0.25, "{}", at(9_000.0));
        assert!((at(19_500.0) - 1.0).abs() < 0.25, "{}", at(19_500.0));
    }

    #[test]
    fn long_games_are_compressed() {
        let mut h = History::default();
        let mut s = Stats::new();
        for ms in (0..=3_600_000).step_by(250) {
            s.elapsed_ms = ms as f64;
            h.record(&s);
        }
        assert!(h.samples().len() <= MAX_SAMPLES);
        assert!(h.samples().last().unwrap().t_ms > 3_500_000.0);
    }
}
