import { drawBlock, drawPiece } from "./blocks.js";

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
    if (this.dirty || due || this.stats.state === "countdown" || !this.stats.state) this.stats = feed.stats();
    const animating = this.flashes.length || opps.some((o) => this.opp[o.id].flashes.length || now - this.opp[o.id].callout.at < CALLOUT_MS)
      || now - this.callout.at < CALLOUT_MS || now - this.goAt < 600 || now - this.finesseAt < CALLOUT_MS
      || this.stats.state === "countdown" || feed.inReplay() || app.touchHeld();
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
    const cols = n === 1 ? 99 : n >= 2 ? 58 + gridCols * 13 : portrait ? 40 : 58;
    const rows = portrait ? 27 : 25;
    let cw = Math.floor(Math.min(usableW / cols, usableH / (rows * 2)) * this.dpr) / this.dpr;
    cw = Math.max(3, cw);
    const ch = cw * 2;
    const ox = cssW * sideL + Math.floor((usableW - cols * cw) / 2);
    const oy = Math.floor((usableH - rows * ch) / 2);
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
    else this.statsBlock(0, 16, this.stats);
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
    const lcol = 0;
    const bcol = 17;
    const rcol = 40;
    this.holdBox(lcol, 1, 16, s);
    this.calloutText(lcol, 7, 16, this.callout, now);
    if (now - this.finesseAt < CALLOUT_MS) this.text(lcol + 8, 12, "finesse", C.bad, { align: "center", bold: true });
    if (!this.opps.length && !this.app.feed.inReplay()) this.overlay(lcol, 13, now);
    this.statsBlock(lcol, 16, s);
    const field = this.boardAt(bcol, 0, this.board, this.flashes, s, now);
    this.meter(bcol - 1, s.pending, field);
    this.nextBox(rcol, 1, 16, s.next);
    this.graphs(rcol, 14, 16);
    this.overlays(field, s, now, false);
    if (this.opps.length === 1) {
      const o = this.opps[0];
      const st = this.opp[o.id];
      const b = o.stats;
      const bcol2 = 59;
      const f2 = this.boardAt(bcol2, 0, st.board, st.flashes, b, now, o.name);
      this.meter(bcol2 - 1, b.pending, f2);
      this.botPanel(82, 1, b, now, st.callout, o);
      this.overlays(f2, b, now, true);
    } else if (this.opps.length >= 2) {
      this.opps.forEach((o, i) => this.miniBoard(58 + Math.floor(i / 2) * 13, (i % 2) * 12 + 0.5, o, now));
    }
  }

  renderPortrait(now, s) {
    const bcol = 9;
    this.holdBox(0, 1, 9, s, true);
    this.nextBox(31, 1, 9, s.next.slice(0, 4), true);
    const field = this.boardAt(bcol, 0, this.board, this.flashes, s, now);
    this.meter(bcol - 1, s.pending, field);
    this.calloutText(0, 8, 9, this.callout, now);
    this.statsArea = { col: 0, row: 24, w: 40, h: 1.8, portrait: true };
    this.portraitLine(s);
    this.overlays(field, s, now, false);
  }

  holdBox(col, row, w, s, small) {
    this.box(col, row, w, small ? 4 : 5, "HOLD");
    if (s.hold > 0) {
      const { cw, ch, ox, oy } = this.L;
      const size = cw;
      drawPiece(this.ctx, this.pieceCells[s.hold], s.hold, ox + (col + (w - 4) / 2) * cw, oy + (row + 1.5) * ch, size, this.app.skin, s.hold_used);
    }
  }

  nextBox(col, row, w, next, small) {
    const h = next.length * 2 + 2;
    this.box(col, row, w, h, "NEXT");
    const { cw, ch, ox, oy } = this.L;
    next.forEach((k, i) => {
      drawPiece(this.ctx, this.pieceCells[k], k, ox + (col + (w - 4) / 2) * cw, oy + (row + 1.5 + i * 2) * ch, cw, this.app.skin);
    });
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
      if (c) drawBlock(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, c & 0x0f, this.app.skin, (c & 0x40) !== 0);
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
      if (c && !(c & 0x40)) drawBlock(ctx, x0 + (i % W) * cell, y0 + Math.floor(i / W) * cell, cell, cell, c & 0x0f, this.app.skin);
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

  overlay(col, row, now) {
    const input = this.app.input;
    OVERLAY.forEach((line, r) => {
      line.forEach(([action, glyph], i) => {
        const c = col + i * 4;
        const lit = input.lit(action, now);
        const { cw, ch, ox, oy } = this.L;
        this.ctx.fillStyle = lit ? ACTION_COLORS[action] : C.panel;
        this.ctx.fillRect(ox + c * cw, oy + (row + r) * ch + 1, cw * 3, ch - 2);
        if (!lit) {
          this.ctx.fillStyle = C.faint;
          this.ctx.fillRect(ox + c * cw, oy + (row + r + 1) * ch - 3, cw * 3, 2);
        }
        this.text(c + 1, row + r, glyph, lit ? C.bg : C.dim, { bold: true });
      });
    });
  }

  portraitLine(s) {
    const prog = s.goal > 0 ? `${s.progress}/${s.goal}` : `${s.lines}L`;
    this.text(9 + 11, 24.4, `${prog}   ${fmtTime(s.time_ms)}   ${s.pps.toFixed(2)} pps`, C.text, { align: "center", bold: true });
  }

  statsBlock(col, row, s) {
    const lines = [];
    if (s.goal > 0) lines.push([s.cheese ? "GARBAGE" : "LINES", `${s.progress}/${s.goal}`, C.text]);
    else lines.push(["LINES", String(s.lines), C.text]);
    lines.push(["TIME", fmtTime(s.time_ms), C.text]);
    lines.push([s.cheese ? "BLOCKS" : "PIECES", String(s.pieces), s.cheese ? C.accent : C.text]);
    lines.push(["PPS", s.pps.toFixed(2), C.text]);
    lines.push(["APM", s.apm.toFixed(1), C.text]);
    lines.push(["KPP", s.kpp.toFixed(2), C.text]);
    lines.push(["FINESSE", String(s.finesse), s.finesse ? C.bad : C.text]);
    if (s.b2b >= 1) lines.push(["B2B", `×${s.b2b}`, C.accent]);
    if (s.combo >= 1) lines.push(["COMBO", String(s.combo), C.orange]);
    const r0 = Math.min(row, 24 - lines.length);
    this.statsArea = { col, row: r0, w: 17, h: lines.length, portrait: false };
    lines.forEach(([k, v, color], i) => {
      this.text(col, r0 + i, k, C.dim, { display: true, scale: 0.85 });
      this.text(col + 16, r0 + i, v, color, { align: "right", bold: true });
    });
  }

  graphs(col, row, w) {
    const h = this.history;
    const b = this.oppHistory;
    const cur = (hist, idx) => (hist.length >= 3 ? hist[hist.length - 3 + idx] : 0);
    this.text(col, row, `PPS ${cur(h, 1).toFixed(2)}`, C.dim, { display: true });
    this.text(col, row + 1, spark(h, 1, w, 1), C.text);
    if (b.length) this.text(col, row + 2, spark(b, 1, w, 1), C.accent);
    const r = row + (b.length ? 4 : 3);
    this.text(col, r, `APM ${cur(h, 2).toFixed(0)}`, C.dim, { display: true });
    this.text(col, r + 1, spark(h, 2, w, 10), C.text);
    if (b.length) this.text(col, r + 2, spark(b, 2, w, 10), C.accent);
  }

  botPanel(col, row, b, now, callout, o) {
    this.holdBox(col, row, 16, b);
    this.nextBox(col, row + 6, 16, b.next.slice(0, 3));
    const lines = [["APM", b.apm.toFixed(1)], ["PPS", b.pps.toFixed(2)], ["ATTACK", String(b.attack)], ["LINES", String(b.lines)]];
    if (o.bot && !b.replay && b.nodes !== undefined) {
      lines.push(["SEARCH", b.nodes >= 1e6 ? `${(b.nodes / 1e6).toFixed(1)}M` : `${Math.floor(b.nodes / 1000)}k`]);
      lines.push(["PACE", b.turn_based ? "turns" : `${b.bot_pps.toFixed(1)}/s`]);
    }
    lines.forEach(([k, v], i) => {
      this.text(col, row + 15 + i, k, C.dim, { display: true, scale: 0.85 });
      this.text(col + 16, row + 15 + i, v, C.text, { align: "right", bold: true });
    });
    this.calloutText(col, row + 22, 16, callout, now);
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
    const retry = this.app.touchOn ? "tap to retry" : "R to retry";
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
      else {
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
    const { cols } = this.L;
    const state = info.paused ? "PAUSED" : info.finished ? "END" : "REPLAY";
    const w = 46;
    const filled = Math.round((info.position_ms / Math.max(1, info.duration_ms)) * 20);
    const line = `${state}  ${fmtTime(info.position_ms)} / ${fmtTime(info.duration_ms)}  ${"█".repeat(filled)}${"░".repeat(20 - filled)}  ${info.speed}×`;
    this.text(cols / 2, -0.6, line.slice(0, w + 20), C.accent, { align: "center", bold: true });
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
