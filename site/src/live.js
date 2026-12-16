import { ACTION_IDS, SDF_INSTANT } from "./store.js";
import { BlockSprites, GHOST as GHOST_ROW, GridCache, PLAIN, drawBomb, drawPiece } from "./blocks.js";

const BOMB = 0x20;
const GHOST = 0x40;
const ZEN = 0;
const VERSUS = 3;

export class LiveBoard {
  constructor(app, canvas, kind, opts = {}) {
    this.app = app;
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.sprites = new BlockSprites(4);
    this.grid = new GridCache();
    this.kind = kind;
    this.opts = opts;
    this.s = new app.session.constructor();
    this.W = app.wasm.board_width();
    this.above = app.wasm.shown_above();
    this.H = app.wasm.board_height();
    this.last = performance.now();
    this.live = true;
    this.worker = null;
    this.cells = [null];
    for (let k = 1; k <= 7; k++) this.cells.push(app.wasm.piece_cells(k));
    this.configure();
    this.restart();
    this.raf = requestAnimationFrame((t) => this.frame(t));
  }

  configure() {
    const st = this.app.settings;
    this.s.set_handling(st.das, st.arr, st.sdf, SDF_INSTANT);
    this.s.set_countdown(false);
    if (this.kind === "bot") {
      this.s.reset_bot_params();
      for (const [k, v] of Object.entries(st.bot_params)) this.s.set_bot_param(k, v);
      this.s.set_bot(false, st.bot_pps, st.bot_think);
      this.s.set_bot_solo(true);
    }
  }

  restart() {
    const seed = Math.random() * 2 ** 52;
    if (this.kind === "replay" && this.opts.text) {
      this.s.start_replay(this.opts.text);
    } else if (this.kind === "bot") {
      this.s.reset(seed, VERSUS, 0, this.app.settings.randomizer);
      if (!this.worker) {
        this.worker = new Worker("cc-worker.js");
        this.worker.onmessage = (e) => this.s.bot_deliver(e.data);
      }
    } else this.s.reset(seed, ZEN, 0, this.app.settings.randomizer);
    this.opts.onRestart?.(this);
  }

  paint(rows) {
    const { W, H } = this;
    rows.forEach((row, i) => {
      const y = H - rows.length + i;
      for (let x = 0; x < W; x++) if (row[x]) this.s.paint(x, y, row[x]);
    });
  }

  input(code, pressed) {
    if (this.kind !== "zen") return false;
    const action = this.app.input.actionForKey(code);
    if (action === undefined) return false;
    if (action === "restart") { if (pressed) this.restart(); return true; }
    this.s.push_input(ACTION_IDS[action], pressed, 1);
    return true;
  }

  releaseAll() {
    this.s.release_all();
  }

  stats() {
    return JSON.parse(this.kind === "bot" ? this.s.bot_stats() : this.s.stats());
  }

  frame(t) {
    if (!this.live) return;
    this.raf = requestAnimationFrame((n) => this.frame(n));
    if (!this.canvas.isConnected) { this.stop(); return; }
    const dt = Math.min(0.1, (t - this.last) / 1000);
    this.last = t;
    if (!this.opts.paused?.()) this.s.tick(dt);
    if (this.worker) for (const msg of JSON.parse(this.s.bot_take_messages())) this.worker.postMessage(msg);
    if (this.kind === "replay") {
      const info = JSON.parse(this.s.replay_info());
      if (info.finished) this.restart();
    } else if (["top_out", "finished"].includes(this.stats().state)) this.restart();
    this.draw(t);
    this.opts.onFrame?.(this);
  }

  draw(now) {
    const { ctx, canvas, W, H, above } = this;
    const bytes = this.kind === "bot" ? this.s.bot_board() : this.s.board();
    const column = this.opts.queue === "right";
    const side = this.opts.queue && !column ? 5 : 0;
    const framed = !!this.opts.spawn;
    const field = H - above;
    const pad = framed ? 0.4 : side ? 1.5 : 0.5;
    const cell = Math.max(1, Math.floor(column
      ? Math.min(canvas.width / (W + 4.4), canvas.height / field)
      : Math.min(canvas.width / (W + side * 2), canvas.height / (field + (framed ? above : 0) + pad))));
    const x0 = column ? 0 : Math.floor((canvas.width - cell * W) / 2);
    const top = column ? canvas.height - cell * field : Math.round(canvas.height - cell * (field + (framed ? pad / 2 : 0)));
    const y0 = top - above * cell;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (column) this.column(top, cell);
    else if (side) this.queue(x0, top, cell);
    const dot = Math.max(2, Math.round(cell * 0.12));
    ctx.drawImage(this.grid.get(W, field, cell, 1, framed ? "#08090a" : "rgba(0,0,0,0)", framed ? "#2c2f35" : "rgba(255,255,255,0.05)", dot), x0, top);
    const skin = this.app.skin;
    const inField = this.sprites.sheet(skin, cell, 1, framed ? "#08090a" : null);
    const overField = framed ? this.sprites.sheet(skin, cell, 1) : inField;
    for (let i = 0; i < bytes.length; i++) {
      const c = bytes[i];
      if (!c) continue;
      const x = x0 + (i % W) * cell;
      const y = y0 + Math.floor(i / W) * cell;
      if (y + cell <= 0) continue;
      if (c === BOMB) drawBomb(ctx, x, y, cell, cell, now);
      else (i < above * W ? overField : inField).draw(ctx, x, y, c & 0x0f, c & GHOST ? GHOST_ROW : PLAIN);
    }
    if (framed) this.walls(x0, top, W * cell, field * cell, cell);
  }

  walls(x, y, w, h, cell) {
    const { ctx } = this;
    const t = Math.max(2, Math.round(cell * 0.12));
    ctx.fillStyle = "#4a4d55";
    ctx.fillRect(x - t, y, t, h + t);
    ctx.fillRect(x + w, y, t, h + t);
    ctx.fillStyle = this.kind === "bot" ? "#ffe100" : "#ecebe6";
    ctx.fillRect(x - t, y + h, w + t * 2, Math.round(t * 1.5));
    ctx.fillStyle = "#8a8d95";
    ctx.fillRect(x - t, y - 1, cell, 1);
    ctx.fillRect(x + w + t - cell, y - 1, cell, 1);
  }

  queue(x0, top, cell) {
    const { ctx, W } = this;
    const st = this.stats();
    const skin = this.app.skin;
    const size = cell * 0.8;
    const left = x0 - cell * 4.6;
    const right = x0 + W * cell + cell * 0.6;
    if (!this.opts.spawn) {
      ctx.strokeStyle = "rgba(255,255,255,0.14)";
      ctx.lineWidth = 1;
      ctx.strokeRect(x0 - 0.5, top - 0.5, W * cell + 1, this.canvas.height - top);
    }
    ctx.fillStyle = "#8d9098";
    ctx.font = `600 ${Math.max(9, Math.round(cell * 0.5))}px "JetBrains Mono", monospace`;
    ctx.textBaseline = "top";
    ctx.fillText("HOLD", left, top);
    ctx.fillText("NEXT", right, top);
    if (st.hold > 0) drawPiece(ctx, this.cells[st.hold], st.hold, left, top + cell, size, skin, st.hold_used, this.sprites.sheet(skin, size));
    (st.next || []).forEach((k, i) => drawPiece(ctx, this.cells[k], k, right, top + cell + i * cell * 2.2, size, skin, false, this.sprites.sheet(skin, size)));
  }

  column(top, cell) {
    const { ctx, W } = this;
    const st = this.stats();
    const skin = this.app.skin;
    const bw = W * cell;
    const qx = bw + cell * 0.6;
    const size = cell * 0.8;
    ctx.fillStyle = "rgba(0,0,0,0.5)";
    ctx.fillRect(0, top, bw, this.canvas.height - top);
    ctx.strokeStyle = "#33373e";
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, top + 0.5, bw - 1, this.canvas.height - top - 1);
    ctx.fillStyle = "#8d9098";
    ctx.font = `600 ${Math.max(9, Math.round(cell * 0.55))}px "JetBrains Mono", monospace`;
    ctx.textBaseline = "top";
    ctx.fillText("NEXT", qx, top);
    (st.next || []).slice(0, 5).forEach((k, i) => drawPiece(ctx, this.cells[k], k, qx, top + cell * 1.1 + i * cell * 2.1, size, skin, false, this.sprites.sheet(skin, size)));
    ctx.fillStyle = "#8d9098";
    ctx.fillText("HOLD", qx, top + cell * 12.4);
    if (st.hold > 0) drawPiece(ctx, this.cells[st.hold], st.hold, qx, top + cell * 13.5, size, skin, st.hold_used, this.sprites.sheet(skin, size));
  }

  stop() {
    this.live = false;
    cancelAnimationFrame(this.raf);
    this.worker?.terminate();
    this.worker = null;
    this.s.free?.();
  }
}
