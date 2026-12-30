import { drawBlock } from "./blocks.js";
import { files } from "./store.js";

const KEYS = ["sprint", "blitz", "cheese100", "zen", "versus"];

export const ICONS = {
  versus: "M6 8l9 8-9 8M26 8l-9 8 9 8M3 28h26",
  sprint: "M7 28V4M7 5h17l-4 5 4 5H7M12 20h12M16 24h8",
  blitz: "M18 3L7 18h8l-2 11 12-16h-8l3-10z",
  cheese: "M4 8h24M4 14h9m6 0h9M4 20h17m4 0h3M4 26h3m4 0h17",
  zen: "M16 4a12 12 0 1 0 12 12M16 10a6 6 0 1 0 6 6",
  settings: "M13 3h6l1 4 4 2 4-2 3 5-3 3v4l3 3-3 5-4-2-4 2-1 4h-6l-1-4-4-2-4 2-3-5 3-3v-4l-3-3 3-5 4 2 4-2zM12 12h8v8h-8z",
  controls: "M10 9h12a6 6 0 0 1 5.8 4.4l2 8.2a3 3 0 0 1-5.2 2.8L21 21H11l-3.6 3.4a3 3 0 0 1-5.2-2.8l2-8.2A6 6 0 0 1 10 9zM10 13.5v5M7.5 16h5M20.8 15a1.2 1.2 0 0 0 2.4 0a1.2 1.2 0 0 0-2.4 0M23.8 18a1.2 1.2 0 0 0 2.4 0a1.2 1.2 0 0 0-2.4 0",
  skins: "M4 4h10v10H4zM18 4h10v10H18zM4 18h10v10H4zM18 18h10v10H18z",
  sound: "M4 12h6l8-7v22l-8-7H4zM22 11l3 5-3 5M26 7l4 9-4 9",
  // The volume button's: muted, quiet, and `sound` for loud.
  muted: "M4 12h6l8-7v22l-8-7H4zM22 12l8 8M30 12l-8 8",
  quiet: "M4 12h6l8-7v22l-8-7H4zM22 11l3 5-3 5",
  replays: "M6 16a10 10 0 1 0 3-7M5 4v6h6M16 10v7l5 3",
  // The buttons under a replay.
  play: "M9 5l17 11L9 27z",
  pause: "M7 5h6v22H7zM19 5h6v22h-6z",
  back5: "M5 17a11 11 0 1 0 4-8.5M5 4v6h6M19 12h-5l-0.6 4.4h2.8a2.8 2.8 0 0 1 0 5.6h-2.8",
  forward5: "M27 17a11 11 0 1 1-4-8.5M27 4v6h-6M19 12h-5l-0.6 4.4h2.8a2.8 2.8 0 0 1 0 5.6h-2.8",
  slower: "M7 16h18",
  faster: "M7 16h18M16 7v18",
  restart: "M7 6v20M26 6L12 16l14 10z",
  exit: "M18 5H6v22h12M13 16h15M22 10l6 6-6 6",
  scoring: "M5 28V18h5v10M13 28V8h5v20M21 28V13h5v15M3 28h26",
  lan: "M13 4h6v6h-6zM4 22h6v6H4zM22 22h6v6h-6zM16 10v6M7 22v-6h18v6",
  search: "M13 4a9 9 0 1 0 0 18a9 9 0 1 0 0-18M20 20l8 8",
  bot: "M6 10h20v16H6zM16 10V5M13 5h6M11 16h3v3h-3zM18 16h3v3h-3zM12 22.5h8",
  about: "M16 3l13 13-13 13L3 16zM16 13v9M16 9v1",
  // The themes, as a light/dark/system switch: light, dark, and the system's choice of them.
  sun: "M16 9a7 7 0 1 0 0 14a7 7 0 1 0 0-14M16 2v3.5M16 26.5V30M2 16h3.5M26.5 16H30M6.1 6.1l2.5 2.5M23.4 23.4l2.5 2.5M6.1 25.9l2.5-2.5M23.4 8.6l2.5-2.5",
  moon: "M27 18.5A11.5 11.5 0 1 1 13.5 5a9 9 0 0 0 13.5 13.5z",
  system: "M4 6h24v16H4zM10 27h12M16 22v5",
};

/** The last result of each mode, "" where there is none. */
export async function modeRecords() {
  const out = Object.fromEntries(KEYS.map((k) => [k, ""]));
  let keys = [];
  try {
    keys = (await files.keys("replays")).sort();
  } catch {
    return out;
  }
  const latest = {};
  for (const key of keys) {
    const mode = key.slice(key.indexOf("-") + 1);
    if (mode in out) latest[mode] = key;
  }
  for (const [mode, key] of Object.entries(latest)) {
    const text = await files.get("replays", key);
    out[mode] = text?.match(/^meta result (.*)$/m)?.[1]?.split(" · ")[0] ?? "";
  }
  return out;
}

const PIECES = [
  [[0, 1], [1, 1], [2, 1], [3, 1]],
  [[0, 0], [0, 1], [1, 1], [2, 1]],
  [[2, 0], [0, 1], [1, 1], [2, 1]],
  [[0, 0], [1, 0], [0, 1], [1, 1]],
  [[1, 0], [2, 0], [0, 1], [1, 1]],
  [[1, 0], [0, 1], [1, 1], [2, 1]],
  [[0, 0], [1, 0], [1, 1], [2, 1]],
];

export class Attract {
  constructor(canvas, skin, garbage) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.skin = skin;
    this.W = 10;
    this.H = 20;
    this.garbage = garbage;
    this.reset();
    this.timer = setInterval(() => this.step(), 90);
  }

  stop() {
    clearInterval(this.timer);
  }

  reset() {
    this.grid = Array.from({ length: this.H }, () => new Array(this.W).fill(0));
    for (let y = this.H - this.garbage; y < this.H; y++) {
      const hole = Math.floor(Math.random() * this.W);
      for (let x = 0; x < this.W; x++) if (x !== hole) this.grid[y][x] = 8;
    }
    this.spawn();
  }

  spawn() {
    const k = Math.floor(Math.random() * 7);
    let best = null;
    for (let rot = 0; rot < 4; rot++) {
      let cells = PIECES[k];
      for (let r = 0; r < rot; r++) cells = cells.map(([x, y]) => [1 - y + 1, x]);
      const minX = Math.min(...cells.map((c) => c[0]));
      const minY = Math.min(...cells.map((c) => c[1]));
      cells = cells.map(([x, y]) => [x - minX, y - minY]);
      const w = Math.max(...cells.map((c) => c[0])) + 1;
      for (let x = 0; x + w <= this.W; x++) {
        let y = 0;
        while (this.fits(cells, x, y + 1)) y++;
        if (!this.fits(cells, x, y)) continue;
        const score = this.evaluate(cells, x, y);
        if (!best || score > best.score) best = { cells, x, y, score };
      }
    }
    if (!best) return this.reset();
    this.piece = { k: k + 1, cells: best.cells, x: best.x, y: -2, target: best.y };
  }

  evaluate(cells, x, y) {
    const g = this.grid.map((r) => r.slice());
    for (const [cx, cy] of cells) g[y + cy][x + cx] = 1;
    let holes = 0;
    let height = 0;
    let full = 0;
    for (let c = 0; c < this.W; c++) {
      let seen = false;
      for (let r = 0; r < this.H; r++) {
        if (g[r][c]) {
          if (!seen) height += this.H - r;
          seen = true;
        } else if (seen) holes++;
      }
    }
    for (const row of g) if (row.every((v) => v)) full++;
    return full * 8 - holes * 6 - height * 0.4 + Math.random() * 1.5;
  }

  fits(cells, x, y) {
    return cells.every(([cx, cy]) => {
      const gx = x + cx;
      const gy = y + cy;
      return gx >= 0 && gx < this.W && gy < this.H && (gy < 0 || !this.grid[gy][gx]);
    });
  }

  step() {
    if (this.paused || document.hidden || !this.canvas.isConnected) return;
    const p = this.piece;
    if (p.y < p.target) p.y++;
    else {
      for (const [cx, cy] of p.cells) if (p.y + cy >= 0) this.grid[p.y + cy][p.x + cx] = p.k;
      this.grid = this.grid.filter((row) => !row.every((v) => v));
      while (this.grid.length < this.H) this.grid.unshift(new Array(this.W).fill(0));
      if (this.grid[2].some((v) => v)) this.reset();
      else this.spawn();
    }
    this.draw();
  }

  draw() {
    const { ctx, canvas } = this;
    const s = canvas.height / this.H;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "rgba(255,255,255,0.07)";
    const dot = Math.max(2, Math.round(s / 15));
    for (let y = 0; y < this.H; y++) for (let x = 0; x < this.W; x++) ctx.fillRect(x * s + (s - dot) / 2, y * s + (s - dot) / 2, dot, dot);
    for (let y = 0; y < this.H; y++) for (let x = 0; x < this.W; x++) if (this.grid[y][x]) drawBlock(ctx, x * s, y * s, s, s, this.grid[y][x], this.skin);
    const p = this.piece;
    for (const [cx, cy] of p.cells) if (p.y + cy >= 0) drawBlock(ctx, (p.x + cx) * s, (p.y + cy) * s, s, s, p.k, this.skin);
  }
}

function shapes(k) {
  const out = [];
  let cells = PIECES[k];
  for (let rot = 0; rot < 4; rot++) {
    const minX = Math.min(...cells.map((c) => c[0]));
    const minY = Math.min(...cells.map((c) => c[1]));
    const norm = cells.map(([x, y]) => [x - minX, y - minY]);
    const key = norm.map((c) => c.join()).sort().join(";");
    if (!out.some((o) => o.key === key)) out.push({ key, cells: norm });
    cells = cells.map(([x, y]) => [2 - y, x]);
  }
  return out;
}

const SHAPES = PIECES.map((_, k) => shapes(k));

export class Showcase {
  constructor(canvas, skin) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.skin = skin;
    this.W = 10;
    this.H = 20;
    this.bag = [];
    this.reset();
    this.timer = setInterval(() => this.step(), 70);
    this.draw();
  }

  stop() {
    clearInterval(this.timer);
  }

  take() {
    if (!this.bag.length) {
      this.bag = [0, 1, 2, 3, 4, 5, 6];
      for (let i = 6; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [this.bag[i], this.bag[j]] = [this.bag[j], this.bag[i]];
      }
    }
    return this.bag.pop();
  }

  reset() {
    this.grid = Array.from({ length: this.H }, () => new Array(this.W).fill(0));
    this.well = Math.random() < 0.5 ? 0 : this.W - 1;
    for (let i = 0; i < 2; i++) this.garbage();
    this.bag = [];
    this.flash = null;
    for (let n = 0; n < 14; n++) this.place(this.take(), true);
    for (let n = 0; n < 2; n++) {
      const x = 1 + Math.floor(Math.random() * (this.W - 2));
      const y = this.surface(x);
      if (y < this.H - 3 && x !== this.well) this.grid[y + 1][x] = 0;
    }
    this.next = Array.from({ length: 5 }, () => this.take());
    this.hold = this.take();
    this.spawn();
  }

  garbage() {
    this.grid.shift();
    this.grid.push(Array.from({ length: this.W }, (_, x) => (x === this.well ? 0 : 8)));
  }

  surface(x) {
    let y = 0;
    while (y < this.H && !this.grid[y][x]) y++;
    return y;
  }

  height() {
    const top = this.grid.findIndex((row) => row.some((v) => v));
    return top < 0 ? 0 : this.H - top;
  }

  best(k, build) {
    let best = null;
    for (const { cells } of SHAPES[k]) {
      const w = Math.max(...cells.map((c) => c[0])) + 1;
      for (let x = 0; x + w <= this.W; x++) {
        if (build && cells.some(([cx]) => x + cx === this.well)) continue;
        let y = 0;
        if (!this.fits(cells, x, 0)) continue;
        while (this.fits(cells, x, y + 1)) y++;
        const score = this.evaluate(cells, x, y, build);
        if (!best || score > best.score) best = { cells, x, y, score };
      }
    }
    return best;
  }

  place(k, build) {
    const b = this.best(k, build);
    if (b) for (const [cx, cy] of b.cells) this.grid[b.y + cy][b.x + cx] = k + 1;
  }

  evaluate(cells, x, y, build) {
    const g = this.grid.map((r) => r.slice());
    for (const [cx, cy] of cells) g[y + cy][x + cx] = 1;
    let holes = 0;
    let height = 0;
    let bump = 0;
    let prev = -1;
    for (let c = 0; c < this.W; c++) {
      let top = this.H;
      for (let r = 0; r < this.H; r++) {
        if (g[r][c]) top = Math.min(top, r);
        else if (top < r) holes++;
      }
      if (c !== this.well) {
        height += this.H - top;
        if (prev >= 0) bump += Math.abs(prev - top);
        prev = top;
      }
    }
    const full = g.filter((row) => row.every((v) => v)).length;
    const wellUsed = cells.some(([cx]) => x + cx === this.well) && full < 2 ? 6 : 0;
    return full * (build ? -50 : 9) - holes * 7 - height * 0.3 - bump * 0.6 - wellUsed + Math.random() * (build ? 4 : 1.5);
  }

  fits(cells, x, y) {
    return cells.every(([cx, cy]) => {
      const gx = x + cx;
      const gy = y + cy;
      return gx >= 0 && gx < this.W && gy < this.H && (gy < 0 || !this.grid[gy][gx]);
    });
  }

  spawn() {
    let k = this.next.shift();
    this.next.push(this.take());
    let b = this.best(k, false);
    const alt = this.best(this.hold, false);
    if (alt && (!b || alt.score > b.score + 2)) {
      [k, this.hold] = [this.hold, k];
      b = alt;
    }
    if (!b) return this.reset();
    this.piece = { k: k + 1, cells: b.cells, x: 3, y: -1, tx: b.x };
  }

  drop(p) {
    let y = p.y;
    while (this.fits(p.cells, p.x, y + 1)) y++;
    return y;
  }

  step() {
    if (this.paused || document.hidden || !this.canvas.isConnected) return;
    if (this.flash) {
      if (--this.flash.t <= 0) {
        this.grid = this.grid.filter((_, y) => !this.flash.rows.includes(y));
        while (this.grid.length < this.H) this.grid.unshift(new Array(this.W).fill(0));
        this.flash = null;
        this.after();
      }
      return this.draw();
    }
    const p = this.piece;
    if (p.x !== p.tx && this.fits(p.cells, p.x + Math.sign(p.tx - p.x), p.y)) p.x += Math.sign(p.tx - p.x);
    else if (this.fits(p.cells, p.x, p.y + 1)) p.y++;
    else {
      for (const [cx, cy] of p.cells) if (p.y + cy >= 0) this.grid[p.y + cy][p.x + cx] = p.k;
      const rows = [];
      this.grid.forEach((row, y) => row.every((v) => v) && rows.push(y));
      if (rows.length) this.flash = { rows, t: 5 };
      else this.after();
    }
    this.draw();
  }

  after() {
    if (this.height() > 14) return this.reset();
    while (this.height() < 8) this.garbage();
    this.spawn();
  }

  draw() {
    const { ctx, canvas, W, H } = this;
    const s = Math.min(canvas.height / H, canvas.width / (W + 4.4));
    const bw = W * s;
    const bh = H * s;
    const y0 = canvas.height - bh;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "rgba(0,0,0,0.5)";
    ctx.fillRect(0, y0, bw, bh);
    ctx.strokeStyle = "#33373e";
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, y0 + 0.5, bw - 1, bh - 1);
    ctx.fillStyle = "rgba(255,255,255,0.07)";
    const dot = Math.max(2, Math.round(s / 15));
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) ctx.fillRect(x * s + (s - dot) / 2, y0 + y * s + (s - dot) / 2, dot, dot);
    for (let y = 0; y < H; y++) {
      const lit = this.flash?.rows.includes(y);
      for (let x = 0; x < W; x++) if (this.grid[y][x]) drawBlock(ctx, x * s, y0 + y * s, s, s, this.grid[y][x], this.skin);
      if (lit) {
        ctx.fillStyle = `rgba(255,255,255,${0.25 + 0.13 * this.flash.t})`;
        ctx.fillRect(0, y0 + y * s, bw, s);
      }
    }
    const p = this.piece;
    if (p && !this.flash) {
      const gy = this.drop(p);
      for (const [cx, cy] of p.cells) if (gy + cy >= 0) drawBlock(ctx, (p.x + cx) * s, y0 + (gy + cy) * s, s, s, p.k, this.skin, true);
      for (const [cx, cy] of p.cells) if (p.y + cy >= 0) drawBlock(ctx, (p.x + cx) * s, y0 + (p.y + cy) * s, s, s, p.k, this.skin);
    }
    const qx = bw + s * 0.6;
    const size = s * 0.8;
    ctx.fillStyle = "#8d9098";
    ctx.font = `600 ${Math.max(9, Math.round(s * 0.55))}px "JetBrains Mono", monospace`;
    ctx.textBaseline = "top";
    ctx.fillText("NEXT", qx, y0);
    this.next.forEach((k, i) => this.mini(k, qx, y0 + s * 1.1 + i * s * 2.1, size));
    const hy = y0 + s * 12.4;
    ctx.fillStyle = "#8d9098";
    ctx.fillText("HOLD", qx, hy);
    this.mini(this.hold, qx, hy + s * 1.1, size);
  }

  mini(k, x, y, size) {
    const cells = SHAPES[k][0].cells;
    const w = Math.max(...cells.map((c) => c[0])) + 1;
    const h = Math.max(...cells.map((c) => c[1])) + 1;
    const ox = x + ((4 - w) * size) / 2;
    const oy = y + ((2 - h) * size) / 2;
    for (const [cx, cy] of cells) drawBlock(this.ctx, ox + cx * size, oy + cy * size, size, size, k + 1, this.skin);
  }
}
