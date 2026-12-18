//! Hard-drop, line-clear, spin and damage effects, shared by every frontend.
//!
//! Effects are a fixed pool of quads whose motion is a closed-form function of time, so a renderer
//! uploads each quad once when it spawns and draws the whole pool in one instanced call; nothing is
//! simulated or allocated per frame. Positions and sizes are in board cells, with (0, 0) at the
//! top-left of the exported board; times are milliseconds on the pool's own clock.

use crate::board::WIDTH;
use crate::events::{ClearInfo, GameEvent, Impact, Spin};
use crate::rng::Rng;

/// Floats per quad: x0 y0 vx vy ay t0 life fade w0 h0 dw dh r g b a.
pub const STRIDE: usize = 16;
pub const X0: usize = 0;
pub const Y0: usize = 1;
pub const VX: usize = 2;
pub const VY: usize = 3;
pub const AY: usize = 4;
pub const T0: usize = 5;
pub const LIFE: usize = 6;
pub const FADE: usize = 7;
pub const W0: usize = 8;
pub const H0: usize = 9;
pub const DW: usize = 10;
pub const DH: usize = 11;
pub const RGBA: usize = 12;

const GRAVITY: f32 = 38.0;
const LIFE_MS: f32 = 520.0;
const BAND_MS: f32 = 340.0;
const RING_MS: f32 = 420.0;
/// A hard-dropped piece leaves a trail from where it was down to where it lands, in its colour taken
/// this far towards white, and flashes there: the flash this long and at full strength for this share
/// of it, the trail a little longer as it pulls in after the piece.
const DROP_WHITE: f32 = 0.6;
const DROP_FLASH_MS: f32 = 120.0;
const DROP_FLASH_HOLD: f32 = 0.3;
const DROP_TRAIL_MS: f32 = 150.0;
/// How opaque the trail is at the piece; it fades evenly to nothing where the piece was. Quads are one
/// colour each, so the fade is a stack of thin layers: four to a row it fell, up to this many.
const DROP_TRAIL_ALPHA: f32 = 0.55;
const DROP_TRAIL_LAYERS: usize = 32;
/// Flight time of an attack from the sender's clear to the receiver's garbage meter.
pub const FLIGHT_MS: f32 = 420.0;
const TRAIL_STEP_MS: f32 = 16.0;
const FLIGHT_LIFT: f32 = 55.0;
/// Particle opacity, so bursts read as light rather than solid.
const PARTICLE_ALPHA: f32 = 0.75;
const SHAKE_MS: f64 = 200.0;
const KICK_MS: f64 = 90.0;
/// Shake amplitudes are tuned in pixels at this cell size and reported in cells.
const SHAKE_CELL_PX: f32 = 32.0;
const WHITE: u32 = 0xffff_ffff;
/// The clock restarts once it passes this while idle, keeping f32 start times precise.
const EPOCH_SPAN_MS: f64 = 600_000.0;

#[derive(Clone, Copy, Debug)]
struct Shake {
    at: f64,
    amp: f32,
    kick: f32,
}

/// A quad pool for one board.
pub struct Fx {
    data: Vec<f32>,
    capacity: usize,
    head: usize,
    span: usize,
    epoch: f64,
    alive_until: f64,
    dirty: Option<(usize, usize)>,
    written: usize,
    palette: [u32; 16],
    shake: Shake,
    rng: Rng,
    pending: Option<Impact>,
    pub shake_on: bool,
    pub effects_on: bool,
    pub reduced: bool,
}

#[derive(Clone, Copy)]
struct Quad {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ay: f32,
    life: f32,
    fade: f32,
    w: f32,
    h: f32,
    dw: f32,
    dh: f32,
    rgba: u32,
}

impl Quad {
    fn square(x: f32, y: f32, size: f32, life: f32, rgba: u32) -> Self {
        Self { x, y, vx: 0.0, vy: 0.0, ay: 0.0, life, fade: 0.0, w: size, h: size, dw: 0.0, dh: 0.0, rgba }
    }
}

impl Fx {
    pub fn new(capacity: usize, seed: u64) -> Self {
        let capacity = capacity.max(64);
        Self {
            data: vec![0.0; capacity * STRIDE],
            capacity,
            head: 0,
            span: 0,
            epoch: 0.0,
            alive_until: f64::NEG_INFINITY,
            dirty: None,
            written: 0,
            palette: [WHITE; 16],
            shake: Shake { at: f64::NEG_INFINITY, amp: 0.0, kick: 0.0 },
            rng: Rng::new(seed),
            pending: None,
            shake_on: true,
            effects_on: true,
            reduced: false,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// How many quads from the start of the pool can be on screen; a renderer need draw no more.
    pub fn span(&self) -> usize {
        self.span
    }

    /// The pool, `capacity * STRIDE` floats, laid out as described by the field constants.
    pub fn data(&self) -> &[f32] {
        &self.data
    }

    /// Colours as 0xRRGGBBAA indexed by board cell code (1..=7 pieces, 8 garbage).
    pub fn set_palette(&mut self, colors: &[u32]) {
        for (slot, &c) in self.palette.iter_mut().zip(colors) {
            *slot = c;
        }
    }

    /// The pool clock for `now_ms`, the value a renderer compares against each quad's start time.
    pub fn clock(&self, now_ms: f64) -> f32 {
        (now_ms - self.epoch) as f32
    }

    pub fn alive(&self, now_ms: f64) -> bool {
        now_ms < self.alive_until
    }

    pub fn shaking(&self, now_ms: f64) -> bool {
        now_ms - self.shake.at < SHAKE_MS
    }

    pub fn busy(&self, now_ms: f64) -> bool {
        self.alive(now_ms) || self.shaking(now_ms)
    }

    /// The board's shake offset in cells.
    pub fn shake_offset(&self, now_ms: f64) -> (f32, f32) {
        let t = now_ms - self.shake.at;
        if !(0.0..SHAKE_MS).contains(&t) || self.shake.amp == 0.0 {
            return (0.0, 0.0);
        }
        let k = (1.0 - t / SHAKE_MS) as f32;
        let d = self.shake.amp * k * k;
        let kick = self.shake.kick * (1.0 - t / KICK_MS).max(0.0) as f32;
        let t = t as f32;
        ((t * 0.21).sin() * d / SHAKE_CELL_PX, ((t * 0.17).cos() * d * 0.6 + kick) / SHAKE_CELL_PX)
    }

    /// Quads written since the last call, as `(first, end)`. When `end <= first` the range wraps
    /// past the end of the pool; `(0, capacity)` means everything.
    pub fn take_dirty(&mut self) -> Option<(usize, usize)> {
        let written = std::mem::take(&mut self.written);
        self.dirty.take().map(|d| if written >= self.capacity { (0, self.capacity) } else { d })
    }

    pub fn clear(&mut self) {
        self.alive_until = f64::NEG_INFINITY;
        self.shake.at = f64::NEG_INFINITY;
        self.pending = None;
    }

    /// Spawns effects for a batch of game events.
    pub fn react(&mut self, events: &[GameEvent], now_ms: f64) {
        for ev in events {
            match ev {
                GameEvent::Impact(i) => {
                    if let Some(rows) = i.dropped {
                        self.hard_drop(i, rows, now_ms);
                    }
                    self.pending = Some(i.clone());
                }
                GameEvent::Clear(c) => {
                    let impact = self.pending.take();
                    self.clear_burst(c, impact.as_ref(), now_ms);
                }
                GameEvent::GarbageReceived { lines } => self.hit(*lines, now_ms),
                GameEvent::Started | GameEvent::Restarted => self.clear(),
                _ => {}
            }
        }
    }

    /// A piece hard-dropped `rows`: every column of it trails down from where it was, a cell wide so the
    /// columns meet, and it flashes as it lands. The trail pulls in after it, down into the piece, as
    /// it fades.
    fn hard_drop(&mut self, i: &Impact, rows: u8, now: f64) {
        if !self.effects_on || i.cells.is_empty() {
            return;
        }
        let strength = if self.reduced { 0.5 } else { 1.0 };
        let light = whiten(self.palette[i.kind as usize & 15], DROP_WHITE);
        let mut tops: Vec<(u8, u8)> = Vec::with_capacity(4);
        for &(x, y) in &i.cells {
            self.push(Quad { fade: DROP_FLASH_HOLD, ..Quad::square(x as f32 + 0.5, y as f32 + 0.5, 1.0, DROP_FLASH_MS, alpha(light, 0.9 * strength)) }, now);
            match tops.iter_mut().find(|t| t.0 == x) {
                Some(t) => t.1 = t.1.min(y),
                None => tops.push((x, y)),
            }
        }
        let pull = if self.reduced { 0.0 } else { 1000.0 / DROP_TRAIL_MS };
        for (x, top) in tops {
            let land = top as f32;
            let fall = land.min(rows as f32);
            let layers = trail_layers(fall, DROP_TRAIL_ALPHA * strength);
            let n = layers.len() as f32;
            for (k, a) in layers.into_iter().enumerate() {
                let h = fall * (k + 1) as f32 / n;
                self.push(Quad { vy: h / 2.0 * pull, h, dh: -h * pull, ..Quad::square(x as f32 + 0.5, land - h / 2.0, 1.0, DROP_TRAIL_MS, alpha(light, a)) }, now);
            }
        }
    }

    fn hit(&mut self, lines: u32, now: f64) {
        if !self.shake_on || self.reduced || lines == 0 {
            return;
        }
        let amp = (1.5 + lines as f32 * 0.8).min(7.0);
        if self.shaking(now) && now - self.shake.at < 120.0 && self.shake.amp >= amp {
            return;
        }
        self.shake = Shake { at: now, amp, kick: -amp * 0.6 };
    }

    fn rand(&mut self) -> f32 {
        (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn clear_burst(&mut self, c: &ClearInfo, impact: Option<&Impact>, now: f64) {
        let lines = c.lines as usize;
        let spin = c.spin != Spin::None;
        let mini = c.spin == Spin::Mini;
        let quad = lines >= 4;
        let amp = [0.0, 2.0, 3.0, 5.0, 8.0][lines.min(4)]
            + if spin { if mini { 1.0 } else { 2.0 } } else { 0.0 }
            + if c.all_clear { 4.0 } else { 0.0 }
            + (c.combo.max(0) / 3).min(3) as f32;
        if self.shake_on && !self.reduced && amp > 0.0 {
            let kick = if quad || c.all_clear { amp * 0.8 } else { 0.0 };
            self.shake = Shake { at: now, amp, kick };
        }
        if !self.effects_on {
            return;
        }
        let density = if self.reduced { 0.35 } else { 1.0 };
        let piece = self.palette[c.piece as usize & 15];
        let Some(impact) = impact else { return };
        for (row, cells) in &impact.cleared {
            for x in 0..cells.len() {
                let n = ((if quad { 2.4 } else { 1.1 }) * density + self.rand()).round() as usize;
                for _ in 0..n {
                    let px = x as f32 + self.rand();
                    let py = *row as f32 + self.rand();
                    let rgba = alpha(self.tint(piece), PARTICLE_ALPHA);
                    self.spark(px, py, rgba, if quad { 1.6 } else { 1.0 }, now);
                }
            }
            if quad {
                self.band(*row as f32, piece, now);
            }
        }
        if !spin {
            return;
        }
        let (cx, cy) = match (impact.cells.is_empty(), impact.cleared.is_empty()) {
            (true, true) => return,
            (true, false) => (WIDTH as f32 / 2.0, mean(impact.cleared.iter().map(|r| r.0 as f32)) + 0.5),
            (false, _) => (mean(impact.cells.iter().map(|c| c.0 as f32)) + 0.5, mean(impact.cells.iter().map(|c| c.1 as f32)) + 0.5),
        };
        let n = ((if mini { 9.0 } else { 18.0 }) * density) as usize;
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU + self.rand() * 0.4;
            let v = if mini { 6.0 + self.rand() * 4.0 } else { 10.0 + self.rand() * 8.0 };
            let life = LIFE_MS * (0.7 + self.rand() * 0.5);
            let size = 0.22 + self.rand() * 0.14;
            let rgba = alpha(self.tint(piece), PARTICLE_ALPHA);
            self.push(Quad {
                vx: a.cos() * v,
                vy: a.sin() * v - 3.0,
                ay: GRAVITY * 0.35,
                fade: 0.7,
                dw: -size * 0.5 / (life / 1000.0),
                dh: -size * 0.5 / (life / 1000.0),
                ..Quad::square(cx, cy, size, life, rgba)
            }, now);
        }
        self.ring(cx, cy, if mini { 2.2 } else { 3.6 }, piece, now);
    }

    /// A particle colour from the skin colour: as is, hue-shifted, saturation-shifted, or both.
    fn tint(&mut self, rgba: u32) -> u32 {
        let pick = self.rand();
        let hue = if (0.4..0.6).contains(&pick) || pick >= 0.8 { (self.rand() * 2.0 - 1.0).signum() * (10.0 + self.rand() * 18.0) } else { 0.0 };
        let sat = if (0.6..0.8).contains(&pick) || pick >= 0.8 { (self.rand() * 2.0 - 1.0) * 0.35 } else { 0.0 };
        if hue == 0.0 && sat == 0.0 { rgba } else { shift(rgba, hue, sat) }
    }

    fn spark(&mut self, x: f32, y: f32, rgba: u32, power: f32, now: f64) {
        let side = if self.rand() < 0.5 { -1.0 } else { 1.0 };
        let life = LIFE_MS * (0.6 + self.rand() * 0.6);
        let size = 0.2 + self.rand() * 0.15;
        let vx = side * (2.0 + self.rand() * 9.0) * power;
        let vy = -(3.0 + self.rand() * 9.0) * power;
        let shrink = -size * 0.5 / (life / 1000.0);
        self.push(Quad { vx, vy, ay: GRAVITY, fade: 0.7, dw: shrink, dh: shrink, ..Quad::square(x, y, size, life, rgba) }, now);
    }

    fn band(&mut self, row: f32, color: u32, now: f64) {
        let w = WIDTH as f32;
        let cy = row + 0.5;
        let secs = BAND_MS / 1000.0;
        let (dw, dh) = (1.0 / secs, 0.5 / secs);
        self.push(Quad { w, h: 1.0, dw, dh, ..Quad::square(w / 2.0, cy, 1.0, BAND_MS / 4.0, alpha(WHITE, 0.85)) }, now);
        self.push(Quad { w, h: 1.0, dw, dh, ..Quad::square(w / 2.0, cy, 1.0, BAND_MS, alpha(color, 0.85)) }, now);
        let dir = if self.rand() < 0.5 { 1.0 } else { -1.0 };
        let span = w * 1.4 + 2.5;
        let start = if dir > 0.0 { -1.25 } else { w + 1.25 };
        self.push(Quad { vx: dir * span / secs, w: 2.5, h: 0.18, ..Quad::square(start, row + 0.49, 1.0, BAND_MS, WHITE) }, now);
    }

    fn ring(&mut self, cx: f32, cy: f32, size: f32, color: u32, now: f64) {
        let life = RING_MS;
        let secs = life / 1000.0;
        let h0 = 0.6;
        let hv = size / secs;
        let lw = 0.2;
        let dl = -lw / secs;
        for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            let horizontal = dx == 0.0;
            let (w, h, dw, dh) = if horizontal { (h0 * 2.0 + lw, lw, hv * 2.0, dl) } else { (lw, h0 * 2.0 + lw, dl, hv * 2.0) };
            self.push(Quad { vx: dx * hv, vy: dy * hv, w, h, dw, dh, ..Quad::square(cx + dx * h0, cy + dy * h0, 1.0, life, color) }, now);
        }
        let s = 0.26;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            for j in 0..3 {
                let q = h0 * 1.35 - j as f32 * s * 1.2;
                let v = hv * 1.35;
                self.push(Quad { vx: dx * v, vy: dy * v, ..Quad::square(cx + dx * q, cy + dy * q, s, life, WHITE) }, now);
            }
        }
    }

    /// Sends `lines` of attack from `from` to `to`, both in this board's cells (a target on
    /// another board is given relative to this one). The shot arcs up and over, trails sparks in
    /// `rgba` and bursts on arrival. Returns the arrival time in the caller's clock, or `now_ms`
    /// when effects are off so the receiver can update at once.
    pub fn launch(&mut self, from: (f32, f32), to: (f32, f32), lines: u32, rgba: u32, now_ms: f64) -> f64 {
        if !self.effects_on || lines == 0 {
            return now_ms;
        }
        let secs = FLIGHT_MS / 1000.0;
        let ay = FLIGHT_LIFT;
        let vx = (to.0 - from.0) / secs;
        let vy = (to.1 - from.1) / secs - ay * secs / 2.0;
        let size = (0.5 + lines as f32 * 0.06).min(1.0);
        let trail = if self.reduced { 3 } else { 8 + lines.min(8) as usize };
        let flight = Quad { vx, vy, ay, life: FLIGHT_MS, ..Quad::square(from.0, from.1, size, FLIGHT_MS, rgba) };
        for j in (1..trail).rev() {
            let k = 1.0 - j as f32 / trail as f32;
            let tint = alpha(self.tint(rgba), 0.25 + 0.5 * k);
            self.push_at(Quad { w: size * (0.35 + 0.6 * k), h: size * (0.35 + 0.6 * k), rgba: tint, ..flight }, now_ms, j as f32 * TRAIL_STEP_MS);
        }
        self.push_at(Quad { w: size * 1.9, h: size * 1.9, rgba: alpha(rgba, 0.35), ..flight }, now_ms, 0.0);
        self.push_at(Quad { rgba: alpha(WHITE, 0.95), ..flight }, now_ms, 0.0);
        let land = FLIGHT_MS;
        let n = if self.reduced { 4 } else { 10 + 2 * lines.min(8) as usize };
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU + self.rand() * 0.5;
            let v = 5.0 + self.rand() * 7.0;
            let life = LIFE_MS * (0.5 + self.rand() * 0.4);
            let sz = 0.18 + self.rand() * 0.14;
            let c = alpha(self.tint(rgba), PARTICLE_ALPHA);
            self.push_at(Quad {
                vx: a.cos() * v,
                vy: a.sin() * v,
                ay: GRAVITY * 0.5,
                fade: 0.6,
                dw: -sz * 0.5 / (life / 1000.0),
                dh: -sz * 0.5 / (life / 1000.0),
                ..Quad::square(to.0, to.1, sz, life, c)
            }, now_ms, land);
        }
        self.push_at(Quad { w: 1.4, h: 1.4, dw: 3.0, dh: 3.0, ..Quad::square(to.0, to.1, 1.4, 160.0, alpha(WHITE, 0.8)) }, now_ms, land);
        now_ms + land as f64
    }

    fn push(&mut self, q: Quad, now: f64) {
        self.push_at(q, now, 0.0);
    }

    /// Adds a quad that appears `delay` ms after `now`.
    fn push_at(&mut self, q: Quad, now: f64, delay: f32) {
        if !self.alive(now) && self.head != 0 {
            if self.dirty.is_some() {
                self.written = self.capacity;
            }
            self.head = 0;
            self.span = 0;
        }
        if !self.alive(now) && now - self.epoch > EPOCH_SPAN_MS {
            for q in self.data.as_chunks_mut::<STRIDE>().0 {
                q[LIFE] = 0.0;
            }
            self.epoch = now;
            self.dirty = Some((0, self.capacity));
            self.written = self.capacity;
        }
        let i = self.head;
        self.head = (self.head + 1) % self.capacity;
        self.span = self.span.max(i + 1);
        let d = &mut self.data[i * STRIDE..(i + 1) * STRIDE];
        let [r, g, b, a] = q.rgba.to_be_bytes().map(|v| v as f32 / 255.0);
        d.copy_from_slice(&[q.x, q.y, q.vx, q.vy, q.ay, (now - self.epoch) as f32 + delay, q.life, q.fade, q.w, q.h, q.dw, q.dh, r, g, b, a]);
        self.alive_until = self.alive_until.max(now + (delay + q.life) as f64);
        self.written += 1;
        self.dirty = Some(match self.dirty {
            None => (i, i + 1),
            Some((first, _)) => (first, i + 1),
        });
    }
}

fn mean(it: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = it.fold((0.0, 0), |(s, n), v| (s + v, n + 1));
    if n == 0 { 0.0 } else { sum / n as f32 }
}

/// Rotates hue by `hue` degrees and scales saturation by `1 + sat`, keeping lightness and alpha.
pub fn shift(rgba: u32, hue: f32, sat: f32) -> u32 {
    let [r, g, b, a] = rgba.to_be_bytes().map(|v| v as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (mut h, mut s) = (0.0, 0.0);
    if d > 0.0 {
        s = d / (1.0 - (2.0 * l - 1.0).abs());
        h = 60.0
            * if max == r {
                ((g - b) / d).rem_euclid(6.0)
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
    }
    let h = (h + hue).rem_euclid(360.0);
    let s = (s * (1.0 + sat)).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let q = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u32;
    (q(r) << 24) | (q(g) << 16) | (q(b) << 8) | (a * 255.0).round() as u32
}

/// The opacities of the layers of a trail `fall` rows long, shortest first: the n-th shortest reaches
/// n of their number's shares up the trail, and together they make it `peak` opaque at the bottom and
/// fade it in even steps to nothing at the top.
fn trail_layers(fall: f32, peak: f32) -> Vec<f32> {
    if fall <= 0.0 {
        return Vec::new();
    }
    let n = ((fall * 4.0).ceil() as usize).clamp(1, DROP_TRAIL_LAYERS);
    // Band k, counted from the bottom, is under layers k and up and should be peak * (1 - k / n).
    let band = |k: usize| peak * (1.0 - k as f32 / n as f32);
    (0..n).map(|k| 1.0 - (1.0 - band(k)) / (1.0 - band(k + 1))).collect()
}

/// `rgba` taken a share `k` of the way to white, alpha kept.
fn whiten(rgba: u32, k: f32) -> u32 {
    let [r, g, b, a] = rgba.to_be_bytes();
    let w = |v: u8| (v as f32 + (255.0 - v as f32) * k).round() as u32;
    (w(r) << 24) | (w(g) << 16) | (w(b) << 8) | a as u32
}

fn alpha(rgba: u32, a: f32) -> u32 {
    (rgba & !0xff) | ((a * 255.0).round() as u32 & 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PieceKind;

    fn clear(lines: u8, spin: Spin) -> ClearInfo {
        ClearInfo { piece: PieceKind::T, lines, spin, b2b: 0, b2b_bonus: false, combo: 0, attack: 0, all_clear: false, bombs: 0 }
    }

    fn impact(rows: &[u8]) -> Impact {
        Impact { kind: PieceKind::T, cells: vec![(4, 20), (5, 20), (6, 20), (5, 19)], dropped: None, cleared: rows.iter().map(|&r| (r, [1; WIDTH])).collect() }
    }

    #[test]
    fn span_restarts_once_the_pool_is_dead() {
        let mut fx = Fx::new(2048, 1);
        let burst = [GameEvent::Impact(impact(&[20, 21])), GameEvent::Clear(clear(2, Spin::None))];
        fx.react(&burst, 0.0);
        let first = fx.span();
        fx.react(&burst, 100.0);
        assert!(fx.span() > first);
        fx.take_dirty();
        fx.react(&burst, 5000.0);
        assert!(fx.span() < first * 2);
        assert_eq!(fx.take_dirty().map(|d| d.0), Some(0));
    }

    #[test]
    fn quad_bursts_shake_and_expire() {
        let mut fx = Fx::new(2048, 1);
        fx.react(&[GameEvent::Impact(impact(&[18, 19, 20, 21])), GameEvent::Clear(clear(4, Spin::None))], 1000.0);
        let (first, end) = fx.take_dirty().unwrap();
        assert_eq!(first, 0);
        assert!(end > 80, "{end} quads");
        assert!(fx.shaking(1100.0) && fx.shake_offset(1001.0) != (0.0, 0.0));
        assert!(fx.alive(1300.0));
        assert!(!fx.busy(3000.0));
        assert_eq!(fx.shake_offset(3000.0), (0.0, 0.0));
    }

    #[test]
    fn a_hard_drop_trails_down_to_where_it_lands_and_flashes_there() {
        let mut fx = Fx::new(256, 1);
        fx.set_palette(&[0, 0x50dc_e6ff, 0x5a6e_f0ff, 0xf5a0_3cff, 0xf0d7_46ff, 0x6ed7_5aff, 0xb95a_dcff, 0xeb50_5fff]);
        let t = Impact { dropped: Some(12), ..impact(&[]) };
        fx.react(&[GameEvent::Impact(t.clone())], 1000.0);
        let (first, end) = fx.take_dirty().unwrap();
        let quads = &fx.data().as_chunks::<STRIDE>().0[first..end];
        // A flash on each of its four cells, then the layers of a trail over each of its three columns.
        assert_eq!(quads.len(), 4 + 3 * DROP_TRAIL_LAYERS);
        let light = whiten(fx.palette[PieceKind::T as usize], DROP_WHITE);
        let [r, g, b, _] = light.to_be_bytes().map(|v| v as f32 / 255.0);
        assert!(quads.iter().all(|q| (q[RGBA] - r).abs() < 1e-3 && (q[RGBA + 1] - g).abs() < 1e-3 && (q[RGBA + 2] - b).abs() < 1e-3));
        for (q, &(x, y)) in quads.iter().zip(&t.cells) {
            assert_eq!((q[X0], q[Y0], q[W0], q[H0]), (x as f32 + 0.5, y as f32 + 0.5, 1.0, 1.0));
            assert_eq!(q[LIFE], DROP_FLASH_MS);
        }
        let trail = &quads[4..];
        // A cell wide all the way, so neighbouring columns meet with nothing between them.
        assert!(trail.iter().all(|q| q[W0] == 1.0 && q[DW] == 0.0 && q[X0].fract() == 0.5));
        // The middle column's top cell is on row 19: its trail runs from row 7 down to there.
        let middle: Vec<_> = trail.iter().filter(|q| q[X0] == 5.5).collect();
        assert!(middle.iter().all(|q| q[Y0] + q[H0] / 2.0 == 19.0));
        assert_eq!(middle.iter().map(|q| q[Y0] - q[H0] / 2.0).fold(f32::MAX, f32::min), 7.0);
        // Stacked, the layers are the trail's full strength at the piece and fade to nothing above it.
        let at = |row: f32| 1.0 - middle.iter().filter(|q| (q[Y0] - q[H0] / 2.0) <= row).map(|q| 1.0 - q[RGBA + 3]).product::<f32>();
        assert!((at(18.9) - DROP_TRAIL_ALPHA).abs() < 0.02, "{}", at(18.9));
        assert!((at(13.0) - DROP_TRAIL_ALPHA / 2.0).abs() < 0.04, "{}", at(13.0));
        assert!(at(7.05) < 0.04 && at(6.9) == 0.0);
        for q in trail {
            let secs = q[LIFE] / 1000.0;
            let (bottom, height) = (q[Y0] + q[VY] * secs + (q[H0] + q[DH] * secs) / 2.0, q[H0] + q[DH] * secs);
            assert!((bottom - (q[Y0] + q[H0] / 2.0)).abs() < 1e-4 && height.abs() < 1e-4, "pulls in to where the piece landed");
        }
        assert!(!fx.alive(1000.0 + DROP_TRAIL_MS as f64));
        // A piece that locks by itself leaves nothing.
        fx.react(&[GameEvent::Impact(impact(&[]))], 2000.0);
        assert!(fx.take_dirty().is_none());
        // Nor does a trail reach above the top of the board.
        fx.react(&[GameEvent::Impact(Impact { dropped: Some(40), ..impact(&[]) })], 3000.0);
        let (first, end) = fx.take_dirty().unwrap();
        let top = fx.data().as_chunks::<STRIDE>().0[first..end].iter().map(|q| q[Y0] - q[H0] / 2.0).fold(f32::MAX, f32::min);
        assert_eq!(top, 0.0);
    }

    #[test]
    fn a_short_drop_has_fewer_layers_and_the_same_fade() {
        assert!(trail_layers(0.0, 0.5).is_empty());
        for fall in [0.5, 1.0, 3.0, 20.0] {
            let layers = trail_layers(fall, 0.5);
            assert_eq!(layers.len(), ((fall * 4.0).ceil() as usize).min(DROP_TRAIL_LAYERS));
            let bottom = 1.0 - layers.iter().map(|a| 1.0 - a).product::<f32>();
            assert!((bottom - 0.5).abs() < 1e-4);
            assert!(layers.iter().all(|&a| a > 0.0 && a < 0.5));
        }
    }

    #[test]
    fn whitening_keeps_the_hue_and_alpha() {
        assert_eq!(whiten(0xff00_0080, 0.0), 0xff00_0080);
        assert_eq!(whiten(0xff00_0080, 1.0), 0xffff_ff80);
        assert_eq!(whiten(0x0080_ffff, 0.5), 0x80c0_ffff);
    }

    #[test]
    fn hue_and_saturation_shifts() {
        assert_eq!(shift(0xff00_00ff, 120.0, 0.0), 0x00ff_00ff);
        assert_eq!(shift(0xff00_00ff, 0.0, 0.0), 0xff00_00ff);
        assert_eq!(shift(0xbf40_40ff, 0.0, -1.0), 0x8080_80ff);
    }

    #[test]
    fn clear_pixels_are_the_placed_piece_colour_and_its_shifts() {
        let orange = 0xf5a0_3cff;
        let mut fx = Fx::new(2048, 9);
        fx.set_palette(&[0, 0x50dc_e6ff, 0x5a6e_f0ff, orange, 0xf0d7_46ff, 0x6ed7_5aff, 0xb95a_dcff, 0xeb50_5fff, 0x7878_82ff]);
        fx.react(&[GameEvent::Impact(impact(&[18, 19, 20, 21])), GameEvent::Clear(ClearInfo { piece: PieceKind::L, ..clear(4, Spin::None) })], 0.0);
        let (_, end) = fx.take_dirty().unwrap();
        let [r, g, b, _] = orange.to_be_bytes().map(|v| v as f32 / 255.0);
        let (mut same, mut other) = (0, 0);
        for q in fx.data()[..end * STRIDE].chunks(STRIDE) {
            if q[W0] >= 2.0 || q[RGBA..RGBA + 3] == [1.0, 1.0, 1.0] {
                continue;
            }
            if (q[RGBA] - r).abs() < 1e-3 && (q[RGBA + 1] - g).abs() < 1e-3 && (q[RGBA + 2] - b).abs() < 1e-3 {
                same += 1;
            } else {
                other += 1;
                assert!(q[RGBA] > q[RGBA + 2], "still a warm orange family: {:?}", &q[RGBA..]);
            }
        }
        assert!(same > 20 && other > 20, "{same} plain, {other} shifted");
    }

    #[test]
    fn settings_switch_parts_off() {
        let mut fx = Fx::new(256, 1);
        fx.effects_on = false;
        fx.react(&[GameEvent::Impact(impact(&[21])), GameEvent::Clear(clear(1, Spin::Full))], 0.0);
        assert!(fx.take_dirty().is_none());
        assert!(fx.shaking(10.0));
        fx.shake_on = false;
        fx.react(&[GameEvent::GarbageReceived { lines: 4 }], 1000.0);
        assert!(!fx.shaking(1010.0));
    }

    #[test]
    fn spins_without_lines_burst_at_the_piece() {
        let mut fx = Fx::new(256, 3);
        fx.react(&[GameEvent::Impact(impact(&[])), GameEvent::Clear(clear(0, Spin::Full))], 0.0);
        let (_, end) = fx.take_dirty().unwrap();
        assert!(end >= 18);
        let d = fx.data();
        assert_eq!((d[X0], d[Y0]), (5.5, 20.25));
    }

    #[test]
    fn a_full_pool_overwrites_the_oldest() {
        let mut fx = Fx::new(64, 1);
        for k in 0..10 {
            fx.react(&[GameEvent::Impact(impact(&[18, 19, 20, 21])), GameEvent::Clear(clear(4, Spin::None))], k as f64);
        }
        assert_eq!(fx.data().len(), 64 * STRIDE);
        assert_eq!(fx.take_dirty(), Some((0, 64)));
        fx.react(&[GameEvent::Impact(impact(&[])), GameEvent::Clear(clear(0, Spin::Mini))], 20.0);
        let (first, end) = fx.take_dirty().unwrap();
        assert_ne!(first, 0);
        assert!(end < first || end - first < 64);
    }

    #[test]
    fn attacks_fly_to_the_target_and_burst_there() {
        let mut fx = Fx::new(512, 3);
        let at = fx.launch((5.0, 18.0), (30.0, 22.0), 4, 0xff0000ff, 1000.0);
        assert_eq!(at, 1000.0 + FLIGHT_MS as f64);
        let q = fx.data().as_chunks::<STRIDE>().0;
        let head = q.iter().find(|q| q[RGBA] == 1.0 && q[RGBA + 1] == 1.0 && q[W0] < 1.0).expect("white head");
        let t = FLIGHT_MS / 1000.0;
        let x = head[X0] + head[VX] * t;
        let y = head[Y0] + head[VY] * t + head[AY] * t * t / 2.0;
        assert!((x - 30.0).abs() < 1e-3 && (y - 22.0).abs() < 1e-3, "lands at ({x}, {y})");
        assert!(head[VY] < 0.0, "arcs upward first");
        let burst = q.iter().filter(|q| q[LIFE] > 0.0 && q[T0] >= FLIGHT_MS - 1.0 && q[X0] == 30.0).count();
        assert!(burst >= 10, "burst at the meter: {burst}");
        assert!(fx.alive(1000.0 + FLIGHT_MS as f64 + 100.0));
        fx.effects_on = false;
        assert_eq!(fx.launch((0.0, 0.0), (1.0, 1.0), 2, 0, 5.0), 5.0);
    }
}
