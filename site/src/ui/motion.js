import { accent } from "../accent.js";

// The menu is a cube pivoting on the board. Every layer turns by the same angle; its depth z decides which
// way it swings: the near face (cards, tiles) toward the focused item, the far face (backdrop, and the board
// seen through the frame) away from it. One loop moves all of it with springs, which keep their speed when
// the target changes mid-flight. It writes transforms and never reads the page back while moving, so a sweep
// across the menu doesn't wait on style or layout.

const STAGE = [1600, 900];
const SHIFT = [110, 72];
const TURN = [30, -20];
const EYE = 1300;
const FRAME_Z = 0.3;
const FAR_Z = -1.2;
// The far face is drawn to just fit the frame when level, so any tilt slides its edges under the border.
const FAR_SCALE = 1.14;
// The title and the prompt hang between the two and stay whole at every tilt.
const CAPTION_Z = -0.1;
const SWING = { w: 13, z: 0.68 };
const HUG = { w: 17, z: 0.9 };
const RING_TAU = 0.045;
const RING_PAD = 9;
const FRAME_PAD = 22;
const CORNER = 24;
// The hover and focus nudges in style.css, which the ring follows.
const LIFT = { card: [-2, -3], tile: [0, -4] };
const SWEEP_S = 0.8;

class Spring {
  constructor(x = 0) {
    this.jump(x);
  }

  jump(x) {
    this.x = this.to = x;
    this.v = 0;
  }

  step(dt, { w, z }) {
    const x = this.x - this.to;
    const d = w * Math.sqrt(1 - z * z);
    const b = (this.v + z * w * x) / d;
    const e = Math.exp(-z * w * dt);
    const c = Math.cos(d * dt);
    const s = Math.sin(d * dt);
    this.x = this.to + e * (x * c + b * s);
    this.v = e * (this.v * c - (x * d + z * w * b) * s);
  }

  resting(eps) {
    return Math.abs(this.x - this.to) < eps && Math.abs(this.v) < eps * 10;
  }
}

function bezier(x1, y1, x2, y2) {
  const at = (a, b, t) => 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3;
  return (x) => {
    let lo = 0;
    let hi = 1;
    for (let i = 0; i < 14; i++) {
      const t = (lo + hi) / 2;
      if (at(x1, x2, t) < x) lo = t;
      else hi = t;
    }
    return at(y1, y2, (lo + hi) / 2);
  };
}

// Where `el` is laid out in `outer`, less what anything on the way there has been scrolled by.
function within(el, outer) {
  let x = 0;
  let y = 0;
  for (let n = el; n && n !== outer; n = n.offsetParent) {
    const up = n.offsetParent;
    x += n.offsetLeft - (up?.scrollLeft ?? 0);
    y += n.offsetTop - (up?.scrollTop ?? 0);
  }
  return [x, y];
}

// What moves `el` from where it is laid out: its own step in the column's bend, and its lift under the pointer.
function nudge(el) {
  const lift = LIFT[el.classList[0]] ?? [0, 0];
  return [lift[0] + (parseFloat(el.style.translate) || 0), lift[1]];
}

const SWEEP_EASE = bezier(0.3, 0.6, 0.2, 1);
const EASE = bezier(0.25, 0.1, 0.25, 1);

// The stripes and the wave of pluses that cross the frame when its content changes.
function drawSweep(ctx, w, h, t) {
  ctx.clearRect(0, 0, w, h);
  [[90, `rgba(${accent.rgb},0.16)`], [24, `rgba(${accent.rgb},0.45)`], [8, "rgba(255,255,255,0.5)"]].forEach(([width, color], i) => {
    const p = (t - i * 0.06) / 0.62;
    if (p < 0 || p > 1) return;
    ctx.save();
    ctx.translate((-0.2 + 1.45 * SWEEP_EASE(p)) * w + width / 2, h / 2);
    ctx.rotate((24 * Math.PI) / 180);
    ctx.fillStyle = color;
    ctx.fillRect(-width / 2, -h * 0.9, width, h * 1.8);
    ctx.restore();
  });
  for (let k = 0; k < 60; k++) {
    const c = k % 12;
    const r = Math.floor(k / 12);
    const p = (t - Math.abs(c - 5.5) * 0.035 - r * 0.02) / 0.5;
    if (p <= 0 || p >= 1) continue;
    const grow = p < 0.35;
    const u = EASE(grow ? p / 0.35 : (p - 0.35) / 0.65);
    const s = grow ? 0.3 + 0.85 * u : 1.15 - 0.35 * u;
    const x = (0.05 + c * 0.082) * w + 7.5;
    const y = (0.1 + r * 0.19) * h + 7.5;
    ctx.fillStyle = `rgba(${accent.rgb},${grow ? u : 1 - u})`;
    ctx.fillRect(x - 0.5, y - 7.5 * s, 1, 15 * s);
    ctx.fillRect(x - 7.5 * s, y - 0.5, 15 * s, 1);
  }
}

export class MenuMotion {
  constructor({ stage, frame, far, captions, fx, ring, still }) {
    Object.assign(this, { stage, frame, far, captions, fx, still });
    this.ctx = fx.getContext("2d");
    this.corners = [...ring.children];
    this.sx = new Spring();
    this.sy = new Spring();
    // Where the target puts the aim, and what the device's tilt adds to it (ui/tilt.js).
    this.aimAt = [0, 0];
    this.tilted = [0, 0];
    this.fw = new Spring();
    // How far the tiles reach in over the board's edge: a theme's --lean while one of them has the focus, else 0.
    this.lean = new Spring();
    this.ring = null;
    this.layers = [];
    this.fitted = false;
    this.zoom = 1;
    this.target = null;
    this.lane = null;
    this.moving = false;
    this.sweepAt = null;
  }

  // `width` is the frame's width once settled. The page lays out for it at once and only the drawn width
  // springs there, so the offsets that hide the jump have to go in before that layout is painted.
  layout(fitted, zoom, width) {
    this.target = null;
    if (!fitted && this.fitted) this.clear();
    if (!fitted) this.tilted = [0, 0];
    if (!this.fitted || this.still()) this.fw.jump(width);
    this.fw.to = width;
    this.fitted = fitted;
    this.zoom = zoom;
    if (!fitted) return;
    this.place();
    this.wake();
  }

  // The target has moved where it stands, as a card does when its column scrolls.
  aim() {
    this.target = null;
  }

  // A little more turn on top of the aim, from the device's tilt; true if the menu has to move for it.
  tilt(x, y) {
    if (!this.fitted || this.still()) return false;
    this.tilted = [x, y];
    this.retarget();
    this.wake();
    return true;
  }

  retarget() {
    this.sx.to = this.aimAt[0] + this.tilted[0];
    this.sy.to = this.aimAt[1] + this.tilted[1];
  }

  wake() {
    if (this.moving || !this.fitted) return;
    this.moving = true;
    this.stage.classList.add("moving");
  }

  rest() {
    this.moving = false;
    this.stage.classList.remove("moving");
  }

  clear() {
    this.rest();
    this.lean.jump(0);
    for (const { el } of this.layers) {
      el.style.transform = "";
      el.style.removeProperty("--fw");
    }
    this.far.style.transform = this.captions.style.transform = this.frame.style.width = "";
    this.layers = [];
  }

  // Measure the target where it sits at rest, not where the tilt has moved it: the aim has no feedback that
  // way, and the ring can be projected from it. The layer turns about its own middle, wherever in it the target
  // is, so the two are measured apart: the layer in the stage, and the target in the layer as it is scrolled.
  measure(t, lane) {
    const layer = t.closest("[data-z]");
    const [left, top] = within(layer, this.stage);
    const [inX, inY] = within(t, layer);
    const [dx, dy] = nudge(t);
    const box = {
      x: left + inX + dx, y: top + inY + dy, w: t.offsetWidth, h: t.offsetHeight,
      layer, cx: left + layer.offsetWidth / 2, cy: top + layer.offsetHeight / 2,
    };
    this.box = box;
    // Held still, the menu settles level, from wherever it was turned when the parallax was switched off.
    if (this.still()) {
      this.aimAt = [0, 0];
      this.tilted = [0, 0];
      this.lean.to = 0;
      this.retarget();
      return;
    }
    this.lean.to = layer.dataset.hug === "right" ? parseFloat(getComputedStyle(this.stage).getPropertyValue("--lean")) || 0 : 0;
    const y = lane === null ? box.y + box.h / 2 : (lane - this.stage.getBoundingClientRect().top) / this.zoom;
    this.aimAt = [(box.x + box.w / 2) / this.stage.offsetWidth - 0.5, y / this.stage.offsetHeight - 0.5];
    this.retarget();
  }

  sweep() {
    this.sweepAt = 0;
    this.sweepBox = null;
  }

  // Moves everything on by `dt`; true once nothing is left to move until the target or the layout changes.
  frameAt(dt, target, lane) {
    if (this.sweepAt !== null) this.stepSweep(dt);
    if (this.fitted) this.follow(dt, target, lane);
    return !this.moving && this.sweepAt === null;
  }

  follow(dt, target, lane) {
    if (target !== this.target || lane !== this.lane) {
      this.target = target;
      this.lane = lane;
      this.measure(target, lane);
      this.wake();
    }
    if (!this.moving) return;
    this.sx.step(dt, SWING);
    this.sy.step(dt, SWING);
    this.fw.step(dt, HUG);
    this.lean.step(dt, SWING);
    const settled = this.sx.resting(0.0003) && this.sy.resting(0.0003) && this.fw.resting(0.1) && this.lean.resting(0.1);
    if (settled) for (const s of [this.sx, this.sy, this.fw, this.lean]) s.jump(s.to);
    this.place();
    if (this.placeRing(dt) && settled) this.rest();
  }

  place() {
    if (!this.layers.length || this.layers.some((l) => !l.el.isConnected)) {
      this.layers = [...this.stage.querySelectorAll("[data-z]")].map((el) => ({ el, z: Number(el.dataset.z), hug: el.dataset.hug }));
    }
    const sx = this.sx.x;
    const sy = this.sy.x;
    const grow = this.fw.x - this.fw.to;
    const turn = `rotateY(${(sx * TURN[0]).toFixed(3)}deg) rotateX(${(sy * TURN[1]).toFixed(3)}deg)`;
    for (const l of this.layers) {
      l.x = l.z * sx * SHIFT[0] + (l.hug === "left" || l.hug === "frame" ? -grow / 2 : l.hug === "right" ? grow / 2 - this.lean.x : 0);
      l.y = l.z * sy * SHIFT[1];
      l.el.style.transform = `translate3d(${l.x.toFixed(2)}px,${l.y.toFixed(2)}px,0) ${turn}`;
      // The row under the board keeps to the frame's drawn width while it springs: laid out again at that width,
      // not stretched to it, so its words keep their shape.
      if (l.hug === "under") l.el.style.setProperty("--fw", grow ? `${this.fw.x.toFixed(2)}px` : "");
    }
    this.frame.style.width = grow ? `${this.fw.x.toFixed(2)}px` : "";
    // Seen through a parallel window, a plane behind it is only moved and scaled, so neither needs a turn of its own.
    const behind = (z) => `translate3d(${((z - FRAME_Z) * sx * SHIFT[0]).toFixed(2)}px,${((z - FRAME_Z) * sy * SHIFT[1]).toFixed(2)}px,0)`;
    this.far.style.transform = `${behind(FAR_Z)} scale(${FAR_SCALE})`;
    this.captions.style.transform = behind(CAPTION_Z);
  }

  // Where the target is drawn: its resting box through its layer's transform and the stage's perspective.
  project() {
    const { x, y, w, h, layer, cx, cy } = this.box;
    const l = this.layers.find((n) => n.el === layer);
    const grow = layer === this.frame ? this.fw.x - this.fw.to : 0;
    const ay = (this.sx.x * TURN[0] * Math.PI) / 180;
    const ax = (this.sy.x * TURN[1] * Math.PI) / 180;
    const mx = STAGE[0] / 2;
    const my = STAGE[1] / 2;
    const xs = [];
    const ys = [];
    for (const px of [x, x + w + grow]) {
      for (const py of [y, y + h]) {
        const dx = px - cx - grow / 2;
        const dy = py - cy;
        const depth = dy * Math.sin(ax);
        const k = EYE / (EYE + dx * Math.sin(ay) - depth * Math.cos(ay));
        xs.push(mx + (cx + grow / 2 + dx * Math.cos(ay) + depth * Math.sin(ay) + l.x - mx) * k);
        ys.push(my + (cy + dy * Math.cos(ax) + l.y - my) * k);
      }
    }
    return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  }

  // The four corners chase the target as drawn; true once they have caught it.
  placeRing(dt) {
    const pad = this.target === this.frame ? FRAME_PAD : RING_PAD;
    const [x0, y0, x1, y1] = this.project();
    const f = this.ring && !this.still() ? 1 - Math.exp(-dt / RING_TAU) : 1;
    let off = 0;
    this.ring = [x0 - pad, y0 - pad, x1 + pad, y1 + pad].map((v, i) => {
      const from = this.ring?.[i] ?? v;
      off = Math.max(off, Math.abs(v - from));
      return from + (v - from) * f;
    });
    const [l, t, r, b] = this.ring;
    [[l, t], [r - CORNER, t], [l, b - CORNER], [r - CORNER, b - CORNER]].forEach(([x, y], i) => {
      this.corners[i].style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`;
    });
    return off < 0.1;
  }

  stepSweep(dt) {
    const { fx, ctx } = this;
    this.sweepBox ??= [fx.clientWidth, fx.clientHeight];
    const [w, h] = this.sweepBox;
    const k = Math.min(2, (devicePixelRatio || 1) * (this.fitted ? this.zoom : 1));
    if (fx.width !== Math.round(w * k) || fx.height !== Math.round(h * k)) {
      fx.width = Math.round(w * k);
      fx.height = Math.round(h * k);
    }
    ctx.setTransform(k, 0, 0, k, 0, 0);
    this.sweepAt += dt;
    if (this.sweepAt < SWEEP_S) drawSweep(ctx, w, h, this.sweepAt);
    else {
      ctx.clearRect(0, 0, w, h);
      this.sweepAt = null;
    }
  }
}
