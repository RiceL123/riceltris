use riceltris_core::GameEvent;
use riceltris_core::fx::Fx;
use wasm_bindgen::prelude::*;

/// One board's effect pool. Its quads live in wasm memory at `ptr()` and are read in place by the renderer.
#[wasm_bindgen]
pub struct WebFx {
    fx: Fx,
}

#[wasm_bindgen]
impl WebFx {
    #[wasm_bindgen(constructor)]
    pub fn new(capacity: u32, seed: f64) -> WebFx {
        WebFx { fx: Fx::new(capacity as usize, seed as u64) }
    }

    pub fn set_palette(&mut self, colors: Vec<u32>) {
        self.fx.set_palette(&colors);
    }

    pub fn set_flags(&mut self, shake: bool, effects: bool, reduced: bool) {
        self.fx.shake_on = shake;
        self.fx.effects_on = effects;
        self.fx.reduced = reduced;
    }

    pub fn ptr(&self) -> *const f32 {
        self.fx.data().as_ptr()
    }

    /// How many quads from the start of the pool can be alive; only these need drawing.
    pub fn span(&self) -> u32 {
        self.fx.span() as u32
    }

    pub fn capacity(&self) -> u32 {
        self.fx.capacity() as u32
    }

    /// Quads written since the last call packed as `first << 16 | end`, or -1 when none.
    pub fn take_dirty(&mut self) -> i32 {
        self.fx.take_dirty().map_or(-1, |(first, end)| ((first << 16) | end) as i32)
    }

    pub fn clock(&self, now: f64) -> f32 {
        self.fx.clock(now)
    }

    pub fn alive(&self, now: f64) -> bool {
        self.fx.alive(now)
    }

    pub fn shaking(&self, now: f64) -> bool {
        self.fx.shaking(now)
    }

    pub fn busy(&self, now: f64) -> bool {
        self.fx.busy(now)
    }

    pub fn shake_x(&self, now: f64) -> f32 {
        self.fx.shake_offset(now).0
    }

    pub fn shake_y(&self, now: f64) -> f32 {
        self.fx.shake_offset(now).1
    }

    /// Sends `lines` of attack from (x0, y0) to (x1, y1) in this board's cells; returns the landing time.
    #[allow(clippy::too_many_arguments)]
    pub fn launch(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, lines: u32, rgba: u32, now: f64) -> f64 {
        self.fx.launch((x0, y0), (x1, y1), lines, rgba, now)
    }

    pub fn clear(&mut self) {
        self.fx.clear();
    }
}

impl WebFx {
    pub(crate) fn react(&mut self, events: &[GameEvent], now: f64) {
        self.fx.react(events, now);
    }
}
