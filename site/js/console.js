import { drawBlock } from "./blocks.js";
import { files } from "./store.js";

const NS = "http://www.w3.org/2000/svg";
const KEYS = ["sprint", "blitz", "cheese100", "zen", "versus"];

const ICONS = {
  versus: "M6 8l9 8-9 8M26 8l-9 8 9 8M3 28h26",
  sprint: "M7 28V4M7 5h17l-4 5 4 5H7M12 20h12M16 24h8",
  blitz: "M18 3L7 18h8l-2 11 12-16h-8l3-10z",
  cheese: "M4 8h24M4 14h9m6 0h9M4 20h17m4 0h3M4 26h3m4 0h17",
  zen: "M16 4a12 12 0 1 0 12 12M16 10a6 6 0 1 0 6 6",
  settings: "M13 3h6l1 4 4 2 4-2 3 5-3 3v4l3 3-3 5-4-2-4 2-1 4h-6l-1-4-4-2-4 2-3-5 3-3v-4l-3-3 3-5 4 2 4-2zM12 12h8v8h-8z",
  controls: "M5 10h22l3 14-6 2-4-6h-8l-4 6-6-2zM10 13v6M7 16h6M21 14h2M24 17h2",
  skins: "M4 4h10v10H4zM18 4h10v10H18zM4 18h10v10H4zM18 18h10v10H18z",
  sound: "M4 12h6l8-7v22l-8-7H4zM22 11l3 5-3 5M26 7l4 9-4 9",
  replays: "M6 16a10 10 0 1 0 3-7M5 4v6h6M16 10v7l5 3",
  scoring: "M5 28V18h5v10M13 28V8h5v20M21 28V13h5v15M3 28h26",
  lan: "M13 4h6v6h-6zM4 22h6v6H4zM22 22h6v6h-6zM16 10v6M7 22v-6h18v6",
  about: "M16 3l13 13-13 13L3 16zM16 13v9M16 9v1",
};

export function icon(name, cls = "ico") {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 32 32");
  svg.setAttribute("class", cls);
  svg.setAttribute("aria-hidden", "true");
  const p = document.createElementNS(NS, "path");
  p.setAttribute("d", ICONS[name]);
  svg.append(p);
  return svg;
}

export async function modeRecords() {
  const out = Object.fromEntries(KEYS.map((k) => [k, { runs: 0, last: "" }]));
  let keys = [];
  try {
    keys = (await files.keys("replays")).sort();
  } catch {
    return out;
  }
  const latest = {};
  for (const key of keys) {
    const mode = key.slice(key.indexOf("-") + 1);
    if (!out[mode]) continue;
    out[mode].runs += 1;
    latest[mode] = key;
  }
  for (const [mode, key] of Object.entries(latest)) {
    const text = await files.get("replays", key);
    out[mode].last = text?.match(/^meta result (.*)$/m)?.[1]?.split(" · ")[0] ?? "";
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
    if (document.hidden || !this.canvas.isConnected) return;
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
    for (let y = 0; y < this.H; y++) for (let x = 0; x < this.W; x++) ctx.fillRect(x * s + s / 2 - 1, y * s + s / 2 - 1, 2, 2);
    for (let y = 0; y < this.H; y++) for (let x = 0; x < this.W; x++) if (this.grid[y][x]) drawBlock(ctx, x * s, y * s, s, s, this.grid[y][x], this.skin);
    const p = this.piece;
    for (const [cx, cy] of p.cells) if (p.y + cy >= 0) drawBlock(ctx, (p.x + cx) * s, (p.y + cy) * s, s, s, p.k, this.skin);
  }
}
