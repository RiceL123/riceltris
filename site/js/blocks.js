export function shade(hex, amount) {
  const n = parseInt(hex.slice(1), 16);
  const f = (c) => Math.max(0, Math.min(255, Math.round(amount > 0 ? c + (255 - c) * amount : c * (1 + amount))));
  return `rgb(${f(n >> 16)},${f((n >> 8) & 255)},${f(n & 255)})`;
}

export function alpha(hex, a) {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`;
}

export function drawBlock(ctx, x, y, w, h, k, skin, ghost = false, dim = false) {
  if (skin.image) {
    const idx = ghost && skin.rects[0] ? 0 : k;
    const r = skin.rects[idx];
    if (r) {
      ctx.globalAlpha = ghost && idx !== 0 ? 0.3 : dim ? 0.45 : 1;
      ctx.drawImage(skin.image, r[0], r[1], r[2], r[2], x, y, w, h);
      ctx.globalAlpha = 1;
      return;
    }
  }
  const col = dim ? skin.colors[8] : skin.colors[k];
  if (ghost) {
    const inset = Math.max(1, Math.round(w * 0.12));
    ctx.strokeStyle = alpha(col, 0.38);
    ctx.lineWidth = Math.max(1, Math.round(w * 0.06));
    ctx.strokeRect(x + inset + 0.5, y + inset + 0.5, w - 2 * inset - 1, h - 2 * inset - 1);
    return;
  }
  const e = Math.max(1, Math.round(w * 0.16));
  switch (skin.style) {
    case "flat":
      ctx.fillStyle = col;
      ctx.fillRect(x, y, w, h);
      break;
    case "glossy":
      ctx.fillStyle = col;
      ctx.fillRect(x + 1, y + 1, w - 2, h - 2);
      ctx.fillStyle = shade(col, 0.22);
      ctx.fillRect(x + 1, y + 1, w - 2, Math.round(h * 0.2));
      ctx.fillStyle = shade(col, -0.18);
      ctx.fillRect(x + 1, y + h - 1 - Math.round(h * 0.18), w - 2, Math.round(h * 0.18));
      break;
    case "bevel":
      ctx.fillStyle = col;
      ctx.fillRect(x, y, w, h);
      ctx.fillStyle = shade(col, 0.3);
      ctx.fillRect(x, y, w, e);
      ctx.fillRect(x, y, e, h);
      ctx.fillStyle = shade(col, -0.3);
      ctx.fillRect(x, y + h - e, w, e);
      ctx.fillRect(x + w - e, y, e, h);
      break;
    case "outline":
      ctx.fillStyle = alpha(col, 0.16);
      ctx.fillRect(x, y, w, h);
      ctx.strokeStyle = col;
      ctx.lineWidth = e;
      ctx.strokeRect(x + e / 2 + 1, y + e / 2 + 1, w - e - 2, h - e - 2);
      break;
    case "neon":
      ctx.fillStyle = alpha(col, 0.12);
      ctx.fillRect(x, y, w, h);
      ctx.strokeStyle = shade(col, 0.25);
      ctx.lineWidth = Math.max(1, e * 0.7);
      ctx.strokeRect(x + e, y + e, w - 2 * e, h - 2 * e);
      ctx.strokeStyle = alpha(col, 0.35);
      ctx.strokeRect(x + 1, y + 1, w - 2, h - 2);
      break;
    case "gem": {
      ctx.fillStyle = shade(col, -0.25);
      ctx.fillRect(x, y, w, h);
      ctx.fillStyle = shade(col, 0.25);
      ctx.beginPath();
      ctx.moveTo(x, y); ctx.lineTo(x + w, y); ctx.lineTo(x + w / 2, y + h / 2); ctx.closePath(); ctx.fill();
      const i = Math.round(w * 0.24);
      ctx.fillStyle = col;
      ctx.fillRect(x + i, y + i, w - 2 * i, h - 2 * i);
      break;
    }
    case "rounded": {
      const r = w * 0.3;
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.roundRect(x + 1, y + 1, w - 2, h - 2, r);
      ctx.fill();
      ctx.fillStyle = shade(col, 0.25);
      ctx.fillRect(x + r, y + 1, w - 2 * r, Math.max(1, Math.round(h * 0.1)));
      break;
    }
    default:
      ctx.fillStyle = col;
      ctx.fillRect(x, y, w, h);
  }
}

export function drawPiece(ctx, cells, kind, x, y, size, skin, dim = false) {
  let w = 0;
  let top = Infinity;
  let bottom = 0;
  for (let i = 0; i < cells.length; i += 2) {
    w = Math.max(w, cells[i] + 1);
    top = Math.min(top, cells[i + 1]);
    bottom = Math.max(bottom, cells[i + 1] + 1);
  }
  const ox = x + ((4 - w) * size) / 2;
  const oy = y + ((2 - (bottom - top)) * size) / 2 - top * size;
  for (let i = 0; i < cells.length; i += 2) {
    drawBlock(ctx, ox + cells[i] * size, oy + cells[i + 1] * size, size, size, kind, skin, false, dim);
  }
}

export const BOMB = 0x20;

export function drawBomb(ctx, x, y, w, h, now = 0) {
  const pulse = 0.5 + 0.5 * Math.sin(now / 160);
  ctx.fillStyle = "#1a1b1f";
  ctx.fillRect(x, y, w, h);
  ctx.strokeStyle = "#f5c518";
  ctx.lineWidth = Math.max(1, w * 0.08);
  ctx.strokeRect(x + ctx.lineWidth / 2, y + ctx.lineWidth / 2, w - ctx.lineWidth, h - ctx.lineWidth);
  const cx = x + w / 2;
  const cy = y + h / 2;
  const r = w * (0.24 + 0.06 * pulse);
  ctx.fillStyle = `rgb(${230 + 25 * pulse},${60 + 40 * pulse},40)`;
  ctx.beginPath();
  ctx.moveTo(cx, cy - r);
  ctx.lineTo(cx + r, cy);
  ctx.lineTo(cx, cy + r);
  ctx.lineTo(cx - r, cy);
  ctx.closePath();
  ctx.fill();
}
