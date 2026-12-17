import { drawBlock } from "./blocks.js";

const W = 10;
const H = 20;
const KINDS = { I: 1, J: 2, L: 3, O: 4, S: 5, T: 6, Z: 7, "#": 8 };
export const BASE = ["SS##.####Z", "#####.####"];
const RIVAL = ["..T.......", ".TTT...OO.", "LLLSS..OOJ", "L#SSZZ.JJJ", "####ZZ.###"];
const HOLE = 6;
const PLACE_MS = 800;
const FLASH_MS = 360;
const CLEAR_MS = 220;
const ROW_MS = 70;
const REST_MS = 2000;

// How each clear looks just before it: the stack, with * where the piece goes. The stacks are real setups, and every
// piece gets in by moves the game allows. The minis are Neo T-spins (polymers), and the triple is a Lucy.
export const PLAYS = {
  Single: ["J", ["..TT......", "#######.**", "Z#######*S", "S#######*."]],
  Double: ["O", ["########**", "########**"]],
  Triple: ["J", ["########**", "########*#", "########*#"]],
  Quad: ["I", ["#########*", "#########*", "#########*", "#########*"]],
  "T-Spin Single": ["T", [".LLL......", "#L#***##..", "####*#####"]],
  "T-Spin Double": ["T", [".LLL......", "#L#***####", "####*#####"]],
  "T-Spin Triple": ["T", ["JJ........", "J.........", "J*########", "#**#######", "#*########"]],
  "T-Spin Mini Single": ["T", [".LLL......", ".L........", "#OO*......", "#OO**###..", "###*######"]],
  "T-Spin Mini Double": ["T", [".LLL......", ".L........", "#OO*......", "#OO**#####", "###*######"]],
  "Other spin Single": ["S", ["##LLL**...", "##L#**####"]],
  "Other spin Double": ["Z", ["###**JJJ##", "####**#J##"]],
  "Other spin Triple": ["Z", ["......T...", "######TT*J", "######T**J", "#######*JJ"]],
  "All clear": ["O", ["########**", "########**"], true],
};
PLAYS["Back-to-back"] = PLAYS.Quad;

// Where each spin is just before the turn that puts it in, as [x, rows below the top of the setup].
export const TURNS = {
  "T-Spin Single": [[5, 1], [4, 0], [4, 1], [4, 2]],
  "T-Spin Double": [[5, 1], [4, 0], [4, 1], [4, 2]],
  "T-Spin Triple": [[2, 0], [1, 1], [2, 1], [3, 1]],
  "T-Spin Mini Single": [[2, 1], [3, 1], [4, 1], [3, 2]],
  "T-Spin Mini Double": [[2, 1], [3, 1], [4, 1], [3, 2]],
  "Other spin Single": [[4, -2], [4, -1], [5, -1], [5, 0]],
  "Other spin Double": [[5, -2], [4, -1], [5, -1], [4, 0]],
  "Other spin Triple": [[6, -1], [7, -1], [7, 0], [8, 0]],
};

function grid(rows) {
  const out = Array.from({ length: H - rows.length }, () => new Array(W).fill(0));
  for (const r of rows) out.push([...r].map((c) => KINDS[c] ?? 0));
  return out;
}

// Plays one clear over and over: the piece goes in, the lines go, and the garbage comes up on the other board.
export class Lesson {
  constructor(mine, theirs, skin) {
    this.boards = [mine, theirs];
    this.skin = skin;
    this.timer = 0;
  }

  show(name, sent) {
    const [piece, rows, bare] = PLAYS[name] ?? PLAYS.Double;
    const all = bare ? rows : [...rows, ...BASE];
    this.piece = KINDS[piece];
    this.start = grid(all);
    this.cells = [];
    all.forEach((r, i) => [...r].forEach((c, x) => { if (c === "*") this.cells.push([x, H - all.length + i]); }));
    this.before = (TURNS[name] ?? []).map(([x, y]) => [x, H - all.length + y]);
    this.sent = sent;
    this.play();
  }

  stop() {
    clearTimeout(this.timer);
  }

  async play() {
    this.stop();
    const run = (this.run = {});
    const wait = (ms) => new Promise((done) => { this.timer = setTimeout(() => this.run === run && done(), ms); });
    for (;;) {
      this.grid = this.start.map((r) => r.slice());
      this.rival = grid(RIVAL);
      this.ghost = this.falling = true;
      this.lit = [];
      this.draw();
      await wait(PLACE_MS);
      this.ghost = this.falling = false;
      for (const [x, y] of this.cells) this.grid[y][x] = this.piece;
      this.draw();
      await wait(FLASH_MS);
      this.grid.forEach((r, y) => { if (r.every(Boolean)) this.lit.push(y); });
      this.draw();
      await wait(CLEAR_MS);
      this.grid = this.grid.filter((_, y) => !this.lit.includes(y));
      while (this.grid.length < H) this.grid.unshift(new Array(W).fill(0));
      this.lit = [];
      this.draw();
      for (let i = 0; i < this.sent; i++) {
        await wait(ROW_MS);
        this.rival.shift();
        this.rival.push(Array.from({ length: W }, (_, x) => (x === HOLE ? 0 : KINDS["#"])));
        this.draw();
      }
      await wait(REST_MS);
    }
  }

  draw() {
    this.paint(this.boards[0], this.grid, true);
    this.paint(this.boards[1], this.rival, false);
  }

  paint(canvas, rows, mine) {
    const ctx = canvas.getContext("2d");
    const s = canvas.height / H;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "rgba(255,255,255,0.07)";
    const dot = Math.max(2, Math.round(s / 15));
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) ctx.fillRect(x * s + (s - dot) / 2, y * s + (s - dot) / 2, dot, dot);
    rows.forEach((r, y) => r.forEach((k, x) => { if (k) drawBlock(ctx, x * s, y * s, s, s, k, this.skin); }));
    if (!mine) return;
    if (this.ghost) for (const [x, y] of this.cells) drawBlock(ctx, x * s, y * s, s, s, this.piece, this.skin, true);
    if (this.falling) for (const [x, y] of this.before) drawBlock(ctx, x * s, y * s, s, s, this.piece, this.skin);
    ctx.fillStyle = "rgba(255,255,255,0.8)";
    for (const y of this.lit) ctx.fillRect(0, y * s, canvas.width, s);
  }
}
