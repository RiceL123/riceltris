import { ACTION_IDS, SDF_INSTANT } from "./store.js";
import { drawBlock, drawBomb } from "./blocks.js";

const BOMB = 0x20;
const GHOST = 0x40;
const ZEN = 0;
const VERSUS = 3;

export class LiveBoard {
  constructor(app, canvas, kind, opts = {}) {
    this.app = app;
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.kind = kind;
    this.opts = opts;
    this.s = new app.session.constructor();
    this.W = app.wasm.board_width();
    this.above = app.wasm.shown_above();
    this.H = app.wasm.board_height() + this.above;
    this.last = performance.now();
    this.live = true;
    this.worker = null;
    this.configure();
    this.restart();
    this.raf = requestAnimationFrame((t) => this.frame(t));
  }

  configure() {
    const st = this.app.settings;
    this.s.set_handling(st.das, st.arr, st.sdf, SDF_INSTANT);
    this.s.set_countdown(false);
    if (this.kind === "bot") {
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
    this.s.tick(dt);
    if (this.worker) for (const msg of JSON.parse(this.s.bot_take_messages())) this.worker.postMessage(msg);
    if (this.kind === "replay") {
      const info = JSON.parse(this.s.replay_info());
      if (info.finished) this.restart();
    } else if (this.kind === "zen" && ["top_out", "finished"].includes(JSON.parse(this.s.stats()).state)) this.restart();
    this.draw(t);
    this.opts.onFrame?.(this);
  }

  draw(now) {
    const { ctx, canvas, W, H, above } = this;
    const bytes = this.kind === "bot" ? this.s.bot_board() : this.s.board();
    const cell = Math.min(canvas.width / W, canvas.height / (H - above + 0.5));
    const x0 = Math.floor((canvas.width - cell * W) / 2);
    const y0 = canvas.height - cell * H;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "rgba(255,255,255,0.05)";
    for (let y = above; y < H; y++) for (let x = 0; x < W; x++) ctx.fillRect(x0 + x * cell + cell / 2 - 1, y0 + y * cell + cell / 2 - 1, 2, 2);
    const skin = this.app.skin;
    for (let i = 0; i < bytes.length; i++) {
      const c = bytes[i];
      if (!c) continue;
      const x = x0 + (i % W) * cell;
      const y = y0 + Math.floor(i / W) * cell;
      if (y + cell <= 0) continue;
      if (c === BOMB) drawBomb(ctx, x, y, cell, cell, now);
      else drawBlock(ctx, x, y, cell, cell, c & 0x0f, skin, (c & GHOST) !== 0);
    }
  }

  stop() {
    this.live = false;
    cancelAnimationFrame(this.raf);
    this.worker?.terminate();
    this.worker = null;
    this.s.free?.();
  }
}
