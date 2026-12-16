const SHAKE_MS = 240;
const LIFE_MS = 650;
const GRAVITY = 38;
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export class BoardFx {
  constructor() {
    this.parts = [];
    this.rings = [];
    this.bands = [];
    this.shake = { at: -1e9, amp: 0, kick: 0 };
  }

  get busy() {
    return this.parts.length > 0 || this.rings.length > 0 || this.bands.length > 0;
  }

  hit(lines, opts, now) {
    if (!opts.shake || reduced() || lines <= 0) return;
    const amp = Math.min(7, 1.5 + lines * 0.8);
    if (now - this.shake.at < 120 && this.shake.amp >= amp) return;
    this.shake = { at: now, amp, kick: -amp * 0.6 };
  }

  burst(ev, rows, before, after, W, colors, opts, now) {
    const lines = ev.lines ?? rows.length;
    const spin = ev.spin && ev.spin !== "none";
    const mini = ev.spin === "mini";
    const quad = lines >= 4;
    const calm = reduced();
    let amp = [0, 2, 3, 5, 8][Math.min(4, lines)] + (spin ? (mini ? 1 : 2) : 0) + (ev.all_clear ? 4 : 0) + Math.min(3, Math.floor((ev.combo ?? 0) / 3));
    if (opts.shake && !calm && amp > 0) this.shake = { at: now, amp, kick: quad || ev.all_clear ? amp * 0.8 : 0 };
    if (!opts.effects) return;
    const pieceColor = colors[ev.piece] ?? "#ffffff";
    const density = calm ? 0.35 : 1;
    for (const r of rows) {
      for (let x = 0; x < W; x++) {
        const c = before[r * W + x] & 0x0f;
        const color = c ? colors[c] ?? "#ffffff" : "#ffffff";
        const n = Math.round((quad ? 4 : 2) * density + Math.random());
        for (let k = 0; k < n; k++) this.spark(x + Math.random(), r + Math.random(), Math.random() < 0.18 ? "#ffffff" : color, quad ? 1.6 : 1, now);
      }
    }
    if (quad) {
      for (const r of rows) this.bands.push({ row: r, at: now, color: pieceColor, streak: Math.random() < 0.5 ? 1 : -1 });
    }
    if (spin) {
      let cx, cy;
      if (rows.length) {
        cx = W / 2;
        cy = rows.reduce((a, b) => a + b, 0) / rows.length + 0.5;
        const cells = placed(before, after, W, ev.piece);
        if (cells.length) cx = cells.reduce((a, [x]) => a + x, 0) / cells.length + 0.5;
      } else {
        const cells = placed(before, after, W, ev.piece);
        if (!cells.length) return;
        cx = cells.reduce((a, [x]) => a + x, 0) / cells.length + 0.5;
        cy = cells.reduce((a, [, y]) => a + y, 0) / cells.length + 0.5;
      }
      const n = Math.round((mini ? 14 : 30) * density);
      for (let k = 0; k < n; k++) {
        const a = (k / n) * Math.PI * 2 + Math.random() * 0.4;
        const v = (mini ? 6 : 10) + Math.random() * (mini ? 4 : 8);
        this.parts.push({ x: cx, y: cy, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 3, at: now, life: LIFE_MS * (0.7 + Math.random() * 0.5), color: Math.random() < 0.25 ? "#ffffff" : pieceColor, size: 0.22 + Math.random() * 0.14, g: 0.35 });
      }
      this.rings.push({ x: cx, y: cy, at: now, color: pieceColor, size: mini ? 2.2 : 3.6 });
    }
  }

  spark(x, y, color, power, now) {
    const side = Math.random() < 0.5 ? -1 : 1;
    this.parts.push({
      x, y,
      vx: side * (2 + Math.random() * 9) * power,
      vy: -(3 + Math.random() * 9) * power,
      at: now,
      life: LIFE_MS * (0.6 + Math.random() * 0.6),
      color,
      size: 0.2 + Math.random() * 0.15,
      g: 1,
    });
  }

  offset(now) {
    const t = now - this.shake.at;
    if (t >= SHAKE_MS || !this.shake.amp) return [0, 0];
    const k = 1 - t / SHAKE_MS;
    const d = this.shake.amp * k * k;
    const kick = this.shake.kick * Math.max(0, 1 - t / 90);
    return [Math.round(Math.sin(t * 0.21) * d), Math.round(Math.cos(t * 0.17) * d * 0.6 + kick)];
  }

  shaking(now) {
    return now - this.shake.at < SHAKE_MS;
  }

  draw(ctx, f, above, W, now) {
    const cell = f.cell;
    const px = (x) => f.x + x * cell;
    const py = (y) => f.y + (y - above) * cell;
    this.bands = this.bands.filter((b) => now - b.at < 420);
    for (const b of this.bands) {
      const t = (now - b.at) / 420;
      const y = py(b.row);
      ctx.globalAlpha = (1 - t) * 0.85;
      ctx.fillStyle = t < 0.25 ? "#ffffff" : b.color;
      const grow = cell * 0.5 * t;
      ctx.fillRect(f.x - grow, y - grow / 2, W * cell + grow * 2, cell + grow);
      ctx.globalAlpha = 1 - t;
      ctx.fillStyle = "#ffffff";
      const sx = b.streak > 0 ? f.x + W * cell * t * 1.4 - cell * 2 : f.x + W * cell * (1 - t * 1.4);
      ctx.fillRect(Math.round(sx), Math.round(y + cell * 0.4), Math.round(cell * 2.5), Math.max(1, Math.round(cell * 0.18)));
    }
    this.rings = this.rings.filter((r) => now - r.at < 520);
    for (const r of this.rings) {
      const t = (now - r.at) / 520;
      const half = (0.6 + r.size * Math.sqrt(t)) * cell;
      const cx = px(r.x);
      const cy = py(r.y);
      const lw = Math.max(1, Math.round(cell * 0.2 * (1 - t)));
      ctx.globalAlpha = 1 - t;
      ctx.strokeStyle = r.color;
      ctx.lineWidth = lw;
      ctx.strokeRect(Math.round(cx - half), Math.round(cy - half), Math.round(half * 2), Math.round(half * 2));
      ctx.fillStyle = "#ffffff";
      const d = half * 1.35;
      const s = Math.max(2, Math.round(cell * 0.26));
      for (const [dx, dy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
        for (let j = 0; j < 3; j++) {
          const q = d - j * s * 1.2;
          if (q > 0) ctx.fillRect(Math.round(cx + dx * q - s / 2), Math.round(cy + dy * q - s / 2), s, s);
        }
      }
    }
    ctx.lineWidth = 1;
    const alive = [];
    for (const p of this.parts) {
      const t = (now - p.at) / p.life;
      if (t >= 1) continue;
      alive.push(p);
      const sec = (now - p.at) / 1000;
      const x = p.x + p.vx * sec;
      const y = p.y + p.vy * sec + 0.5 * GRAVITY * p.g * sec * sec;
      const s = Math.max(1, Math.round(p.size * cell * (1 - t * 0.5)));
      ctx.globalAlpha = t < 0.7 ? 1 : (1 - t) / 0.3;
      ctx.fillStyle = p.color;
      ctx.fillRect(Math.round(px(x) - s / 2), Math.round(py(y) - s / 2), s, s);
    }
    this.parts = alive;
    ctx.globalAlpha = 1;
  }
}

function placed(before, after, W, piece) {
  const cells = [];
  for (let i = 0; i < after.length; i++) {
    const c = after[i];
    if (c && !(c & 0x40) && (c & 0x0f) === piece && (before[i] & 0x0f) !== piece) cells.push([i % W, Math.floor(i / W)]);
  }
  if (!cells.length) return cells;
  const low = Math.max(...cells.map(([, y]) => y));
  return cells.filter(([, y]) => low - y <= 3);
}
