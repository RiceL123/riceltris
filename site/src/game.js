import { accent } from "./accent.js";
import { Codec } from "./codec.js";
import { KICKS, kick, kicking, scuffed, shake } from "./scuffed.js";
import { FxLayer, fxCapacity, reducedMotion, rgba } from "./fx.js";
import { BOMB, BlockSprites, GHOST, GridCache, PLAIN, drawBomb, drawPiece } from "./blocks.js";
import { Layers } from "./layers.js";
import { Density } from "./density.js";
import { beside, buttonBlock, isSmall, upright } from "./phone.js";
import { CLEAR_MS, drawCount, drawVersus, inkCentered, loadFaces, sidesFor } from "./versus.js";

// The colours of the game, one set for each theme. `wellText` and `wellDim` are for words on a board, `onText` for
// words on a tag in the colour of text, `dots` for the grid in a board, `key` for an unlit key of the input display.
const DARK = {
  bg: "#0d0e10", panel: "#17181b", line: "#33363d", tick: "#8a8d95", text: "#ecebe6", dim: "#80838b", faint: "#2c2f35",
  ink: "#121316", good: "#4fd27a", bad: "#f0503c", orange: "#ff9f3a", purple: "#c06ae6", cyan: "#3fd0e0",
  field: "#08090a", dots: "#2c2f35", wellText: "#ecebe6", wellDim: "#80838b", onText: "#121316", key: "#17181b",
};
// The light theme's (themes/light/theme.css): a greyboard ground, each player's panel a paper bezel, and the boards,
// hold and next black wells with rounded corners, each named on a paper tab cut into its corner.
const LIGHT = {
  ...DARK, bg: "#c9c7c0", panel: "#f4f3ee", line: "rgba(0, 0, 0, 0.16)", tick: "#4a4944", text: "#000000", dim: "#4a4944",
  faint: "rgba(0, 0, 0, 0.13)", ink: "#000000", orange: "#f08a1c", field: "#000000", dots: "#262626",
  wellText: "#f4f3ee", wellDim: "#a3a19a", onText: "#f4f3ee", key: "#e3e1da",
};
const C = { ...DARK, get accent() { return accent.hex; }, get onAccent() { return accent.on; } };
let light = false;
// The light theme's panels, in columns: the bezel's corners, how far in from its edges the wells in its corners stand,
// and so the wells' own corners, which keep the curve of the bezel's around them. Its boxes reach this many rows higher
// than the dark theme's, for the tab with their name to clear the first piece.
const BEZEL_R = 1.8;
const BEZEL_PAD = 0.6;
const WELL_R = BEZEL_R - BEZEL_PAD;
const BOX_LIFT = 0.35;
// The light theme's textures (themes/light/textures/SOURCES.txt), laid in soft-light as its menu lays them: the
// greyboard of the ground, at its own size, and the tooth of the paper, at 360 pixels a tile.
const TEXTURES = { ground: ["themes/light/textures/greyboard.webp", 1], tooth: ["themes/light/textures/tooth.webp", 360 / 512] };
const textures = {};
/** Loads the light theme's textures, once, calling `then` as each arrives. */
function loadTextures(then) {
  for (const [name, [url]] of Object.entries(TEXTURES)) {
    if (textures[name] !== undefined) continue;
    textures[name] = null;
    const img = new Image();
    img.onload = () => {
      textures[name] = img;
      then();
    };
    img.src = url;
  }
}
// The dark theme's ground, as its menu draws it (style.css, .console): near-black, a faint line every 3 pixels and a
// grid of faint blue lines 96 pixels apart. One tile of it, drawn once.
let darkTile = null;
function darkGround() {
  if (darkTile) return darkTile;
  darkTile = document.createElement("canvas");
  darkTile.width = darkTile.height = 96;
  const t = darkTile.getContext("2d");
  t.fillStyle = "#101214";
  t.fillRect(0, 0, 96, 96);
  t.fillStyle = "rgba(255, 255, 255, 0.022)";
  for (let y = 95; y >= 0; y -= 3) t.fillRect(0, y, 96, 1);
  t.fillStyle = "rgba(150, 200, 240, 0.045)";
  t.fillRect(0, 0, 96, 1);
  t.fillRect(0, 0, 1, 96);
  return darkTile;
}
// The light theme's halftone, as its menu prints it (themes/light/theme.css, .sweep): dots 9 pixels apart in two
// patches that fade out, one at the top left and a bigger one at the bottom right. Drawn once for a screen size and
// pixel density, `w` by `h` CSS pixels.
let halftone = null;
function lightHalftone(w, h, dpr) {
  if (halftone?.width === Math.ceil(w * dpr) && halftone?.height === Math.ceil(h * dpr)) return halftone;
  halftone = document.createElement("canvas");
  halftone.width = Math.ceil(w * dpr);
  halftone.height = Math.ceil(h * dpr);
  const t = halftone.getContext("2d");
  t.scale(dpr, dpr);
  // Each: its middle, half its width and height, its darkest, and how far out from the middle it stays that dark.
  const patches = [[260, 160, 380, 280, 0.2, 0], [w - 290, h - 120, 450, 300, 0.22, 0.2]];
  for (const [cx, cy, rx, ry, dark, flat] of patches) {
    for (let y = Math.max(4.5, Math.floor((cy - ry) / 9) * 9 + 4.5); y < Math.min(h, cy + ry); y += 9) {
      for (let x = Math.max(4.5, Math.floor((cx - rx) / 9) * 9 + 4.5); x < Math.min(w, cx + rx); x += 9) {
        const d = Math.hypot((x - cx) / rx, (y - cy) / ry);
        if (d >= 1) continue;
        t.fillStyle = `rgba(0, 0, 0, ${dark * Math.min(1, (1 - d) / (1 - flat))})`;
        t.beginPath();
        t.arc(x, y, 1.8, 0, Math.PI * 2);
        t.fill();
      }
    }
  }
  return halftone;
}
function setPalette() {
  light = document.documentElement.dataset.theme === "light";
  Object.assign(C, light ? LIGHT : DARK);
}
const DISPLAY = '"Barlow Condensed", "Arial Narrow", sans-serif';
const MONO = '"JetBrains Mono", monospace';
const FLASH_MS = 150;
const LAND_MS = 180;
const CALLOUT_MS = 1300;
const CALLOUT_UNDER = 2;
const CALLOUT_TILT = (-8 * Math.PI) / 180;
const IDLE_REDRAW_MS = 100;
const SIDE = 12;
const BOARD_COL = SIDE - 1;
const NEXT_COL = BOARD_COL + 20.75;
const PANEL = NEXT_COL + SIDE;
const GAP = 0;
// A player's frame: how far down the grid it starts, which is the room a piece needs to enter over it, and its height.
const FRAME_TOP = 1.1;
const FRAME_ROWS = 22.3;
// Least room over and under the frames, in pixels, for the buttons along the top and bottom of the screen.
const EDGE = 46;
// The room beside the board for a replay's buttons, stacked there on a phone on its side.
const REPLAY_PAD = 152;
// A panel that fills the height, for a phone on its side.
const TIGHT_ROWS = 23.7;
const PIECE = 0.8;
const STATS_ROW = 15;
const REPLAY_ROWS = 2;
const GHOST_CELL = 0x40;
// Cells that move or animate: the falling piece, its ghost and bombs.
const LIVE = 0x80 | GHOST_CELL | BOMB;
export const OVERLAY = [
  [["rotate_ccw", "↺"], ["rotate_cw", "↻"], ["rotate_180", "⟲"], ["hold", "H"]],
  [["move_left", "←"], ["soft_drop", "↓"], ["move_right", "→"], ["hard_drop", "⤓"]],
];
export const ACTION_COLORS = {
  move_left: "#4fd6e3", move_right: "#4f8cf0", soft_drop: "#62d468", hard_drop: "#ef4f62",
  rotate_ccw: "#f59b3d", rotate_cw: "#f2d04b", rotate_180: "#b05de0", hold: "#ff7ac8", restart: "#aab3c5",
};

export function fmtTime(ms) {
  const t = Math.max(0, Math.floor(ms));
  return `${Math.floor(t / 60000)}:${String(Math.floor(t / 1000) % 60).padStart(2, "0")}.${String(t % 1000).padStart(3, "0")}`;
}


export class GameScreen {
  constructor(app, canvas) {
    this.app = app;
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.dirty = true;
    this.drawnAt = 0;
    this.flashes = [];
    this.sprites = new BlockSprites();
    this.grid = new GridCache();
    this.layers = new Layers();
    this.density = new Density(matchMedia("(pointer: coarse)").matches);
    this.fx = this.newFx();
    this.layer = new FxLayer(app.memory, canvas);
    this.palette = null;
    this.tuned = [];
    this.callout = { lines: [], at: -1e9 };
    this.meterHold = { value: 0, until: -1e9 };
    this.fields = {};
    this.finesseAt = -1e9;
    this.goAt = -1e9;
    this.overAt = -1e9;
    // The announcement of who plays whom, from the start of a versus count (versus.js).
    this.vs = null;
    Object.assign(this, noBoard());
    this.stats = {};
    this.history = new Float32Array();
    this.oppHistory = new Float32Array();
    this.opp = {};
    this.opps = [];
    this.oppCount = 0;
    this.insets = { top: 0, right: 0, bottom: 0, left: 0 };
    this.W = app.wasm.board_width();
    this.H = app.wasm.board_height();
    this.above = app.wasm.shown_above();
    this.pieceCells = [null];
    for (let k = 1; k <= 7; k++) this.pieceCells.push(app.wasm.piece_cells(k));
    new ResizeObserver(() => { this.resize(); }).observe(canvas);
    // Kept drawings go stale when a font arrives late or the browser drops canvas memory.
    document.fonts.addEventListener("loadingdone", () => this.redraw());
    canvas.addEventListener("contextrestored", () => this.redraw());
    setPalette();
    if (light) loadTextures(() => this.redraw());
    document.addEventListener("theme-change", () => {
      setPalette();
      if (light) loadTextures(() => this.redraw());
      this.redraw();
    });
  }

  redraw() {
    this.layers.clear();
    this.sprites = new BlockSprites();
    this.grid = new GridCache();
    this.dirty = true;
    this.paintSoon();
  }

  resize() {
    const r = this.canvas.getBoundingClientRect();
    // Hidden behind a menu: keep the canvases for the next game.
    if (r.width && r.height) this.fit(r);
    this.paintSoon();
  }

  /**
   * A game waiting behind the settings is not ticked, so nothing draws it: when it must change there (another theme, a
   * new size, a font come late), it is drawn once as it stands.
   */
  paintSoon() {
    if (this.paintQueued) return;
    this.paintQueued = true;
    requestAnimationFrame((now) => {
      this.paintQueued = false;
      if (this.app.playing || !this.stats.state || !this.canvas.getClientRects().length) return;
      this.render(now);
      this.scuff(now, true, false);
      this.dirty = false;
    });
  }

  fit(r) {
    const dpr = this.density.limit(window.devicePixelRatio || 1);
    const w = Math.round(r.width * dpr);
    const h = Math.round(r.height * dpr);
    this.dirty = true;
    if (this.canvas.width === w && this.canvas.height === h && this.dpr === dpr) return;
    this.canvas.width = w;
    this.canvas.height = h;
    this.dpr = dpr;
    // The notch and the home bar, which the page is drawn under.
    const css = getComputedStyle(this.canvas.parentElement);
    for (const side in this.insets) this.insets[side] = parseFloat(css.getPropertyValue(`--inset-${side}`)) || 0;
    this.layer.resize(w, h, r, dpr);
    this.layer.open(this.fx);
  }

  /** The slow part of the first game, as jobs to do beforehand: opening the canvases, then drawing a game no one sees. */
  warmUp() {
    const draw = () => {
      this.stats = this.app.feed.stats();
      this.peaks = this.sharedPeaks([]);
      this.render(performance.now());
      this.stats = {};
    };
    const unused = () => !this.app.playing && !this.stats.state;
    return [() => this.fit({ width: innerWidth, height: innerHeight }), draw].map((job) => () => { if (unused()) job(); });
  }

  newFx() {
    const fx = new this.app.wasm.WebFx(fxCapacity(), Math.floor(Math.random() * 2 ** 32));
    this.tune(fx);
    return fx;
  }

  tune(fx) {
    if (this.palette) fx.set_palette(this.palette);
    const st = this.app.settings;
    fx.set_flags(st.shake !== false, st.effects !== false, reducedMotion());
  }

  syncFx() {
    const { shake, effects } = this.app.settings;
    const skin = this.app.skin;
    const tuned = [shake, effects, reducedMotion(), skin];
    if (tuned.every((v, i) => v === this.tuned[i])) return;
    this.tuned = tuned;
    this.palette = new Uint32Array(skin.colors.map((c) => (typeof c === "string" ? rgba(c) : 0xffffffff)));
    this.tune(this.fx);
    for (const st of Object.values(this.opp)) this.tune(st.fx);
  }

  callouts(ev) {
    const out = [];
    const colors = this.app.skin.colors;
    if (ev.b2b_bonus) out.push([`B2B ×${ev.b2b}`, C.accent]);
    let color = C.wellText;
    if (ev.spin !== "none") color = colors[ev.piece];
    else if (ev.lines >= 4) color = colors[1];
    if (ev.title) out.push([ev.title, color, true]);
    if (ev.combo >= 1) out.push([`${ev.combo} COMBO`, C.orange]);
    if (ev.all_clear) out.push(["ALL CLEAR", C.purple]);
    if (ev.bombs) out.push([ev.bombs > 1 ? `BOMB ×${ev.bombs}` : "BOMB", C.bad]);
    if (ev.attack > 0) out.push([`+${ev.attack}`, C.bad]);
    return out;
  }

  update(now) {
    const app = this.app;
    if (this.density.slow(now)) this.resize();
    const feed = app.feed;
    const opps = feed.opponents();
    const heard = new Set();
    this.syncFx();
    for (const ev of feed.events(this.fx, now)) {
      if (KICKS[ev.cue]) kick(this.fx, now, KICKS[ev.cue](ev.variant));
      if (ev.cue && !heard.has(ev.cue + ev.variant)) {
        heard.add(ev.cue + ev.variant);
        app.audio.play(ev.cue, ev.variant);
      }
      switch (ev.type) {
        case "impact": this.impactTop = ev.top; this.impactCol = ev.col; break;
        case "clear":
          this.callout = { lines: this.callouts(ev), at: now, row: this.impactTop ?? 12, col: this.impactCol };
          if (ev.attack > 0 && opps.length === 1) this.shoot("me", this.fx, `o${opps[0].id}`, this.oppState(opps[0].id), opps[0].stats?.pending ?? 0, ev, now);
          break;
        case "finesse_fault": this.finesseAt = now; break;
        case "lines_cleared": this.flashes.push([ev.rows, now]); if (this.callout.at === now) this.callout.row = Math.min(...ev.rows); break;
        case "started": this.callout = { lines: [], at: -1e9 }; this.goAt = now; this.codec?.reset(); break;
        case "piece_locked": app.gestures.locked(); break;
        case "finished": case "top_out": this.overAt = now; app.roundOver(); break;
      }
      this.dirty = true;
    }
    const seen = new Set();
    for (const o of opps) {
      seen.add(o.id);
      const st = this.oppState(o.id);
      for (const ev of o.events(st.fx, now)) {
        if (ev.type === "impact") { st.impactTop = ev.top; st.impactCol = ev.col; }
        if (ev.type === "clear") {
          st.callout = { lines: this.callouts(ev), at: now, row: st.impactTop ?? 12, col: st.impactCol };
          if (ev.attack > 0 && opps.length === 1) this.shoot(`o${o.id}`, st.fx, "me", this, this.stats.pending ?? 0, ev, now);
        }
        if (ev.type === "lines_cleared") { st.flashes.push([ev.rows, now]); if (st.callout.at === now) st.callout.row = Math.min(...ev.rows); }
        this.dirty = true;
      }
      if (setBoard(st, o.board())) this.dirty = true;
      if (st.callout.at === now) this.placeCallout(st.callout, st.board);
      st.flashes = st.flashes.filter((f) => now - f[1] < FLASH_MS);
    }
    this.dropOpponents(seen);
    if (opps.length !== this.oppCount) { this.oppCount = opps.length; this.dirty = true; }
    this.opps = opps;
    if (setBoard(this, feed.board())) this.dirty = true;
    if (this.callout.at === now) this.placeCallout(this.callout, this.board);
    this.flashes = this.flashes.filter((f) => now - f[1] < FLASH_MS);
    const due = now - this.drawnAt >= IDLE_REDRAW_MS;
    if (this.dirty || due || this.stats.state === "countdown" || !this.stats.state || feed.inReplay()) this.stats = feed.stats();
    this.announce(now, opps);
    app.syncFinish();
    app.syncBrush();
    app.syncHold();
    app.syncVod();
    if (this.stats.danger && !this.wasDanger && !feed.inReplay()) app.audio.play("danger");
    this.wasDanger = this.stats.danger;
    const animating = this.flashes.length || opps.some((o) => this.opp[o.id].flashes.length || now - this.opp[o.id].callout.at < CALLOUT_MS)
      || now - this.callout.at < CALLOUT_MS || now - this.goAt < 600 || now - this.finesseAt < CALLOUT_MS
      || this.stats.state === "countdown" || feed.inReplay() || app.touchHeld() || this.stats.danger
      || this.fx.shaking(now) || kicking(this.fx, now) || opps.some((o) => this.opp[o.id].fx.shaking(now) || this.opp[o.id].danger)
      || now < this.meterHold.until + LAND_MS || opps.some((o) => now < this.opp[o.id].meterHold.until + LAND_MS);
    const stirred = this.dirty || animating;
    const drew = stirred || due;
    if (drew) {
      this.history = feed.history();
      this.oppHistory = opps.length === 1 && !this.L?.boards ? opps[0].history() : new Float32Array();
      this.peaks = this.sharedPeaks([this.history, this.oppHistory]);
      this.render(now);
      this.dirty = false;
      this.drawnAt = now;
    }
    const sparks = this.layer.drawn;
    this.layer.frame(now);
    const flying = sparks || this.layer.drawn;
    this.scuff(now, drew || flying, stirred || flying);
  }

  /** Starts the announcement when a count begins against anyone, and ends it when the count does. */
  announce(now, opps) {
    const counting = this.stats.state === "countdown";
    if (counting && !this.wasCounting) loadFaces(light);
    if (counting && !this.wasCounting && opps.length && !this.app.feed.inReplay() && this.app.settings.versus_intro !== false) {
      // The count is 700 ms a step, and this is its first step.
      this.vs = { at: now, total: Math.max(1, this.stats.countdown || 3) * 700, sides: sidesFor(this.app, opps) };
    }
    if (!counting) this.vs = null;
    this.wasCounting = counting;
    // What lies over the canvas, such as the card on how to play by touch, waits until the plates have gone.
    const on = !!this.vs && now - this.vs.at < this.vs.total - CLEAR_MS;
    if (on !== this.vsShown) this.canvas.parentElement.classList.toggle("vs-intro", (this.vsShown = on));
  }

  // Scuffed mode shows the game through a starved video codec (codec.js), once its canvases hold the frame.
  scuff(now, drew, stirred) {
    if (scuffed.on) this.codec ??= new Codec(this.canvas, this.layer.canvas);
    this.codec?.show(scuffed.on);
    this.codec?.tick(now, drew, stirred, this.layer.drawn && this.layer.canvas);
  }

  /** Frees what is kept for opponents who are not among the ids to `keep`. */
  dropOpponents(keep = new Set()) {
    for (const id of Object.keys(this.opp)) {
      if (keep.has(isNaN(id) ? id : Number(id))) continue;
      this.layer.forget(`o${id}`);
      this.layers.forget(`o${id}`);
      delete this.fields[`o${id}`];
      this.opp[id].fx.free();
      delete this.opp[id];
    }
  }

  oppState(id) {
    return (this.opp[id] ??= { ...noBoard(), flashes: [], callout: { lines: [], at: -1e9 }, meterHold: { value: 0, until: -1e9 }, fx: this.newFx() });
  }

  /**
   * Flies an attack from the sender's cleared rows to the receiver's garbage meter. The shot lives
   * in the sender's effect pool, so the target is expressed in the sender's board cells. The
   * receiver's meter keeps showing what it showed before until the shot lands.
   */
  shoot(fromKey, fx, toKey, receiver, pending, ev, now) {
    const from = this.fields[fromKey];
    const to = this.fields[toKey];
    if (!from || !to) return;
    const hold = receiver.meterHold;
    const shown = now < hold.until ? Math.min(hold.value, pending) : pending;
    const originX = from.x;
    const originY = from.y - this.above * from.cell;
    const meterX = to.x - 2 - (this.L.boards && receiver !== this ? to.cell * 0.4 : this.L.cw * 0.24);
    const meterY = to.y + Math.max(0, to.h - shown - ev.attack / 2) * to.cell;
    const color = this.palette?.[ev.piece] ?? 0xf0503cff;
    const land = fx.launch(this.W / 2, (this.impactTopOf(fromKey) ?? 12) + 0.5, (meterX - originX) / from.cell, (meterY - originY) / from.cell, ev.attack, color, now);
    receiver.meterHold = { value: shown, until: land };
  }

  impactTopOf(key) {
    return key === "me" ? this.impactTop : this.opp[key.slice(1)]?.impactTop;
  }

  layout() {
    const cssW = this.canvas.width / this.dpr;
    const cssH = this.canvas.height / this.dpr;
    const n = this.opps.length;
    const { touchOn: touch, feed, settings } = this.app;
    const { dpr, insets } = this;
    const tall = cssH > cssW * 1.1;
    const replay = feed.inReplay();
    const buttons = touch && settings.touch === "buttons" ? buttonBlock(cssW, cssH, insets) : null;
    const field = { above: this.above, rows: this.H - this.above };
    const actions = replay || this.app.session.in_practice();
    if (touch && tall) {
      const L = upright({ w: cssW, h: cssH, dpr, insets, opponents: n, ...field, replay, actions, buttons });
      const controls = [insets.left, cssW - insets.left - insets.right, (buttons?.height ?? insets.bottom) + 3];
      return { cssW, cssH, ...L, cols: 22, rows: this.H, portrait: true, phone: true, tight: true, buttons, controls };
    }
    const portrait = tall && n === 0;
    const tight = touch && isSmall(cssW, cssH);
    const sideL = touch ? (buttons?.left ?? insets.left) : 0;
    const usableW = cssW - sideL - (touch ? (buttons?.right ?? insets.right) : 0);
    // An upright window has no frame to keep a replay's bar and buttons off the edges, so they are left here.
    const edge = portrait && replay ? EDGE : 0;
    const usableH = cssH - insets.top - insets.bottom - 2 * edge;
    const gridCols = n >= 2 ? Math.ceil(n / 2) : 0;
    let cols = n === 1 ? 2 * PANEL + GAP : n >= 2 ? PANEL + 2 + gridCols * 13 : portrait ? 40 : PANEL;
    const top = replay ? REPLAY_ROWS : 0;
    const framed = !tight && !portrait;
    // The frames sit in the middle of the height, or under the replay bar.
    const rows = framed ? FRAME_ROWS + (replay ? top + FRAME_TOP : 0) : (tight ? TIGHT_ROWS : 27) + top;
    const deep = framed ? Math.min((usableH - 2 * EDGE) / rows, usableH / (FRAME_ROWS + 2 * FRAME_TOP)) : usableH / rows;
    // Everything stands on whole device pixels: off them, a rounding error can put two neighbouring cells a pixel apart.
    const whole = (v) => Math.floor(v * dpr) / dpr;
    const stacked = tight && replay;
    const beyond = stacked ? 2 * Math.max(0, REPLAY_PAD - sideL + insets.left) : 0;
    const unit = (across) => whole(Math.max(3, Math.min((usableW - beyond) / across, deep / 2)));
    // On a touch screen your board is never smaller for having opponents: they move out beside it instead. On a phone
    // they always do, so your board stays in the middle.
    const inset = touch && n > 0 && (tight || unit(PANEL) > unit(cols));
    if (inset) cols = PANEL;
    const cw = unit(cols);
    const ch = cw * 2;
    const ox = whole(sideL + (usableW - cols * cw) / 2);
    const oy = whole(insets.top + edge + (usableH - rows * ch) / 2 + (framed && !replay ? -FRAME_TOP : top) * ch);
    const k = Math.max(1, Math.min(1.6, Math.min(cssW, cssH) / 390));
    const boards = inset ? beside({ w: cssW, h: cssH, dpr, insets, opponents: n, ...field, cell: ch, panelRight: ox + cols * cw, actions, buttons, k }) : null;
    const controls = stacked ? [insets.left, REPLAY_PAD, (buttons?.height ?? insets.bottom) + 6] : [sideL, usableW, insets.bottom + 5];
    return { cssW, cssH, cw, ch, ox, oy, cols, rows, portrait, tight, boards, buttons, k, controls, stacked };
  }

  /** Writes `s` at a column and row. Given `opts.chip`, it is set on a pill of that colour, in the ink that suits it. */
  text(col, row, s, color, opts = {}) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    if (opts.bg) {
      ctx.fillStyle = opts.bg;
      ctx.fillRect(ox + col * cw, oy + row * ch, s.length * cw, ch);
    }
    const size = (cw / 0.6) * (opts.scale || 1);
    ctx.font = opts.display ? `${opts.bold ? 700 : 600} ${size * 1.12}px ${DISPLAY}` : `${opts.bold ? 700 : 500} ${size}px ${MONO}`;
    ctx.letterSpacing = opts.display ? `${Math.round(size * 0.08)}px` : "0px";
    ctx.textBaseline = "middle";
    ctx.textAlign = opts.align || "left";
    let x = ox + col * cw;
    const y = oy + row * ch + ch / 2;
    const fit = opts.fit ? opts.fit * cw : undefined;
    if (opts.chip) {
      const w = Math.min(ctx.measureText(s).width, fit ?? Infinity);
      const pad = size * 0.5;
      const h = size * 1.35;
      // The pill ends where the words would have, the words moved in from it.
      if (opts.align === "right") x -= pad;
      else if (opts.align !== "center") x += pad;
      const left = opts.align === "right" ? x - w : opts.align === "center" ? x - w / 2 : x;
      ctx.fillStyle = opts.chip;
      this.pill(left - pad, y - h / 2, w + 2 * pad, h);
      color = opts.chip === C.accent ? C.onAccent : C.ink;
    }
    ctx.fillStyle = color;
    ctx.fillText(s, x, y, fit);
  }

  /** In the light theme, a word in the accent is set on a chip of it: the accent alone does not show on paper. */
  accentText(col, row, s, color, opts = {}) {
    if (light && color === C.accent) opts = { ...opts, chip: color };
    this.text(col, row, s, color, opts);
  }

  pill(x, y, w, h) {
    this.ctx.beginPath();
    this.ctx.roundRect(x, y, w, h, h / 2);
    this.ctx.fill();
  }

  /**
   * A black well for the light theme's boards: a rounded rectangle, or with `tab` (from tab()) cut out of its top left
   * corner for a name, the tab's foot rounding into the well and the well's corners beside it rounding away. The well
   * is shaped, not covered, so nothing of it shows at the tab's edges.
   */
  well(x, y, w, h, r = this.L.cw * WELL_R, tab = null) {
    const ctx = this.ctx;
    ctx.fillStyle = C.field;
    ctx.beginPath();
    if (!tab) ctx.roundRect(x, y, w, h, r);
    else {
      const { tw, th, round: k } = tab;
      ctx.moveTo(x, y + th + k);
      ctx.arcTo(x, y + th, x + k, y + th, k);
      ctx.arcTo(x + tw, y + th, x + tw, y, k);
      ctx.arcTo(x + tw, y, x + w, y, k);
      ctx.arcTo(x + w, y, x + w, y + h, r);
      ctx.arcTo(x + w, y + h, x, y + h, r);
      ctx.arcTo(x, y + h, x, y, r);
      ctx.closePath();
    }
    ctx.fill();
  }

  /** The size of a well's name tab for `label`: its width, its height and the radius its corners round by. */
  tab(label, unit = this.L.cw) {
    const ctx = this.ctx;
    const size = unit * 1.3;
    ctx.font = `700 ${size}px ${DISPLAY}`;
    ctx.letterSpacing = `${Math.round(size * 0.12)}px`;
    const th = unit * 1.75;
    return { tw: ctx.measureText(label).width + unit * 2, th, round: th * 0.4, size };
  }

  /** The name in a well's tab, on what lies around the well, which shows there as the well is cut away. */
  tabLabel(x, y, label, tab, unit = this.L.cw) {
    const ctx = this.ctx;
    ctx.font = `700 ${tab.size}px ${DISPLAY}`;
    ctx.letterSpacing = `${Math.round(tab.size * 0.12)}px`;
    ctx.fillStyle = C.text;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    // A little over the middle of the tab, which the curve below it makes look lower than it is.
    ctx.fillText(label, x + unit * 0.9, y + tab.th * 0.43);
  }

  /** Fills the current path with the light theme's paper: its colour, the tooth laid in soft-light, a veil of the colour. */
  paper() {
    const ctx = this.ctx;
    ctx.fillStyle = C.panel;
    ctx.fill();
    if (!textures.tooth) return;
    ctx.save();
    ctx.globalCompositeOperation = "soft-light";
    ctx.fillStyle = this.texture("tooth");
    ctx.fill();
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = "rgba(244, 243, 238, 0.45)";
    ctx.fill();
    ctx.restore();
  }

  /** Fills the current path with the ground: the dark theme's, as its menu has it, or the light theme's greyboard and halftone. */
  groundPath() {
    const ctx = this.ctx;
    // Tiled from the screen's top left, where the menu's starts.
    ctx.fillStyle = light ? C.bg : ctx.createPattern(darkGround(), "repeat");
    ctx.fill();
    if (!light) return;
    if (textures.ground) {
      ctx.save();
      ctx.globalCompositeOperation = "soft-light";
      ctx.fillStyle = this.texture("ground");
      ctx.fill();
      ctx.restore();
    }
    // The halftone over it, from the screen's top left.
    const dots = ctx.createPattern(lightHalftone(this.L.cssW, this.L.cssH, this.dpr), "no-repeat");
    dots.setTransform(new DOMMatrix().scaleSelf(1 / this.dpr));
    ctx.fillStyle = dots;
    ctx.fill();
  }

  ground(x, y, w, h) {
    this.ctx.beginPath();
    this.ctx.rect(x, y, w, h);
    this.groundPath();
  }

  /** A texture as a pattern, tiled from the screen's top left so that every surface of it lines up. */
  texture(name) {
    const p = this.ctx.createPattern(textures[name], "repeat");
    p.setTransform(new DOMMatrix().scaleSelf(TEXTURES[name][1]));
    return p;
  }

  /** How far the light theme's well reaches past field `f` on every side. */
  wellPad(f) {
    return light ? f.cell * 0.25 : 0;
  }

  tag(x, y, label, bg, fg, align = "left", unit = this.L.cw) {
    if (bg === C.accent) fg = C.onAccent;
    else if (bg === C.text) fg = C.onText;
    const ctx = this.ctx;
    const cw = unit;
    const ch = unit * 2;
    const size = (cw / 0.6) * 0.95;
    ctx.font = `700 ${size}px ${DISPLAY}`;
    ctx.letterSpacing = `${Math.round(size * 0.12)}px`;
    const w = ctx.measureText(label).width + cw * 1.6;
    const h = ch * 0.78;
    const left = align === "center" ? x - w / 2 : x;
    ctx.fillStyle = bg;
    // A pill in the light theme, slanted at its end in the dark.
    if (light) this.pill(left, y - h / 2, w, h);
    else {
      ctx.beginPath();
      ctx.moveTo(left, y - h / 2);
      ctx.lineTo(left + w, y - h / 2);
      ctx.lineTo(left + w - h * 0.35, y + h / 2);
      ctx.lineTo(left, y + h / 2);
      ctx.fill();
    }
    ctx.fillStyle = fg;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    ctx.fillText(label, left + cw * 0.6, y + 1);
    return w;
  }

  frame(x, y, w, h) {
    const ctx = this.ctx;
    const t = Math.max(5, this.L.cw * 1.1);
    ctx.strokeStyle = C.line;
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.round(x) + 0.5, Math.round(y) + 0.5, Math.round(w), Math.round(h));
    ctx.fillStyle = C.tick;
    const X = Math.round(x), Y = Math.round(y), R = Math.round(x + w), B = Math.round(y + h);
    ctx.fillRect(R - t + 1, Y, t, 2);
    ctx.fillRect(R - 1, Y, 2, t);
    ctx.fillRect(X, B - 1, t, 2);
    ctx.fillRect(X, B - t + 1, 2, t);
  }

  boxRect(col, row, w, h) {
    const { cw, ch, ox, oy } = this.L;
    return [ox + col * cw + cw / 2, oy + row * ch + ch / 2, (w - 1) * cw, (h - 1) * ch];
  }

  /** A box for hold or next; `side` is the side it is on of the board, -1 or 1, which the light theme keeps it clear of. */
  box(col, row, w, h, title, side = 0) {
    const rect = this.boxRect(col, row, w, h);
    const [l, r] = this.boxInset(side).map((v) => v * this.L.cw);
    const up = light ? this.L.ch * BOX_LIFT : 0;
    this.titled([rect[0] + l, rect[1] - up, rect[2] - l - r, rect[3] + up], title, this.L.cw);
  }

  /**
   * How far, in columns, the light theme draws a box in from its left and right, so that the panel's edge, the box and
   * the board's well all stand the same distance apart.
   */
  boxInset(side) {
    return !light ? [0, 0] : side < 0 ? [0.2, 0.6] : side > 0 ? [0.85, 0.2] : [0, 0];
  }

  /** A box for hold or next at `rect`, in pixels, named `title`. */
  titled(rect, title, unit) {
    if (light) {
      const tab = this.tab(title, unit);
      this.well(...rect, unit * WELL_R, tab);
      this.tabLabel(rect[0], rect[1], title, tab, unit);
      return;
    }
    this.ctx.fillStyle = C.panel;
    this.ctx.fillRect(...rect);
    this.frame(...rect);
    this.tag(rect[0] - 1, rect[1], title, C.text, C.ink, "left", unit);
  }

  render(now) {
    const L = (this.L = this.layout());
    const boardTop = L.oy + this.above * L.ch;
    if (this.app.touchOn && boardTop !== this.boardTop) {
      // The paint colours sit just over the board.
      this.boardTop = boardTop;
      this.canvas.parentElement.style.setProperty("--board-top", `${boardTop}px`);
    }
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    const s = this.stats;
    if (!s.state) {
      this.ground(0, 0, L.cssW, L.cssH);
      return;
    }
    const replay = this.app.feed.inReplay();
    if (replay) this.placeControls(L);
    const sides = this.sides(s);
    const hud = !L.portrait && (replay || !this.opps.length) && this.app.settings.input_hud;
    for (const d of sides) d.shift = shake(d.fx, now).map((v) => Math.round(v * L.ch * this.dpr) / this.dpr);
    const back = () => this.back(sides, hud);
    if (sides.some((d) => d.shift[0] || d.shift[1])) back();
    else this.keep("back", 0, 0, this.canvas.width, this.canvas.height, [L.cw, L.ox, L.oy, L.portrait, L.phone, L.count, this.dpr, hud, this.app.skin, ...sides.flatMap((d) => d.inputs)], back);
    for (const d of sides) this.side(d, now);
    // Every column of a drag is a press, so finesse means nothing there.
    if (!L.portrait && !this.app.gestures.playing && now - this.finesseAt < CALLOUT_MS) this.text(SIDE / 2, 11, "FINESSE", C.bad, { align: "center", bold: true, display: true });
    if (hud) this.overlay(0, 12, (action) => (replay ? s.inputs.includes(action) : this.app.input.lit(action, now)));
    if (L.phone) this.phoneLine(s);
    else if (L.portrait) this.portraitLine(s);
    for (const d of sides) this.overlays(d.field, d.s, now, !!d.o);
    if (L.boards) this.opps.forEach((o, i) => this.smallBoard(L.boards[i], o, now));
    else if (this.opps.length >= 2) this.opps.forEach((o, i) => this.miniBoard(PANEL + 2 + Math.floor(i / 2) * 13, (i % 2) * 12 + 0.5, o, now));
    if (replay) (L.phone ? this.phoneReplayBar(this.app.feed.replayInfo()) : this.replayBar(this.app.feed.replayInfo()));
    if (L.buttons) this.app.layoutTouch(L);
    if (this.vs) {
      drawVersus(ctx, {
        w: L.cssW, h: L.cssH, t: now - this.vs.at, total: this.vs.total, count: s.countdown ?? "", sides: this.vs.sides, C, light, calm: reducedMotion(),
        top: this.insets.top, bottom: L.buttons ? L.buttons.height : this.insets.bottom,
      });
    }
  }

  /** Draws a part of the screen, given in device pixels, through its layer: `paint` runs only when `inputs` change. */
  keep(name, x, y, w, h, inputs, paint) {
    const main = this.ctx;
    main.save();
    main.setTransform(1, 0, 0, 1, 0, 0);
    this.layers.draw(main, name, x, y, w, h, inputs, (ctx) => {
      this.ctx = ctx;
      ctx.setTransform(this.dpr, 0, 0, this.dpr, -x, -y);
      paint();
      this.ctx = main;
    });
    main.restore();
  }

  /** The full-size boards on screen: what each shows, where its columns sit, and the inputs its fixed parts depend on. */
  sides(s) {
    const wide = (base) => ({ base, hold: [base, SIDE], col: base + BOARD_COL, queue: [base + NEXT_COL, SIDE] });
    const me = { key: "me", s, fx: this.fx, view: this, title: this.app.feed.title(s), color: C.text, history: this.history, next: s.next };
    const sides = [this.L.phone
      ? { ...me, col: 0, next: s.next.slice(0, this.L.count) }
      : this.L.portrait
      ? { ...me, hold: [1, 9], col: 9, queue: [30.25, 9], next: s.next.slice(0, 4) }
      : { ...me, ...wide(0), lines: this.myLines(s) }];
    if (this.opps.length === 1 && !this.L.boards) {
      const o = this.opps[0];
      const st = this.opp[o.id];
      sides.push({
        key: `o${o.id}`, o, s: o.stats, fx: st.fx, view: st, title: o.name, color: C.accent, history: this.oppHistory,
        next: (o.stats.next ?? []).slice(0, 5), ...wide(PANEL + GAP), lines: this.oppLines(o.stats, o),
      });
      st.danger = o.stats.danger;
    }
    for (const d of sides) {
      const left = d.s.sprint && d.s.state === "playing" ? d.s.goal - d.s.progress : 0;
      d.field = this.fieldAt(d.col);
      d.left = left > 0 && left <= d.field.h ? left : 0;
      this.fields[d.key] = d.field;
      d.inputs = [d.view.locked, d.title, d.s.can_hold, d.s.hold, d.s.hold_used, d.next.join(), d.left];
      if (d.lines) d.inputs.push(d.lines.map((l) => l[0]).join(), d.history.length, d.history.subarray(-3).join(), ...this.peaks);
    }
    this.mine = sides[0].field;
    return sides;
  }

  /** Runs `draw` moved by the board's shake. */
  shaken(d, draw) {
    this.ctx.save();
    this.ctx.translate(...d.shift);
    draw();
    this.ctx.restore();
  }

  /** Everything that stays put between pieces: frames, hold and next, the stack, charts, labels and unlit keys. */
  back(sides, hud) {
    // Kept apart, as this is drawn again for every piece, and for every frame of a shake.
    const { cssW, cssH } = this.L;
    this.keep("ground", 0, 0, this.canvas.width, this.canvas.height, [this.dpr], () => this.ground(0, 0, cssW, cssH));
    for (const d of sides) {
      const queue = () => this.nextBox(d.queue[0], 1, d.queue[1], d.next);
      this.shaken(d, () => {
        if (d.base !== undefined) this.panelFrame(d.base);
        if (this.L.phone) this.phoneBoxes(d);
        else this.holdBox(d.hold[0], 1, d.hold[1], d.s);
        if (this.L.portrait && !this.L.phone) queue();
        this.stack(d);
        if (d.left) this.tag(d.field.x + d.field.cell * this.W + this.wellPad(d.field) + this.L.cw * 0.6, this.finishY(d), `${d.left}`, C.accent, C.ink);
        if (!this.L.portrait) queue();
      });
      if (!d.lines) continue;
      // Each player's charts are in their own colour, but on paper the accent does not show: there they are in ink.
      this.graphs(d.queue[0] + 1, d.next.length * 2 + 5, SIDE - 1.5, d.history, light ? C.text : d.color, this.peaks);
      this.statLabels(d.base, d.lines);
    }
    if (hud) this.overlay(0, 12, null);
  }

  /** The moving parts of one board, over its fixed ones. */
  side(d, now) {
    const { s, field, view, fx } = d;
    this.shaken(d, () => {
      this.pieces(d, now);
      if (d.left) this.finishLine(d);
      if (s.danger && this.L.portrait) this.danger(field, now);
      else if (s.danger && s.state === "playing") this.danger(field, now, false, d.next.length ? this.boxRect(d.queue[0], 1, d.queue[1], d.next.length * 2 + 2) : null);
      this.meter(s.pending, field, view.meterHold, now);
      this.boardCallout(field, view.callout, now);
    });
    this.layer.board(d.key, fx);
    this.layer.place(d.key, field.x, field.y - this.above * field.cell, field.cell);
    if (d.lines) this.statValues(d.base, d.lines);
  }

  holdBox(col, row, w, s) {
    if (!s.can_hold) return;
    this.box(col, row, w, 4, "HOLD", -1);
    if (s.hold > 0) {
      const { cw, ch, ox, oy } = this.L;
      const size = ch * PIECE;
      const [l, r] = this.boxInset(-1);
      const x = ox + (col + 0.5 + (l - r) / 2) * cw + ((w - 1) * cw - 4 * size) / 2;
      const y = oy + (row + 0.5) * ch + (3 * ch - 2 * size) / 2;
      drawPiece(this.ctx, this.pieceCells[s.hold], s.hold, x, y, size, this.app.skin, s.hold_used, this.sprites.sheet(this.app.skin, size, this.dpr));
    }
  }

  nextBox(col, row, w, next) {
    if (!next.length) return row;
    const h = next.length * 2 + 2;
    this.box(col, row, w, h, "NEXT", 1);
    const { cw, ch, ox, oy } = this.L;
    const size = ch * PIECE;
    const [l, r] = this.boxInset(1);
    const x = ox + (col + 0.5 + (l - r) / 2) * cw + ((w - 1) * cw - 4 * size) / 2;
    const sheet = this.sprites.sheet(this.app.skin, size, this.dpr);
    next.forEach((k, i) => {
      drawPiece(this.ctx, this.pieceCells[k], k, x, oy + (row + 1 + i * 2) * ch + (2 * ch - 2 * size) / 2, size, this.app.skin, false, sheet);
    });
    return row + h;
  }

  fieldAt(col) {
    const { cw, ch, ox, oy } = this.L;
    const h = this.H - this.above;
    // The opponent's column is not a whole one, so its board is set on a device pixel here.
    const x = Math.round((ox + (col + 1) * cw) * this.dpr) / this.dpr;
    return { col, row: this.above, w: this.W * 2 + 2, h, x, y: oy + this.above * ch, cell: ch };
  }

  stack(d) {
    const { field: f, view, title, color } = d;
    const { cw, ch } = this.L;
    const ctx = this.ctx;
    const w = this.W * f.cell;
    const h = f.h * f.cell;
    const pad = this.wellPad(f);
    // On a player's panel the well's top lines up with those of hold and next, and holds the rows a piece enters by. On
    // an upright phone the numbers and the name sit close under the board: there the well stops just short of them.
    const top = d.base !== undefined ? this.L.oy + (1.5 - BOX_LIFT) * ch : f.y - pad;
    if (light) this.well(f.x - pad, top, w + 2 * pad, f.y + h - top + (this.L.phone ? 2 : pad));
    const grid = this.grid.get(this.W, f.h, f.cell, this.dpr, C.field, C.dots, Math.max(1, Math.round(cw * 0.18)));
    ctx.drawImage(grid, f.x, f.y, w, h);
    const sheets = this.sheets(f);
    view.locked.forEach((c, i) => { if (c) this.cell(f, sheets, i, c); });
    if (this.L.phone) this.tag(f.x + w / 2, this.L.foot, String(title).toUpperCase(), color, C.ink, "center", 7.5 * this.L.k);
    else this.tag(f.x + w / 2, f.y + h + pad + ch * (light ? 0.5 : 0.62), String(title).toUpperCase(), color, C.ink, "center");
  }

  /** Hold and next on an upright phone, in pixels rather than columns. */
  phoneBoxes({ s, next }) {
    const { hold, next: queue, across, piece, k } = this.L;
    const { skin } = this.app;
    const sheet = this.sprites.sheet(skin, piece, this.dpr);
    const box = (rect, title) => this.titled(rect, title, 6.4 * k);
    const put = (kind, x, y, w, h, used) => drawPiece(this.ctx, this.pieceCells[kind], kind, x + (w - 4 * piece) / 2, y + (h - 2 * piece) / 2, piece, skin, used, sheet);
    const lip = 5 * k;
    if (s.can_hold) box(hold, "HOLD");
    if (s.hold > 0) put(s.hold, hold[0], hold[1] + lip, hold[2], hold[3] - lip, s.hold_used);
    if (!next.length) return;
    box(queue, "NEXT");
    const [x, y, w, h] = queue;
    const step = (across ? w : h - lip) / next.length;
    next.forEach((kind, i) => (across ? put(kind, x + i * step, y + lip, step, h - lip) : put(kind, x, y + lip + i * step, w, step)));
  }

  /** Blocks for above the field, which need see-through corners, and for inside it. */
  sheets(f) {
    return [null, C.field].map((matte) => this.sprites.sheet(this.app.skin, f.cell, this.dpr, matte));
  }

  cell(f, sheets, i, c) {
    sheets[i < this.above * this.W ? 0 : 1].draw(this.ctx, f.x + (i % this.W) * f.cell, f.y + (Math.floor(i / this.W) - this.above) * f.cell, c & 0x0f, c & GHOST_CELL ? GHOST : PLAIN);
  }

  /** The falling piece, its ghost, bombs and flashes, then the walls, which cover their edges. */
  pieces({ field: f, view, color }, now) {
    const { cw } = this.L;
    const ctx = this.ctx;
    const w = this.W * f.cell;
    const h = f.h * f.cell;
    const sheets = this.sheets(f);
    for (const i of view.live) {
      const c = view.board[i];
      if (c === BOMB) drawBomb(ctx, f.x + (i % this.W) * f.cell, f.y + (Math.floor(i / this.W) - this.above) * f.cell, f.cell, f.cell, now);
      else this.cell(f, sheets, i, c);
    }
    this.flash(f, view.flashes, now);
    // The light theme's well is its walls.
    if (light) return;
    ctx.fillStyle = "#4a4d55";
    ctx.fillRect(f.x - 2, f.y, 2, h + 2);
    ctx.fillRect(f.x + w, f.y, 2, h + 2);
    ctx.fillStyle = color;
    ctx.fillRect(f.x - 2, f.y + h, w + 4, 3);
    ctx.fillStyle = C.tick;
    ctx.fillRect(f.x - 2, f.y - 1, cw, 1);
    ctx.fillRect(f.x + w + 2 - cw, f.y - 1, cw, 1);
  }

  flash(f, flashes, now) {
    for (const [rows, at] of flashes) {
      const k = 1 - (now - at) / FLASH_MS;
      this.ctx.fillStyle = `rgba(255,255,255,${k * k})`;
      for (const r of rows) this.ctx.fillRect(f.x, f.y + (r - this.above) * f.cell, this.W * f.cell, f.cell);
    }
  }

  miniBoard(col, row, o, now) {
    const { cw, ch, ox, oy } = this.L;
    const f = { x: ox + (col + 1) * cw, y: oy + (row + 1) * ch, cell: cw, h: this.H - this.above };
    const w = this.W * cw;
    const h = f.h * cw;
    this.opponent(f, o, now, {
      area: [f.x - cw, f.y - ch, w + cw * 3, h + ch + cw], letters: this.W, unit: cw, nameY: f.y - ch * 0.45,
      ko: cw * 1.4, line: Math.max(2, cw * 0.35), meter: [f.x - cw * 0.6, cw * 0.4],
    });
  }

  /** An opponent on a touch screen, where `f` came from the layout. */
  smallBoard(f, o, now) {
    const { k } = this.L;
    const name = 14 * k;
    const room = f.room + (this.L.boards.length === 1 ? 4 * k : 0);
    // A long name is set smaller before it is cut short. A letter is 0.84 units wide and the tag's ends are 1.8.
    const letters = Math.max(3, Math.floor((room / (4.5 * k) - 1.8) / 0.84));
    const unit = Math.min(5.6 * k, room / (Math.min(letters, this.opponentLabel(o).length) * 0.84 + 1.8));
    this.fields[`o${o.id}`] = f;
    this.opponent(f, o, now, {
      area: [f.x - f.cell, f.y - name, Math.max(room, f.cell * (this.W + 1.5)), f.h * f.cell + name + 2], letters, unit,
      nameY: f.y - name * 0.52, ko: Math.min(unit * 1.8, f.cell * 2), line: Math.max(1.5, f.cell * 0.35), meter: [f.x - Math.max(3, f.cell * 0.6), Math.max(2, f.cell * 0.4)],
    });
  }

  opponentLabel(o) {
    const teamMark = o.team !== undefined && this.app.net.info?.mode?.kind === "teams" ? `T${o.team + 1} ` : "";
    return `${teamMark}${o.name}`;
  }

  opponent(f, o, now, { area, letters, unit, nameY, ko, line, meter }) {
    const ctx = this.ctx;
    const cw = f.cell;
    const st = this.opp[o.id];
    const key = `o${o.id}`;
    const w = this.W * cw;
    const h = f.h * cw;
    const dead = o.stats.state === "top_out" || o.alive === false;
    const label = this.opponentLabel(o).slice(0, letters).toUpperCase();
    const sheets = this.sheets(f);
    const from = (v) => Math.floor(v * this.dpr);
    const size = (v) => Math.ceil(v * this.dpr);
    this.keep(key, from(area[0]), from(area[1]), size(area[2]), size(area[3]), [cw, f.x, f.y, this.dpr, this.app.skin, st.locked, label, dead], () => {
      this.ground(area[0] - 2, area[1] - 2, area[2] + 4, area[3] + 4);
      const pad = Math.max(2, cw * 0.6);
      if (light) this.well(f.x - pad, f.y - pad, w + 2 * pad, h + 2 * pad, pad * 1.4);
      this.ctx.fillStyle = C.field;
      this.ctx.fillRect(f.x, f.y, w, h);
      st.locked.forEach((c, i) => { if (c && i >= this.above * this.W) this.cell(f, sheets, i, c); });
      if (!light) this.frame(f.x - 2, f.y - 2, w + 3, h + 3);
      this.tag(f.x - 2, nameY, label, dead ? C.bad : C.accent, C.ink, "left", unit);
    });
    for (const i of st.live) {
      const c = st.board[i];
      if (i < this.above * this.W || c & GHOST_CELL) continue;
      if (c === BOMB) drawBomb(ctx, f.x + (i % this.W) * cw, f.y + (Math.floor(i / this.W) - this.above) * cw, cw, cw, now);
      else this.cell(f, sheets, i, c);
    }
    this.flash(f, st.flashes, now);
    this.layer.board(key, st.fx);
    this.layer.place(key, f.x, f.y - this.above * cw, cw);
    st.danger = o.stats.danger;
    if (dead) {
      const L = this.L;
      if (L.boards) {
        ctx.fillStyle = "rgba(8, 9, 10, 0.65)";
        ctx.fillRect(f.x, f.y, w, h);
      }
      this.text((f.x + w / 2 - L.ox) / L.cw, (f.y + h / 2 - L.oy) / L.ch - 0.5, "K.O.", C.bad, { align: "center", bold: true, display: true, scale: ko / L.cw });
    } else if (st.danger) this.danger(f, now, true, null, line);
    if (o.stats.pending) {
      const bar = Math.min(o.stats.pending * cw, h);
      ctx.fillStyle = C.bad;
      ctx.fillRect(meter[0], f.y + h - bar, meter[1], bar);
    }
  }

  meter(pending, f, hold, now) {
    const { cw } = this.L;
    const ctx = this.ctx;
    const shown = now < hold.until ? Math.min(pending, hold.value) : pending;
    const x = f.x - 2 - cw * 0.4;
    const h = Math.min(shown * f.cell, f.h * f.cell);
    if (shown) {
      ctx.fillStyle = C.bad;
      ctx.fillRect(x, f.y + f.h * f.cell - h, cw * 0.32, h);
    }
    const since = now - hold.until;
    if (since >= 0 && since < LAND_MS) {
      const k = 1 - since / LAND_MS;
      ctx.fillStyle = `rgba(255,255,255,${0.85 * k})`;
      ctx.fillRect(x - cw * 0.2 * k, f.y + f.h * f.cell - h, cw * (0.32 + 0.4 * k), h);
    }
  }

  panelFrame(base) {
    const { cw, ch, ox, oy } = this.L;
    const x = ox + (base + 0.1) * cw;
    const y = oy + FRAME_TOP * ch;
    const w = (PANEL - 0.2) * cw;
    const h = FRAME_ROWS * ch;
    if (!light) return this.frame(x, y, w, h);
    // The light theme's bezel: paper, rounded, where the frame would be. Its wells for hold and next stand in its top
    // corners the same distance from its top as from its sides.
    const top = oy + (1.5 - BOX_LIFT) * ch - BEZEL_PAD * cw;
    this.ctx.beginPath();
    this.ctx.roundRect(x, top, w, y + h - top, cw * BEZEL_R);
    this.paper();
  }

  /** The highest row holding a locked block, ignoring the falling piece and its ghost. */
  stackTop(bytes) {
    for (let i = this.above * this.W; i < bytes.length; i++) {
      const c = bytes[i];
      if (c && !(c & 0xc0)) return Math.floor(i / this.W);
    }
    return this.H;
  }

  /** Notes the rows a callout keeps clear of: the highest one the clear touched, and the top of what it left. */
  placeCallout(c, board) {
    c.under = this.stackTop(board);
    c.row = Math.min(c.row ?? this.H, c.under);
  }

  boardCallout(f, c, now) {
    const age = now - c.at;
    if (!c.lines?.length || age >= CALLOUT_MS || age < 0) return;
    const ctx = this.ctx;
    const w = f.cell * this.W;
    const ease = (t) => 1 - (1 - t) ** 3;
    const pop = age < 120 ? 0.6 + 0.52 * ease(age / 120) : age < 180 ? 1.12 - 0.12 * ((age - 120) / 60) : 1;
    const out = Math.max(0, (age - 900) / (CALLOUT_MS - 900));
    const alpha = Math.min(1, age / 80) * (1 - out);
    const lines = [...c.lines.filter((l) => l[2]), ...c.lines.filter((l) => !l[2])];
    const sizes = lines.map((l, i) => f.cell * (l[2] || (i === 0 && !lines.some((x) => x[2])) ? 1.2 : 0.72));
    const offsets = [];
    let span = 0;
    sizes.forEach((size, i) => {
      if (i) span += (sizes[i - 1] + size) * 0.52;
      offsets.push(span);
    });
    const height = span + sizes[0] / 2 + sizes[sizes.length - 1] / 2;
    const fit = w * 0.88;
    let wide = 0;
    lines.forEach(([t], i) => {
      ctx.font = `700 ${sizes[i]}px ${DISPLAY}`;
      ctx.letterSpacing = `${Math.round(sizes[i] * 0.06)}px`;
      wide = Math.max(wide, Math.min(fit, ctx.measureText(t).width));
    });
    const rise = Math.abs(Math.sin(CALLOUT_TILT)) * wide * 1.12;
    // Sit on the side of the board away from the piece that cleared, starting at the far wall.
    const left = (c.col ?? this.W / 2) + 0.5 >= this.W / 2;
    const edge = f.cell * 0.5;
    const slide = age < 160 ? (left ? -0.25 : 0.25) * w * (1 - ease(age / 160)) : 0;
    const ax = left ? f.x + edge : f.x + w - edge;
    const at = (row) => f.y + (row - this.above) * f.cell;
    const row = c.row ?? 12;
    const highest = f.y + height + rise;
    // It sits over the stack, closer to it when the board's top is near. With no room there it goes just under the
    // surface: still by the clear, but over blocks that are buried rather than the ones being built on.
    const bottom = highest <= at(row - 0.3) ? Math.max(highest, at(row - 1.7)) : Math.min(at(this.H - 0.5), highest - f.y + at((c.under ?? row) + CALLOUT_UNDER));
    const lowest = left ? 0 : rise;
    const y0 = bottom - lowest - (height - sizes[0] / 2) - out * f.cell;
    ctx.save();
    ctx.translate(ax + slide, y0 + span / 2);
    ctx.rotate(CALLOUT_TILT);
    ctx.scale(pop, pop);
    ctx.globalAlpha = alpha;
    ctx.textAlign = left ? "left" : "right";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    lines.forEach(([t, color], i) => {
      const size = sizes[i];
      const y = offsets[i] - span / 2;
      ctx.font = `700 ${size}px ${DISPLAY}`;
      ctx.letterSpacing = `${Math.round(size * 0.06)}px`;
      ctx.lineWidth = Math.max(2, size * 0.16);
      ctx.strokeStyle = C.ink;
      ctx.strokeText(t, 0, y, fit);
      ctx.fillStyle = color;
      ctx.fillText(t, 0, y, fit);
    });
    ctx.restore();
  }


  cellAt(px, py) {
    const f = this.mine;
    if (!f) return null;
    const above = this.H - f.h;
    const x = Math.floor((px - f.x) / f.cell);
    const y = Math.floor((py - f.y) / f.cell) + above;
    return x >= 0 && x < this.W && y >= 0 && y < this.H ? { x, y } : null;
  }

  /** The middle of your board, across the screen. */
  middle() {
    return this.mine ? this.mine.x + (this.mine.cell * this.W) / 2 : innerWidth / 2;
  }

  /** Whether a point is on the hold box. */
  onHold(px, py) {
    const { L, mine } = this;
    if (!L || !mine || !this.stats.can_hold) return false;
    const [x, y, w, h] = L.phone ? L.hold : this.boxRect(0, 1, SIDE, 4);
    return px >= x - 6 && px <= x + w + 4 && py >= y - 10 && py <= y + h + 8;
  }

  finishY({ field: f, left }) {
    return Math.round(f.y + (f.h - left) * f.cell);
  }

  finishLine(d) {
    const f = d.field;
    const y = this.finishY(d);
    this.ctx.fillStyle = C.accent;
    for (let x = 0; x < f.cell * this.W; x += f.cell / 2) this.ctx.fillRect(f.x + x, y - 1, f.cell / 4, 2);
  }

  /** The pulsing outline of a board about to top out; it passes behind the box at `behind`. */
  danger(f, now, small = false, behind = null, line = this.L.cw * 0.35) {
    const ctx = this.ctx;
    const k = 0.5 + 0.5 * Math.sin(now / 110);
    const w = f.cell * this.W;
    const h = f.cell * f.h;
    ctx.fillStyle = `rgba(240,80,60,${0.06 + 0.08 * k})`;
    ctx.fillRect(f.x, f.y, w, h);
    ctx.strokeStyle = `rgba(240,80,60,${0.55 + 0.45 * k})`;
    ctx.lineWidth = small ? line : Math.max(2, line);
    ctx.save();
    if (behind) {
      ctx.beginPath();
      ctx.rect(0, 0, this.L.cssW, this.L.cssH);
      const [x, y, bw, bh] = behind.map(Math.round);
      ctx.rect(x, y, bw + 1, bh + 1);
      ctx.clip("evenodd");
    }
    ctx.strokeRect(f.x - ctx.lineWidth / 2, f.y - ctx.lineWidth / 2, w + ctx.lineWidth, h + ctx.lineWidth);
    ctx.restore();
    ctx.lineWidth = 1;
    if (!small) this.tag(f.x + w / 2, f.y + f.cell * 1.2, "DANGER", C.bad, C.ink, "center");
  }

  /** The input display: every key unlit when `lit` is null, else only the keys it says are lit. */
  overlay(col, row, lit) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    // In the light theme the keys are rounded, and as wide all together as the hold box over them.
    const [first, step, wide] = light ? [BEZEL_PAD + 0.1, 2.6, 2.4] : [0, 3, 2.6];
    OVERLAY.forEach((line, r) => {
      line.forEach(([action, glyph], i) => {
        if (lit && !lit(action)) return;
        const c = col + first + i * step;
        ctx.fillStyle = lit ? ACTION_COLORS[action] : C.key;
        if (light) {
          ctx.beginPath();
          ctx.roundRect(ox + c * cw, oy + (row + r) * ch + 1, cw * wide, ch - 2, cw * 0.5);
          ctx.fill();
        } else ctx.fillRect(ox + c * cw, oy + (row + r) * ch + 1, cw * wide, ch - 2);
        if (!lit && !light) {
          ctx.fillStyle = C.faint;
          ctx.fillRect(ox + c * cw, oy + (row + r + 1) * ch - 3, cw * wide, 2);
        }
        this.text(c + wide / 2, row + r, glyph, lit ? C.ink : C.dim, { bold: true, align: "center" });
      });
    });
  }

  portraitLine(s) {
    const prog = s.blitz ? `${s.score} pts` : s.goal > 0 ? `${s.progress}/${s.goal}` : `${s.lines}L`;
    const time = s.blitz ? fmtTime(s.goal * 1000 - s.time_ms) : fmtTime(s.time_ms);
    this.text(9 + 11, 24.4, `${prog}   ${time}   ${s.pps.toFixed(2)} pps`, C.text, { align: "center", bold: true });
  }

  /** The numbers on an upright phone, either side of the name under the board. */
  phoneLine(s) {
    const { cssW, k, foot, ox, oy, cw, ch } = this.L;
    const prog = s.blitz ? `${s.score} pts` : s.goal > 0 ? `${s.progress}/${s.goal}` : `${s.lines}L`;
    const time = fmtTime(s.blitz ? s.goal * 1000 - s.time_ms : s.time_ms);
    const row = (foot - oy) / ch - 0.5;
    const opts = { bold: true, scale: (11 * k * 0.6) / cw, fit: (cssW * 0.32) / cw };
    this.text((8 + this.insets.left - ox) / cw, row, `${prog} ${time}`, C.text, opts);
    this.text((cssW - 8 - this.insets.right - ox) / cw, row, `${s.pps.toFixed(2)} pps`, C.text, { ...opts, align: "right" });
  }

  myLines(s) {
    const lines = [];
    if (s.blitz) {
      lines.push(["SCORE", String(s.score), C.accent]);
      lines.push(["LEVEL", String(s.level), C.text]);
      lines.push(["LEFT", fmtTime(s.goal * 1000 - s.time_ms), C.text]);
      lines.push(["LINES", String(s.lines), C.text]);
    } else {
      if (s.goal > 0) lines.push([s.cheese ? "GARBAGE" : "LINES", `${s.progress}/${s.goal}`, C.text]);
      else lines.push(["LINES", String(s.lines), C.text]);
      lines.push(["TIME", fmtTime(s.time_ms), C.text]);
      lines.push([s.cheese ? "BLOCKS" : "PIECES", String(s.pieces), s.cheese ? C.accent : C.text]);
    }
    lines.push(["PPS", s.pps.toFixed(2), C.text]);
    lines.push(["APM", s.apm.toFixed(1), C.text]);
    if (!s.blitz) lines.push(["KPP", s.kpp.toFixed(2), C.text]);
    if (!this.app.gestures.playing) lines.push(["FINESSE", String(s.finesse), s.finesse ? C.bad : C.text]);
    return this.chains(lines, s);
  }

  oppLines(s, o) {
    const lines = [["LINES", String(s.lines ?? 0), C.text], ["ATTACK", String(s.attack ?? 0), C.text], ["PPS", (s.pps ?? 0).toFixed(2), C.text], ["APM", (s.apm ?? 0).toFixed(1), C.text]];
    if (o.bot && !s.replay && s.nodes !== undefined) {
      lines.push(["SEARCH", s.nodes >= 1e6 ? `${(s.nodes / 1e6).toFixed(1)}M` : `${Math.floor(s.nodes / 1000)}k`, C.text]);
      lines.push(["PACE", s.turn_based ? "turns" : `${s.bot_pps.toFixed(1)}/s`, C.text]);
    }
    return this.chains(lines, s);
  }

  chains(lines, s) {
    if (s.b2b >= 1) lines.push(["B2B", `×${s.b2b}`, C.accent]);
    if (s.combo >= 1) lines.push(["COMBO", String(s.combo), C.orange]);
    return lines;
  }

  statLabels(col, lines) {
    const r0 = Math.min(STATS_ROW, 24 - lines.length);
    lines.forEach(([k], i) => this.text(col + 1, r0 + i, k, C.dim, { display: true, scale: 0.7, fit: 4.6 }));
  }

  statValues(col, lines) {
    const r0 = Math.min(STATS_ROW, 24 - lines.length);
    lines.forEach(([, v, color], i) => this.accentText(col + SIDE - 1, r0 + i, v, color, { align: "right", bold: true, scale: 0.78, fit: SIDE - 6.8 }));
  }

  /** The PPS and APM scale every chart on screen shares, so players compare at a glance. */
  sharedPeaks(histories) {
    const peak = (idx, floor) => {
      let max = floor;
      for (const h of histories) for (let i = idx; i < h.length; i += 3) if (h[i] > max) max = h[i];
      return max * 1.1;
    };
    return [0, peak(1, 1), peak(2, 10)];
  }

  graphs(col, row, w, hist, color, peaks) {
    const cur = (idx) => (hist.length >= 3 ? hist[hist.length - 3 + idx] : 0);
    this.text(col, row, `PPS ${cur(1).toFixed(2)}`, C.dim, { display: true, scale: 0.85 });
    this.chart(col, row + 0.95, w, 1.3, hist, 1, peaks[1], color);
    this.text(col, row + 2.75, `APM ${cur(2).toFixed(0)}`, C.dim, { display: true, scale: 0.85 });
    this.chart(col, row + 3.7, w, 1.3, hist, 2, peaks[2], color);
  }

  chart(col, row, w, h, hist, idx, max, color) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const x0 = Math.round(ox + col * cw);
    const y0 = Math.round(oy + row * ch);
    const W = Math.round((w - 0.5) * cw);
    const H = Math.round(h * ch);
    ctx.fillStyle = C.faint;
    for (let k = 0; k <= 2; k++) ctx.fillRect(x0, Math.round(y0 + (H * k) / 2), W, 1);
    const n = hist.length / 3;
    if (n < 2) return;
    const pts = [];
    for (let px = 0; px <= W; px++) {
      const lo = Math.max(0, Math.floor(((px - 0.5) / W) * (n - 1)));
      const hi = Math.min(n - 1, Math.max(lo, Math.round(((px + 0.5) / W) * (n - 1))));
      let v;
      if (hi - lo > 1) {
        let sum = 0;
        for (let j = lo; j <= hi; j++) sum += hist[j * 3 + idx];
        v = sum / (hi - lo + 1);
      } else {
        const f = (px / W) * (n - 1);
        const i = Math.min(n - 2, Math.floor(f));
        v = hist[i * 3 + idx] + (hist[(i + 1) * 3 + idx] - hist[i * 3 + idx]) * (f - i);
      }
      pts.push([x0 + px, y0 + H - (v / max) * H]);
    }
    ctx.globalAlpha = 0.22;
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(x0, y0 + H);
    for (const [x, y] of pts) ctx.lineTo(x, y);
    ctx.lineTo(x0 + W, y0 + H);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    pts.forEach(([x, y], k) => (k ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
    ctx.stroke();
    ctx.lineWidth = 1;
    const [lx, ly] = pts[pts.length - 1];
    ctx.fillStyle = color;
    ctx.fillRect(Math.round(lx) - 2, Math.round(ly) - 2, 4, 4);
  }

  /** Writes `s` across the middle of board `f`, where text is in the board's own colours. */
  center(f, row, s, color, scale = 1, mono = false) {
    if (color === C.text) color = C.wellText;
    else if (color === C.dim) color = C.wellDim;
    this.text(f.col + f.w / 2, f.row + row, s, color, { align: "center", bold: true, scale, display: !mono, fit: (f.cell * this.W) / this.L.cw - 1 });
  }

  banner(f, row, label, bg, fg) {
    if (bg === C.accent) fg = C.onAccent;
    const { cw, ch, oy } = this.L;
    const ctx = this.ctx;
    const y = oy + (f.row + row) * ch;
    ctx.fillStyle = bg;
    ctx.fillRect(f.x, y - ch * 0.9, f.cell * this.W, ch * 1.8);
    ctx.fillStyle = fg;
    ctx.globalAlpha = 0.25;
    for (let x = f.x; x < f.x + f.cell * this.W; x += cw * 1.2) ctx.fillRect(x, y + ch * 0.9 - 3, cw * 0.6, 3);
    ctx.globalAlpha = 1;
    const size = (cw / 0.6) * 1.9 * 1.12;
    ctx.font = `700 ${size}px ${DISPLAY}`;
    ctx.letterSpacing = `${Math.round(size * 0.07)}px`;
    ctx.fillStyle = fg;
    inkCentered(ctx, label, f.x + (f.cell * this.W) / 2, y);
  }

  overlays(f, s, now, bot) {
    const mid = Math.floor(f.h / 2);
    const retry = this.app.touchOn ? "tap to retry" : this.app.lastReplay ? "R retry · W watch replay" : "R to retry";
    const net = this.app.net?.room;
    // While the versus intro is up it shows the count itself.
    if (s.state === "countdown") {
      if (!this.vsShown) drawCount(this.ctx, { x: f.x + (f.cell * this.W) / 2, y: f.y + (f.cell * f.h) / 2, r: f.cell * 2.9, count: s.countdown, C, light });
    } else if (s.state === "playing" && now - this.goAt < 500) this.banner(f, mid, "GO", C.accent, C.ink);
    else if (bot) {
      if (s.state === "top_out") this.banner(f, mid, "K.O.", C.bad, C.ink);
    } else if (s.state === "finished") {
      if (this.opps.length) this.banner(f, mid - 1, "YOU WIN", C.accent, C.ink);
      else if (s.blitz) {
        this.banner(f, mid - 2, "TIME UP", C.accent, C.ink);
        this.center(f, mid, `${s.score}`, C.text, 1.6, true);
        this.center(f, mid + 1.5, `LEVEL ${s.level} · ${s.lines} LINES`, C.dim);
      } else {
        this.banner(f, mid - 2, "CLEAR", C.good, C.ink);
        this.center(f, mid, fmtTime(s.time_ms), C.text, 1.4, true);
        if (s.cheese) this.center(f, mid + 1.5, `${s.pieces} BLOCKS`, C.accent);
      }
      this.next(f, mid + 3, net ? "waiting for the next round" : retry);
    } else if (s.state === "top_out") {
      this.banner(f, mid - 1, this.opps.length ? "K.O." : "TOP OUT", C.bad, C.ink);
      this.next(f, mid + 1, net ? "waiting for the next round" : retry);
    }
  }

  /** What happens after a round. On a touch screen it is the only thing that says so, and has to be read over the stack. */
  next(f, row, text) {
    if (this.app.touchOn) this.tag(f.x + (this.W * f.cell) / 2, f.y + (row + 0.5) * f.cell, text.toUpperCase(), C.wellText, C.ink, "center", Math.max(7, f.cell * 0.34));
    else this.center(f, row, text, C.dim);
  }

  /** Puts a replay's buttons (ui/stage.jsx) in the room the layout left them, off the boards. */
  placeControls({ controls, stacked }) {
    const key = `${controls}/${stacked}`;
    if (this.controlsLaid === key) return;
    this.controlsLaid = key;
    const [left, width, bottom] = controls;
    const stage = this.canvas.parentElement;
    stage.style.setProperty("--replay-left", `${left}px`);
    stage.style.setProperty("--replay-width", `${width}px`);
    stage.style.setProperty("--replay-bottom", `${bottom}px`);
    stage.classList.toggle("replay-stacked", !!stacked);
  }

  replayBar(info) {
    const { cols, cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const state = info.paused ? "PAUSED" : info.finished ? "END" : "REPLAY";
    const y = -REPLAY_ROWS + 0.4;
    const tagW = this.tag(ox + cw, oy + y * ch + ch / 2, state, C.accent, C.ink);
    const times = `${fmtTime(info.position_ms)} / ${fmtTime(info.duration_ms)}`;
    const left = ox + cw * 2 + tagW;
    this.text((left - ox) / cw, y, times, C.text, { bold: true });
    const barX = left + (times.length + 2) * cw;
    const barR = ox + (cols - 1) * cw;
    const barY = oy + y * ch + ch * 0.4;
    ctx.fillStyle = C.panel;
    ctx.fillRect(barX, barY, Math.max(0, barR - barX), ch * 0.2);
    ctx.fillStyle = C.accent;
    ctx.fillRect(barX, barY, Math.max(0, barR - barX) * Math.min(1, info.position_ms / Math.max(1, info.duration_ms)), ch * 0.2);
  }

  phoneReplayBar(info) {
    const { bar: [x, y, w], k, ox, oy, cw, ch } = this.L;
    const ctx = this.ctx;
    const line = (px, py, size) => [(px - ox) / cw, (py - oy) / ch - 0.5, (size * 0.6) / cw];
    const state = info.paused ? "PAUSED" : info.finished ? "END" : "REPLAY";
    const tagW = this.tag(x, y + 8 * k, state, C.accent, C.ink, "left", 6.4 * k);
    const [tc, tr, scale] = line(x + tagW + 8 * k, y + 8 * k, 10.5 * k);
    this.text(tc, tr, `${fmtTime(info.position_ms)} / ${fmtTime(info.duration_ms)}`, C.text, { bold: true, scale });
    ctx.fillStyle = C.panel;
    ctx.fillRect(x, y + 18 * k, w, 4 * k);
    ctx.fillStyle = C.accent;
    ctx.fillRect(x, y + 18 * k, w * Math.min(1, info.position_ms / Math.max(1, info.duration_ms)), 4 * k);
  }
}

function sameBytes(a, b) {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

function noBoard() {
  return { board: new Uint8Array(), locked: new Uint8Array(), live: [] };
}

/** Takes a new board, split into locked blocks and live cells. True if anything changed; `locked` stays the same array until one of its blocks does. */
function setBoard(view, bytes) {
  if (sameBytes(bytes, view.board)) return false;
  view.board = bytes;
  view.live = [];
  const locked = bytes.slice();
  for (let i = 0; i < locked.length; i++) {
    if (!(locked[i] & LIVE)) continue;
    view.live.push(i);
    locked[i] = 0;
  }
  if (!sameBytes(locked, view.locked)) view.locked = locked;
  return true;
}
