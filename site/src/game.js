import { BOMB, drawBlock, drawBomb, drawPiece } from "./blocks.js";

const C = {
  bg: "#0d0e10", panel: "#17181b", line: "#33363d", tick: "#8a8d95", text: "#ecebe6", dim: "#80838b", faint: "#2c2f35",
  accent: "#ffe100", ink: "#121316", good: "#4fd27a", bad: "#f0503c", orange: "#ff9f3a", purple: "#c06ae6", cyan: "#3fd0e0",
  field: "#08090a",
};
const DISPLAY = '"Barlow Condensed", "Arial Narrow", sans-serif';
const MONO = '"JetBrains Mono", monospace';
const FLASH_MS = 150;
const CALLOUT_MS = 1600;
const IDLE_REDRAW_MS = 100;
const SPARK = "▁▂▃▄▅▆▇█";
const SIDE = 12;
const BOARD_COL = SIDE + 1;
const NEXT_COL = BOARD_COL + 23;
const PANEL = NEXT_COL + SIDE;
const GAP = 3;
const PIECE = 0.8;
const STATS_ROW = 15;
const REPLAY_ROWS = 2;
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

function spark(hist, idx, width, top) {
  if (hist.length < 3) return " ".repeat(width);
  const n = hist.length / 3;
  let out = "";
  let max = top;
  for (let i = 0; i < n; i++) max = Math.max(max, hist[i * 3 + idx]);
  for (let c = 0; c < width; c++) {
    const i = Math.min(n - 1, Math.floor(((c + 1) * n) / width) - 1);
    if (i < 0) { out += " "; continue; }
    const v = hist[i * 3 + idx] / max;
    out += SPARK[Math.max(0, Math.min(7, Math.round(v * 7)))];
  }
  return out;
}

export class GameScreen {
  constructor(app, canvas) {
    this.app = app;
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.dirty = true;
    this.drawnAt = 0;
    this.flashes = [];
    this.callout = { lines: [], at: -1e9 };
    this.finesseAt = -1e9;
    this.goAt = -1e9;
    this.board = new Uint8Array();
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
  }

  resize() {
    const dpr = window.devicePixelRatio || 1;
    const r = this.canvas.getBoundingClientRect();
    this.canvas.width = Math.max(1, Math.round(r.width * dpr));
    this.canvas.height = Math.max(1, Math.round(r.height * dpr));
    this.dpr = dpr;
    this.dirty = true;
  }

  callouts(ev) {
    const out = [];
    const colors = this.app.skin.colors;
    if (ev.b2b_bonus) out.push([`B2B ×${ev.b2b}`, C.accent]);
    let color = C.text;
    if (ev.spin !== "none") color = colors[ev.piece];
    else if (ev.lines >= 4) color = colors[1];
    if (ev.title) out.push([ev.title, color]);
    if (ev.combo >= 1) out.push([`${ev.combo} COMBO`, C.orange]);
    if (ev.all_clear) out.push(["ALL CLEAR", C.purple]);
    if (ev.bombs) out.push([ev.bombs > 1 ? `BOMB ×${ev.bombs}` : "BOMB", C.bad]);
    if (ev.attack > 0) out.push([`+${ev.attack}`, C.bad]);
    return out;
  }

  update(now) {
    const app = this.app;
    const feed = app.feed;
    const heard = new Set();
    for (const ev of feed.events()) {
      if (ev.cue && !heard.has(ev.cue + ev.variant)) {
        heard.add(ev.cue + ev.variant);
        app.audio.play(ev.cue, ev.variant);
      }
      switch (ev.type) {
        case "clear": this.callout = { lines: this.callouts(ev), at: now }; break;
        case "finesse_fault": this.finesseAt = now; break;
        case "lines_cleared": this.flashes.push([ev.rows, now]); break;
        case "started": this.callout = { lines: [], at: -1e9 }; this.goAt = now; break;
        case "finished": case "top_out": app.roundOver(); break;
      }
      this.dirty = true;
    }
    const opps = feed.opponents();
    const seen = new Set();
    for (const o of opps) {
      seen.add(o.id);
      const st = (this.opp[o.id] ??= { board: new Uint8Array(), flashes: [], callout: { lines: [], at: -1e9 } });
      for (const ev of o.events()) {
        if (ev.type === "clear") st.callout = { lines: this.callouts(ev), at: now };
        if (ev.type === "lines_cleared") st.flashes.push([ev.rows, now]);
        this.dirty = true;
      }
      const b = o.board();
      if (!sameBytes(b, st.board)) { st.board = b; this.dirty = true; }
      st.flashes = st.flashes.filter((f) => now - f[1] < FLASH_MS);
      st.info = o;
    }
    for (const id of Object.keys(this.opp)) if (!seen.has(isNaN(id) ? id : Number(id))) delete this.opp[id];
    if (opps.length !== this.oppCount) { this.oppCount = opps.length; this.dirty = true; }
    this.opps = opps;
    const board = feed.board();
    if (!sameBytes(board, this.board)) { this.board = board; this.dirty = true; }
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
      || this.stats.state === "countdown" || feed.inReplay() || app.touchHeld() || this.stats.danger;
    if (this.dirty || animating) {
      this.history = feed.history();
      this.oppHistory = opps.length === 1 ? opps[0].history() : new Float32Array();
      this.render(now);
      this.dirty = false;
      this.drawnAt = now;
    } else if (due && this.statsArea) {
      this.renderStats();
      this.drawnAt = now;
    }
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
    const rows = (portrait ? 27 : 25) + top;
    let cw = Math.floor(Math.min(usableW / cols, usableH / (rows * 2)) * this.dpr) / this.dpr;
    cw = Math.max(3, cw);
    const ch = cw * 2;
    const ox = cssW * sideL + Math.floor((usableW - cols * cw) / 2);
    const oy = Math.floor((usableH - rows * ch) / 2) + top * ch;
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
    ctx.fillText(s, ox + col * cw, oy + row * ch + ch / 2);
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

  box(col, row, w, h, title) {
    const { cw, ch, ox, oy } = this.L;
    const x = ox + col * cw + cw / 2;
    const y = oy + row * ch + ch / 2;
    this.ctx.fillStyle = C.panel;
    this.ctx.fillRect(x, y, (w - 1) * cw, (h - 1) * ch);
    this.frame(x, y, (w - 1) * cw, (h - 1) * ch);
    if (title) this.tag(x - 1, y, title, C.text, C.ink);
  }

  renderStats() {
    const { col, row, w, h, portrait } = this.statsArea;
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = C.bg;
    ctx.fillRect(ox + col * cw, oy + row * ch, w * cw, h * ch);
    if (portrait) this.portraitLine(this.stats);
    else this.statsBlock(0, this.myLines(this.stats), true);
  }

  render(now) {
    const L = (this.L = this.layout());
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = C.bg;
    ctx.fillRect(0, 0, L.cssW, L.cssH);
    const s = this.stats;
    if (!s.state) return;
    const replay = this.app.feed.inReplay() ? this.app.feed.replayInfo() : null;
    if (L.portrait) this.renderPortrait(now, s);
    else this.renderWide(now, s);
    if (replay) this.replayBar(replay);
    if (this.app.touchOn) this.renderTouch(L);
  }

  renderWide(now, s) {
    const solo = !this.opps.length && !this.app.feed.inReplay();
    const field = this.player(0, s, { board: this.board, flashes: this.flashes, callout: this.callout, history: this.history }, now, null);
    if (now - this.finesseAt < CALLOUT_MS) this.text(SIDE / 2, 11, "FINESSE", C.bad, { align: "center", bold: true, display: true });
    if ((solo || this.app.feed.inReplay()) && this.app.settings.input_hud) this.overlay(0, 12, now, this.app.feed.inReplay() ? s.inputs : null);
    this.overlays(field, s, now, false);
    if (this.opps.length === 1) {
      const o = this.opps[0];
      const st = this.opp[o.id];
      const f2 = this.player(PANEL + GAP, o.stats, { board: st.board, flashes: st.flashes, callout: st.callout, history: this.oppHistory }, now, o);
      this.overlays(f2, o.stats, now, true);
    } else if (this.opps.length >= 2) {
      this.opps.forEach((o, i) => this.miniBoard(PANEL + 2 + Math.floor(i / 2) * 13, (i % 2) * 12 + 0.5, o, now));
    }
  }

  player(base, s, view, now, o) {
    this.holdBox(base, 1, SIDE, s);
    this.calloutText(base, 6.5, SIDE, view.callout, now);
    const field = this.boardAt(base + BOARD_COL, 0, view.board, view.flashes, s, now, o?.name);
    if (s.sprint && s.state === "playing") this.finishLine(field, s.goal - s.progress);
    if (!o) this.mine = field;
    if (!o && s.danger) this.danger(field, now);
    this.meter(base + BOARD_COL - 1, s.pending, field);
    const next = this.nextBox(base + NEXT_COL, 1, SIDE, o ? (s.next ?? []).slice(0, 5) : s.next);
    this.graphs(base + NEXT_COL, next + 2, SIDE, view.history, o ? C.accent : C.text);
    this.statsBlock(base, o ? this.oppLines(s, o) : this.myLines(s), !o);
    return field;
  }

  renderPortrait(now, s) {
    const bcol = 9;
    this.holdBox(0, 1, 9, s);
    this.nextBox(31, 1, 9, s.next.slice(0, 4));
    const field = this.boardAt(bcol, 0, this.board, this.flashes, s, now);
    this.mine = field;
    if (s.sprint && s.state === "playing") this.finishLine(field, s.goal - s.progress);
    if (s.danger) this.danger(field, now);
    this.meter(bcol - 1, s.pending, field);
    this.calloutText(0, 6.5, 9, this.callout, now);
    this.statsArea = { col: 0, row: 24, w: 40, h: 1.8, portrait: true };
    this.portraitLine(s);
    this.overlays(field, s, now, false);
  }

  holdBox(col, row, w, s) {
    this.box(col, row, w, 4, "HOLD");
    if (s.hold > 0) {
      const { cw, ch, ox, oy } = this.L;
      const size = ch * PIECE;
      const x = ox + (col + 0.5) * cw + ((w - 1) * cw - 4 * size) / 2;
      const y = oy + (row + 0.5) * ch + (3 * ch - 2 * size) / 2;
      drawPiece(this.ctx, this.pieceCells[s.hold], s.hold, x, y, size, this.app.skin, s.hold_used);
    }
  }

  nextBox(col, row, w, next) {
    const h = next.length * 2 + 2;
    this.box(col, row, w, h, "NEXT");
    const { cw, ch, ox, oy } = this.L;
    const size = ch * PIECE;
    const x = ox + (col + 0.5) * cw + ((w - 1) * cw - 4 * size) / 2;
    next.forEach((k, i) => {
      drawPiece(this.ctx, this.pieceCells[k], k, x, oy + (row + 1 + i * 2) * ch + (2 * ch - 2 * size) / 2, size, this.app.skin);
    });
    return row + h;
  }

  boardAt(col, row, bytes, flashes, s, now, bot) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const W = this.W;
    const H = this.H;
    const above = this.above;
    const x0 = ox + (col + 1) * cw;
    const y0 = oy + row * ch;
    const cell = ch;
    ctx.fillStyle = C.field;
    ctx.fillRect(x0, y0 + above * cell, W * cell, (H - above) * cell);
    ctx.fillStyle = C.faint;
    const dot = Math.max(1, Math.round(cw * 0.18));
    for (let i = above * W; i < bytes.length; i++) {
      if (bytes[i] === 0) ctx.fillRect(x0 + (i % W) * cell + cell / 2 - dot / 2, y0 + Math.floor(i / W) * cell + cell / 2 - dot / 2, dot, dot);
    }
    for (let i = 0; i < bytes.length; i++) {
      const c = bytes[i];
      if (c === BOMB) drawBomb(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, now);
      else if (c) drawBlock(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, c & 0x0f, this.app.skin, (c & 0x40) !== 0);
    }
    for (const [rows, at] of flashes) {
      const k = 1 - (now - at) / FLASH_MS;
      ctx.fillStyle = `rgba(255,255,255,${k * k})`;
      for (const r of rows) ctx.fillRect(x0, y0 + r * cell, W * cell, cell);
    }
    const wcols = W * 2 + 2;
    const title = bot || this.app.feed.title(s);
    const fy = y0 + above * cell;
    const fh = (H - above) * cell;
    ctx.fillStyle = "#4a4d55";
    ctx.fillRect(x0 - 2, fy, 2, fh + 2);
    ctx.fillRect(x0 + W * cell, fy, 2, fh + 2);
    ctx.fillStyle = bot ? C.accent : C.text;
    ctx.fillRect(x0 - 2, fy + fh, W * cell + 4, 3);
    ctx.fillStyle = C.tick;
    ctx.fillRect(x0 - 2, fy - 1, cw, 1);
    ctx.fillRect(x0 + W * cell + 2 - cw, fy - 1, cw, 1);
    this.tag(x0 + (W * cell) / 2, oy + (row + H) * ch + ch * 0.62, String(title).toUpperCase(), bot ? C.accent : C.text, C.ink, "center");
    return { col, row: row + above, w: wcols, h: H - above, x: x0, y: y0 + above * cell, cell };
  }

  miniBoard(col, row, o, now) {
    const { cw, ch, ox, oy } = this.L;
    const ctx = this.ctx;
    const st = this.opp[o.id];
    const W = this.W;
    const H = this.H;
    const above = this.above;
    const cell = cw;
    const x0 = ox + (col + 1) * cw;
    const y0 = oy + (row + 1) * ch - above * cell;
    ctx.fillStyle = C.field;
    ctx.fillRect(x0, y0 + above * cell, W * cell, (H - above) * cell);
    const bytes = st.board;
    for (let i = above * W; i < bytes.length; i++) {
      const c = bytes[i];
      if (c === BOMB) drawBomb(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, now);
      else if (c && !(c & 0x40)) drawBlock(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, c & 0x0f, this.app.skin);
    }
    for (const [rows, at] of st.flashes) {
      const k = 1 - (now - at) / FLASH_MS;
      ctx.fillStyle = `rgba(255,255,255,${k * k})`;
      for (const r of rows) ctx.fillRect(x0, y0 + r * cell, W * cell, cell);
    }
    const hRows = ((H - above) * cell) / ch;
    this.frame(x0 - 2, y0 + above * cell - 2, W * cell + 3, (H - above) * cell + 3);
    const dead = o.stats.state === "top_out" || o.alive === false;
    const teamMark = o.team !== undefined && this.app.net.info?.mode?.kind === "teams" ? `T${o.team + 1} ` : "";
    this.tag(x0 - 2, y0 + above * cell - ch * 0.45, `${teamMark}${o.name}`.slice(0, W).toUpperCase(), dead ? C.bad : C.accent, C.ink);
    if (dead) this.text(col + 1 + W / 2, row + hRows / 2 + 0.5, "K.O.", C.bad, { align: "center", bold: true, display: true, scale: 1.4 });
    if (o.stats.pending) {
      const h = Math.min(o.stats.pending * cell, (H - above) * cell);
      ctx.fillStyle = C.bad;
      ctx.fillRect(x0 - cw * 0.6, y0 + H * cell - h, cw * 0.4, h);
    }
  }

  meter(col, pending, f) {
    if (!pending) return;
    const { cw, ox } = this.L;
    const h = Math.min(pending * f.cell, f.h * f.cell);
    this.ctx.fillStyle = C.bad;
    this.ctx.fillRect(ox + col * cw + cw * 0.25, f.y + f.h * f.cell - h, cw * 0.5, h);
  }

  calloutText(col, row, w, c, now) {
    const age = now - c.at;
    if (age >= CALLOUT_MS) return;
    const a = Math.min(1, (CALLOUT_MS - age) / 400);
    this.ctx.globalAlpha = a;
    c.lines.forEach(([t, color], i) => this.text(col + w / 2, row + i * 1.1, t, color, { align: "center", bold: true, display: true, scale: i === 0 ? 1.35 : 1.1 }));
    this.ctx.globalAlpha = 1;
  }

  cellAt(px, py) {
    const f = this.mine;
    if (!f) return null;
    const above = this.H - f.h;
    const x = Math.floor((px - f.x) / f.cell);
    const y = Math.floor((py - f.y) / f.cell) + above;
    return x >= 0 && x < this.W && y >= 0 && y < this.H ? { x, y } : null;
  }

  finishLine(f, left) {
    if (left <= 0 || left > f.h) return;
    const ctx = this.ctx;
    const y = Math.round(f.y + (f.h - left) * f.cell);
    const w = f.cell * this.W;
    ctx.fillStyle = C.accent;
    for (let x = 0; x < w; x += f.cell / 2) ctx.fillRect(f.x + x, y - 1, f.cell / 4, 2);
    this.tag(f.x + w + this.L.cw * 0.6, y, `${left}`, C.accent, C.ink);
  }

  danger(f, now) {
    const ctx = this.ctx;
    const k = 0.5 + 0.5 * Math.sin(now / 110);
    const w = f.cell * this.W;
    const h = f.cell * f.h;
    ctx.fillStyle = `rgba(240,80,60,${0.06 + 0.08 * k})`;
    ctx.fillRect(f.x, f.y, w, h);
    ctx.strokeStyle = `rgba(240,80,60,${0.55 + 0.45 * k})`;
    ctx.lineWidth = Math.max(2, this.L.cw * 0.35);
    ctx.strokeRect(f.x - ctx.lineWidth / 2, f.y - ctx.lineWidth / 2, w + ctx.lineWidth, h + ctx.lineWidth);
    ctx.lineWidth = 1;
    this.tag(f.x + w / 2, f.y + f.cell * 1.2, "DANGER", C.bad, C.ink, "center");
  }

  overlay(col, row, now, replayed) {
    const input = this.app.input;
    OVERLAY.forEach((line, r) => {
      line.forEach(([action, glyph], i) => {
        const c = col + i * 3;
        const lit = replayed ? replayed.includes(action) : input.lit(action, now);
        const { cw, ch, ox, oy } = this.L;
        this.ctx.fillStyle = lit ? ACTION_COLORS[action] : C.panel;
        this.ctx.fillRect(ox + c * cw, oy + (row + r) * ch + 1, cw * 2.6, ch - 2);
        if (!lit) {
          this.ctx.fillStyle = C.faint;
          this.ctx.fillRect(ox + c * cw, oy + (row + r + 1) * ch - 3, cw * 2.6, 2);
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

  statsBlock(col, lines, mine) {
    const r0 = Math.min(STATS_ROW, 24 - lines.length);
    if (mine) this.statsArea = { col, row: r0, w: SIDE + 1, h: lines.length, portrait: false };
    lines.forEach(([k, v, color], i) => {
      this.text(col, r0 + i, k, C.dim, { display: true, scale: 0.85 });
      this.text(col + SIDE, r0 + i, v, color, { align: "right", bold: true });
    });
  }

  graphs(col, row, w, hist, color) {
    const cur = (idx) => (hist.length >= 3 ? hist[hist.length - 3 + idx] : 0);
    this.text(col, row, `PPS ${cur(1).toFixed(2)}`, C.dim, { display: true, scale: 0.85 });
    this.text(col, row + 1, spark(hist, 1, w, 1), color);
    this.text(col, row + 2.5, `APM ${cur(2).toFixed(0)}`, C.dim, { display: true, scale: 0.85 });
    this.text(col, row + 3.5, spark(hist, 2, w, 10), color);
  }

  center(f, row, s, color, scale = 1, mono = false) {
    this.text(f.col + f.w / 2, f.row + row, s, color, { align: "center", bold: true, scale, display: !mono });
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
      this.center(f, mid + 2, "Tab or Esc to close settings", C.dim, 0.9);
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
