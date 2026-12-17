import { FxLayer, fxCapacity, reducedMotion, rgba } from "./fx.js";
import { BOMB, BlockSprites, GHOST, GridCache, PLAIN, drawBomb, drawPiece } from "./blocks.js";
import { Layers } from "./layers.js";

const C = {
  bg: "#0d0e10", panel: "#17181b", line: "#33363d", tick: "#8a8d95", text: "#ecebe6", dim: "#80838b", faint: "#2c2f35",
  accent: "#ffe100", ink: "#121316", good: "#4fd27a", bad: "#f0503c", orange: "#ff9f3a", purple: "#c06ae6", cyan: "#3fd0e0",
  field: "#08090a",
};
const DISPLAY = '"Barlow Condensed", "Arial Narrow", sans-serif';
const MONO = '"JetBrains Mono", monospace';
const FLASH_MS = 150;
const LAND_MS = 180;
const CALLOUT_MS = 1300;
const CALLOUT_TILT = (-8 * Math.PI) / 180;
const IDLE_REDRAW_MS = 100;
const SIDE = 12;
const BOARD_COL = SIDE - 1;
const NEXT_COL = BOARD_COL + 20.75;
const PANEL = NEXT_COL + SIDE;
const GAP = 0;
const HEAD = 4;
const PIECE = 0.8;
const STATS_ROW = 15;
const REPLAY_ROWS = 2;
const GHOST_CELL = 0x40;
// Cells that move or animate: the falling piece, its ghost and bombs.
const LIVE = 0x80 | GHOST_CELL | BOMB;
const OVERLAY = [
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
    this.fx = this.newFx();
    this.layer = new FxLayer(app.memory, canvas);
    this.palette = null;
    this.tuned = [];
    this.callout = { lines: [], at: -1e9 };
    this.meterHold = { value: 0, until: -1e9 };
    this.fields = {};
    this.finesseAt = -1e9;
    this.goAt = -1e9;
    Object.assign(this, noBoard());
    this.stats = {};
    this.history = new Float32Array();
    this.oppHistory = new Float32Array();
    this.opp = {};
    this.opps = [];
    this.oppCount = 0;
    this.touchRects = [];
    this.W = app.wasm.board_width();
    this.H = app.wasm.board_height();
    this.above = app.wasm.shown_above();
    this.pieceCells = [null];
    for (let k = 1; k <= 7; k++) this.pieceCells.push(app.wasm.piece_cells(k));
    new ResizeObserver(() => { this.resize(); }).observe(canvas);
    // Kept drawings go stale when a font arrives late or the browser drops canvas memory.
    document.fonts.addEventListener("loadingdone", () => this.redraw());
    canvas.addEventListener("contextrestored", () => this.redraw());
  }

  redraw() {
    this.layers.clear();
    this.sprites = new BlockSprites();
    this.grid = new GridCache();
    this.dirty = true;
  }

  resize() {
    const r = this.canvas.getBoundingClientRect();
    // Hidden behind a menu: keep the canvases for the next game.
    if (r.width && r.height) this.fit(r);
  }

  fit(r) {
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(r.width * dpr);
    const h = Math.round(r.height * dpr);
    this.dirty = true;
    if (this.canvas.width === w && this.canvas.height === h && this.dpr === dpr) return;
    this.canvas.width = w;
    this.canvas.height = h;
    this.dpr = dpr;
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
    let color = C.text;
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
    const feed = app.feed;
    const opps = feed.opponents();
    const heard = new Set();
    this.syncFx();
    for (const ev of feed.events(this.fx, now)) {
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
        case "started": this.callout = { lines: [], at: -1e9 }; this.goAt = now; break;
        case "finished": case "top_out": app.roundOver(); break;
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
      if (st.callout.at === now) st.callout.row = Math.min(st.callout.row ?? this.H, this.stackTop(st.board));
      st.flashes = st.flashes.filter((f) => now - f[1] < FLASH_MS);
    }
    for (const id of Object.keys(this.opp)) {
      if (seen.has(isNaN(id) ? id : Number(id))) continue;
      this.layer.forget(`o${id}`);
      this.layers.forget(`o${id}`);
      delete this.fields[`o${id}`];
      this.opp[id].fx.free();
      delete this.opp[id];
    }
    if (opps.length !== this.oppCount) { this.oppCount = opps.length; this.dirty = true; }
    this.opps = opps;
    if (setBoard(this, feed.board())) this.dirty = true;
    if (this.callout.at === now) this.callout.row = Math.min(this.callout.row ?? this.H, this.stackTop(this.board));
    this.flashes = this.flashes.filter((f) => now - f[1] < FLASH_MS);
    const due = now - this.drawnAt >= IDLE_REDRAW_MS;
    if (this.dirty || due || this.stats.state === "countdown" || !this.stats.state || feed.inReplay()) this.stats = feed.stats();
    app.syncFinish();
    app.syncBrush();
    app.syncVod();
    if (this.stats.danger && !this.wasDanger && !feed.inReplay()) app.audio.play("danger");
    this.wasDanger = this.stats.danger;
    const animating = this.flashes.length || opps.some((o) => this.opp[o.id].flashes.length || now - this.opp[o.id].callout.at < CALLOUT_MS)
      || now - this.callout.at < CALLOUT_MS || now - this.goAt < 600 || now - this.finesseAt < CALLOUT_MS
      || this.stats.state === "countdown" || feed.inReplay() || app.touchHeld() || this.stats.danger
      || this.fx.shaking(now) || opps.some((o) => this.opp[o.id].fx.shaking(now) || this.opp[o.id].danger)
      || now < this.meterHold.until + LAND_MS || opps.some((o) => now < this.opp[o.id].meterHold.until + LAND_MS);
    if (this.dirty || animating || due) {
      this.history = feed.history();
      this.oppHistory = opps.length === 1 ? opps[0].history() : new Float32Array();
      this.peaks = this.sharedPeaks([this.history, this.oppHistory]);
      this.render(now);
      this.dirty = false;
      this.drawnAt = now;
    }
    this.layer.frame(now);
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
    const meterX = to.x - 2 - this.L.cw * 0.24;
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
    const portrait = cssH > cssW * 1.1 && n === 0;
    const touch = this.app.touchOn;
    const reserve = touch ? (portrait ? 0.3 : 0) : 0;
    const sideL = touch && !portrait ? 0.17 : 0;
    const usableW = cssW * (1 - 2 * sideL);
    const usableH = cssH * (1 - reserve);
    const gridCols = n >= 2 ? Math.ceil(n / 2) : 0;
    const cols = n === 1 ? 2 * PANEL + GAP : n >= 2 ? PANEL + 2 + gridCols * 13 : portrait ? 40 : PANEL;
    const top = this.app.feed.inReplay() ? REPLAY_ROWS : 0;
    const rows = (portrait ? 27 : 25) + top + HEAD;
    let cw = Math.floor(Math.min(usableW / cols, usableH / (rows * 2)) * this.dpr) / this.dpr;
    cw = Math.max(3, cw);
    const ch = cw * 2;
    const ox = cssW * sideL + Math.floor((usableW - cols * cw) / 2);
    const oy = Math.floor((usableH - rows * ch) / 2) + (top + HEAD) * ch;
    return { cssW, cssH, cw, ch, ox, oy, cols, rows, portrait, touchTop: cssH * (1 - reserve) };
  }

  text(col, row, s, color, opts = {}) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    if (opts.bg) {
      ctx.fillStyle = opts.bg;
      ctx.fillRect(ox + col * cw, oy + row * ch, s.length * cw, ch);
    }
    ctx.fillStyle = color;
    const size = (cw / 0.6) * (opts.scale || 1);
    ctx.font = opts.display ? `${opts.bold ? 700 : 600} ${size * 1.12}px ${DISPLAY}` : `${opts.bold ? 700 : 500} ${size}px ${MONO}`;
    ctx.letterSpacing = opts.display ? `${Math.round(size * 0.08)}px` : "0px";
    ctx.textBaseline = "middle";
    ctx.textAlign = opts.align || "left";
    ctx.fillText(s, ox + col * cw, oy + row * ch + ch / 2, opts.fit ? opts.fit * cw : undefined);
  }

  tag(x, y, label, bg, fg, align = "left") {
    const ctx = this.ctx;
    const { cw, ch } = this.L;
    const size = (cw / 0.6) * 0.95;
    ctx.font = `700 ${size}px ${DISPLAY}`;
    ctx.letterSpacing = `${Math.round(size * 0.12)}px`;
    const w = ctx.measureText(label).width + cw * 1.6;
    const h = ch * 0.78;
    const left = align === "center" ? x - w / 2 : x;
    ctx.fillStyle = bg;
    ctx.beginPath();
    ctx.moveTo(left, y - h / 2);
    ctx.lineTo(left + w, y - h / 2);
    ctx.lineTo(left + w - h * 0.35, y + h / 2);
    ctx.lineTo(left, y + h / 2);
    ctx.fill();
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

  box(col, row, w, h, title) {
    const rect = this.boxRect(col, row, w, h);
    this.ctx.fillStyle = C.panel;
    this.ctx.fillRect(...rect);
    this.frame(...rect);
    this.tag(rect[0] - 1, rect[1], title, C.text, C.ink);
  }

  render(now) {
    const L = (this.L = this.layout());
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    const s = this.stats;
    if (!s.state) {
      ctx.fillStyle = C.bg;
      ctx.fillRect(0, 0, L.cssW, L.cssH);
      return;
    }
    const replay = this.app.feed.inReplay();
    const sides = this.sides(s);
    const hud = !L.portrait && (replay || !this.opps.length) && this.app.settings.input_hud;
    for (const d of sides) d.shift = [Math.round(d.fx.shake_x(now) * L.ch), Math.round(d.fx.shake_y(now) * L.ch)];
    const back = () => this.back(sides, hud);
    if (sides.some((d) => d.shift[0] || d.shift[1])) back();
    else this.keep("back", 0, 0, this.canvas.width, this.canvas.height, [L.cw, L.ox, L.oy, L.portrait, this.dpr, hud, this.app.skin, ...sides.flatMap((d) => d.inputs)], back);
    for (const d of sides) this.side(d, now);
    if (!L.portrait && now - this.finesseAt < CALLOUT_MS) this.text(SIDE / 2, 11, "FINESSE", C.bad, { align: "center", bold: true, display: true });
    if (hud) this.overlay(0, 12, (action) => (replay ? s.inputs.includes(action) : this.app.input.lit(action, now)));
    if (L.portrait) this.portraitLine(s);
    for (const d of sides) this.overlays(d.field, d.s, now, !!d.o);
    if (this.opps.length >= 2) this.opps.forEach((o, i) => this.miniBoard(PANEL + 2 + Math.floor(i / 2) * 13, (i % 2) * 12 + 0.5, o, now));
    if (replay) this.replayBar(this.app.feed.replayInfo());
    if (this.app.touchOn) this.renderTouch(L);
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
    const sides = [this.L.portrait
      ? { ...me, hold: [1, 9], col: 9, queue: [30.25, 9], next: s.next.slice(0, 4) }
      : { ...me, ...wide(0), lines: this.myLines(s) }];
    if (this.opps.length === 1) {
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
      d.inputs = [d.view.locked, d.title, d.s.hold, d.s.hold_used, d.next.join(), d.left];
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
    this.ctx.fillStyle = C.bg;
    this.ctx.fillRect(0, 0, this.L.cssW, this.L.cssH);
    for (const d of sides) {
      const queue = () => this.nextBox(d.queue[0], 1, d.queue[1], d.next);
      this.shaken(d, () => {
        if (d.base !== undefined) this.panelFrame(d.base);
        this.holdBox(d.hold[0], 1, d.hold[1], d.s);
        if (this.L.portrait) queue();
        this.stack(d);
        if (d.left) this.tag(d.field.x + d.field.cell * this.W + this.L.cw * 0.6, this.finishY(d), `${d.left}`, C.accent, C.ink);
        if (!this.L.portrait) queue();
      });
      if (!d.lines) continue;
      this.graphs(d.queue[0] + 1, d.next.length * 2 + 5, SIDE - 1.5, d.history, d.color, this.peaks);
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
      else if (s.danger && s.state === "playing") this.danger(field, now, false, this.boxRect(d.queue[0], 1, d.queue[1], d.next.length * 2 + 2));
      this.meter(s.pending, field, view.meterHold, now);
      this.boardCallout(field, view.callout, now);
    });
    this.layer.board(d.key, fx);
    this.layer.place(d.key, field.x, field.y - this.above * field.cell, field.cell);
    if (d.lines) this.statValues(d.base, d.lines);
  }

  holdBox(col, row, w, s) {
    this.box(col, row, w, 4, "HOLD");
    if (s.hold > 0) {
      const { cw, ch, ox, oy } = this.L;
      const size = ch * PIECE;
      const x = ox + (col + 0.5) * cw + ((w - 1) * cw - 4 * size) / 2;
      const y = oy + (row + 0.5) * ch + (3 * ch - 2 * size) / 2;
      drawPiece(this.ctx, this.pieceCells[s.hold], s.hold, x, y, size, this.app.skin, s.hold_used, this.sprites.sheet(this.app.skin, size, this.dpr));
    }
  }

  nextBox(col, row, w, next) {
    const h = next.length * 2 + 2;
    this.box(col, row, w, h, "NEXT");
    const { cw, ch, ox, oy } = this.L;
    const size = ch * PIECE;
    const x = ox + (col + 0.5) * cw + ((w - 1) * cw - 4 * size) / 2;
    const sheet = this.sprites.sheet(this.app.skin, size, this.dpr);
    next.forEach((k, i) => {
      drawPiece(this.ctx, this.pieceCells[k], k, x, oy + (row + 1 + i * 2) * ch + (2 * ch - 2 * size) / 2, size, this.app.skin, false, sheet);
    });
    return row + h;
  }

  fieldAt(col) {
    const { cw, ch, ox, oy } = this.L;
    const h = this.H - this.above;
    return { col, row: this.above, w: this.W * 2 + 2, h, x: ox + (col + 1) * cw, y: oy + this.above * ch, cell: ch };
  }

  stack({ field: f, view, title, color }) {
    const { cw, ch } = this.L;
    const ctx = this.ctx;
    const w = this.W * f.cell;
    const h = f.h * f.cell;
    const grid = this.grid.get(this.W, f.h, f.cell, this.dpr, C.field, C.faint, Math.max(1, Math.round(cw * 0.18)));
    ctx.drawImage(grid, f.x, f.y, w, h);
    const sheets = this.sheets(f);
    view.locked.forEach((c, i) => { if (c) this.cell(f, sheets, i, c); });
    this.tag(f.x + w / 2, f.y + h + ch * 0.62, String(title).toUpperCase(), color, C.ink, "center");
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
    const ctx = this.ctx;
    const st = this.opp[o.id];
    const key = `o${o.id}`;
    const w = this.W * cw;
    const h = (this.H - this.above) * cw;
    const f = { x: ox + (col + 1) * cw, y: oy + (row + 1) * ch, cell: cw, h: this.H - this.above };
    const dead = o.stats.state === "top_out" || o.alive === false;
    const teamMark = o.team !== undefined && this.app.net.info?.mode?.kind === "teams" ? `T${o.team + 1} ` : "";
    const label = `${teamMark}${o.name}`.slice(0, this.W).toUpperCase();
    const sheets = this.sheets(f);
    const from = (v) => Math.floor(v * this.dpr);
    const size = (v) => Math.ceil(v * this.dpr);
    this.keep(key, from(f.x - cw), from(f.y - ch), size(w + cw * 3), size(h + ch + cw), [cw, f.x, f.y, this.dpr, this.app.skin, st.locked, label, dead], () => {
      this.ctx.fillStyle = C.bg;
      this.ctx.fillRect(f.x - cw * 2, f.y - ch * 2, w + cw * 6, h + ch * 4);
      this.ctx.fillStyle = C.field;
      this.ctx.fillRect(f.x, f.y, w, h);
      st.locked.forEach((c, i) => { if (c && i >= this.above * this.W) this.cell(f, sheets, i, c); });
      this.frame(f.x - 2, f.y - 2, w + 3, h + 3);
      this.tag(f.x - 2, f.y - ch * 0.45, label, dead ? C.bad : C.accent, C.ink);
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
    if (dead) this.text(col + 1 + this.W / 2, row + h / ch / 2 + 0.5, "K.O.", C.bad, { align: "center", bold: true, display: true, scale: 1.4 });
    else if (st.danger) this.danger(f, now, true);
    if (o.stats.pending) {
      const bar = Math.min(o.stats.pending * cw, h);
      ctx.fillStyle = C.bad;
      ctx.fillRect(f.x - cw * 0.6, f.y + h - bar, cw * 0.4, bar);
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
    const y = oy + 1.1 * ch;
    this.frame(x, y, (PANEL - 0.2) * cw, (this.H + 0.3) * ch);
  }

  /** The highest row holding a locked block, ignoring the falling piece and its ghost. */
  stackTop(bytes) {
    for (let i = this.above * this.W; i < bytes.length; i++) {
      const c = bytes[i];
      if (c && !(c & 0xc0)) return Math.floor(i / this.W);
    }
    return this.H;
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
    const line = f.y + ((c.row ?? 12) - this.above) * f.cell - f.cell * 1.7;
    const extent = height + rise;
    let bottom = line;
    if (line - extent < f.y) bottom = f.y - this.above * f.cell - f.cell * 0.1;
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
  danger(f, now, small = false, behind = null) {
    const ctx = this.ctx;
    const k = 0.5 + 0.5 * Math.sin(now / 110);
    const w = f.cell * this.W;
    const h = f.cell * f.h;
    ctx.fillStyle = `rgba(240,80,60,${0.06 + 0.08 * k})`;
    ctx.fillRect(f.x, f.y, w, h);
    ctx.strokeStyle = `rgba(240,80,60,${0.55 + 0.45 * k})`;
    ctx.lineWidth = Math.max(2, this.L.cw * 0.35);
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
    OVERLAY.forEach((line, r) => {
      line.forEach(([action, glyph], i) => {
        if (lit && !lit(action)) return;
        const c = col + i * 3;
        ctx.fillStyle = lit ? ACTION_COLORS[action] : C.panel;
        ctx.fillRect(ox + c * cw, oy + (row + r) * ch + 1, cw * 2.6, ch - 2);
        if (!lit) {
          ctx.fillStyle = C.faint;
          ctx.fillRect(ox + c * cw, oy + (row + r + 1) * ch - 3, cw * 2.6, 2);
        }
        this.text(c + 1.3, row + r, glyph, lit ? C.bg : C.dim, { bold: true, align: "center" });
      });
    });
  }

  portraitLine(s) {
    const prog = s.blitz ? `${s.score} pts` : s.goal > 0 ? `${s.progress}/${s.goal}` : `${s.lines}L`;
    const time = s.blitz ? fmtTime(s.goal * 1000 - s.time_ms) : fmtTime(s.time_ms);
    this.text(9 + 11, 24.4, `${prog}   ${time}   ${s.pps.toFixed(2)} pps`, C.text, { align: "center", bold: true });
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
    lines.push(["FINESSE", String(s.finesse), s.finesse ? C.bad : C.text]);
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
    lines.forEach(([, v, color], i) => this.text(col + SIDE - 1, r0 + i, v, color, { align: "right", bold: true, scale: 0.78, fit: SIDE - 6.8 }));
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
    this.chart(col, row + 0.55, w, 1.7, hist, 1, peaks[1], color);
    this.text(col, row + 2.75, `APM ${cur(2).toFixed(0)}`, C.dim, { display: true, scale: 0.85 });
    this.chart(col, row + 3.3, w, 1.7, hist, 2, peaks[2], color);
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

  center(f, row, s, color, scale = 1, mono = false) {
    this.text(f.col + f.w / 2, f.row + row, s, color, { align: "center", bold: true, scale, display: !mono, fit: (f.cell * this.W) / this.L.cw - 1 });
  }

  banner(f, row, label, bg, fg) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const y = oy + (f.row + row) * ch;
    ctx.fillStyle = bg;
    ctx.fillRect(f.x, y - ch * 0.9, f.cell * this.W, ch * 1.8);
    ctx.fillStyle = C.ink;
    ctx.globalAlpha = 0.25;
    for (let x = f.x; x < f.x + f.cell * this.W; x += cw * 1.2) ctx.fillRect(x, y + ch * 0.9 - 3, cw * 0.6, 3);
    ctx.globalAlpha = 1;
    this.text(f.col + f.w / 2, f.row + row - 0.5, label, fg, { align: "center", bold: true, display: true, scale: 1.9 });
  }

  overlays(f, s, now, bot) {
    const mid = Math.floor(f.h / 2);
    const retry = this.app.touchOn ? "tap to retry" : this.app.lastReplay ? "R retry · W watch replay" : "R to retry";
    const net = this.app.net?.room;
    if (!bot && this.app.paused() && (s.state === "playing" || s.state === "countdown")) {
      this.banner(f, mid, "PAUSED", C.accent, C.ink);
      if (this.app.drawerOpen) this.center(f, mid + 2, `${[this.app.settingsKey(), "Esc"].filter(Boolean).join(" or ")} to close settings`, C.dim, 0.9);
    } else if (s.state === "countdown") this.center(f, mid - 1, String(s.countdown), C.text, 5);
    else if (s.state === "playing" && now - this.goAt < 500) this.banner(f, mid, "GO", C.accent, C.ink);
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
      this.center(f, mid + 3, net ? "waiting for the next round" : retry, C.dim);
    } else if (s.state === "top_out") {
      this.banner(f, mid - 1, this.opps.length ? "K.O." : "TOP OUT", C.bad, C.ink);
      this.center(f, mid + 1, net ? "waiting for the next round" : retry, C.dim);
    }
  }

  replayBar(info) {
    const { cols, cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const state = info.paused ? "PAUSED" : info.finished ? "END" : "REPLAY";
    const y = -REPLAY_ROWS + 0.4;
    const tagW = this.tag(ox + cw, oy + y * ch + ch / 2, state, C.accent, C.ink);
    const times = `${fmtTime(info.position_ms)} / ${fmtTime(info.duration_ms)}`;
    const speed = `${info.speed}×`;
    const left = ox + cw * 2 + tagW;
    this.text((left - ox) / cw, y, times, C.text, { bold: true });
    const barX = left + (times.length + 2) * cw;
    const barR = ox + (cols - speed.length - 2) * cw;
    const barY = oy + y * ch + ch * 0.4;
    ctx.fillStyle = C.panel;
    ctx.fillRect(barX, barY, Math.max(0, barR - barX), ch * 0.2);
    ctx.fillStyle = C.accent;
    ctx.fillRect(barX, barY, Math.max(0, barR - barX) * Math.min(1, info.position_ms / Math.max(1, info.duration_ms)), ch * 0.2);
    this.text(cols - 1, y, speed, C.accent, { bold: true, align: "right" });
    const keys = this.app.touchOn ? "← → seek · ↓ pause · ↻ ↺ speed" : "Space pause · ← → 5 s · ↑ ↓ speed · R restart · Z practice · Esc exit";
    this.text(cols / 2, y + 0.9, keys, C.dim, { align: "center", scale: 0.8 });
  }

  renderTouch(L) {
    this.app.layoutTouch(L);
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
