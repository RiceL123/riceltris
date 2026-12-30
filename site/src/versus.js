// The announcement before a versus game: through the countdown a bar across the middle of the screen says who plays whom,
// you on the left and the other side on the right, with the count on a tile of the accent between them. It is cut as the
// menu's cards are, in their colours: slanted slabs in the dark theme, one white and one dark; in the light one rounded,
// one of paper and one black. The bar is gone again before the count is, so GO lands on a clear board.

const DISPLAY = '"Barlow Condensed", "Arial Narrow", sans-serif';
// The sides slide out from behind the tile at the start of the count, and back this long before it ends.
const IN_MS = 260;
const OUT_MS = 200;
export const CLEAR_MS = 120;
// Each number comes in a little large.
const POP_MS = 160;
const STEP_MS = 700;
// The bar's length, and the tile's width and height, in heights of the bar; and how far the dark theme's ends lean.
const LONG = 7.6;
const TILE = [1.12, 1.36];
const LEAN = 0.3;

const clamp = (v) => Math.max(0, Math.min(1, v));
const easeOut = (p) => 1 - (1 - p) ** 3;

/** What there is to say of how Cold Clear is set up: its pace, and what is not as it comes. */
function tuning(settings) {
  const out = ["BOT", settings.bot_turn_based ? "TURN-BASED" : `${settings.bot_pps.toFixed(1)} PPS`];
  if (settings.bot_think > 0) out.push(`THINKS ${settings.bot_think} MS`);
  if (Object.keys(settings.bot_params || {}).length) out.push("TUNED");
  return out.join(" · ");
}

/** Who is on each side, for `opps` the game's opponents: { me: [name, what under it], them: [name, what under it] }. */
export function sidesFor(app, opps) {
  const me = [(app.settings.name || "").trim().toUpperCase() || "YOU", "PLAYER"];
  if (opps.length === 1 && opps[0].bot) return { me, them: ["COLD CLEAR", tuning(app.settings)] };
  const info = app.net?.info;
  const teams = info?.mode?.kind === "teams";
  const named = (o) => `${teams && o.team !== undefined ? `T${o.team + 1} ` : ""}${o.name}`.toUpperCase();
  if (opps.length === 1) return { me, them: [named(opps[0]), "OPPONENT"] };
  const more = opps.length > 3 ? ` +${opps.length - 3}` : "";
  return { me, them: [`${opps.length} PLAYERS`, opps.slice(0, 3).map(named).join(" · ") + more] };
}

/**
 * Draws the announcement with `game`, the game's screen, over a screen `w` by `h` CSS pixels, `t` ms into a count of
 * `total` ms. `count` is the number counting down; `C` the game's colours; `light` the theme; `calm` drops the motion for
 * fades; `top` and `bottom` how much of the screen's top and bottom to keep the bar off, for what lies over the canvas.
 */
export function drawVersus(game, { w, h, t, total, count, sides, C, light, calm, top: over = 0, bottom: under = 0 }) {
  if (t < 0 || t >= total - CLEAR_MS) return;
  const { ctx } = game;
  const shut = clamp((t - (total - CLEAR_MS - OUT_MS)) / OUT_MS);
  const open = easeOut(clamp(t / IN_MS)) * (1 - shut ** 3);
  const room = h - over - under;
  const bar = Math.round(Math.max(64, Math.min(150, room * 0.2, (w - 24) / 6.2)));
  const cx = w / 2;
  const cy = over + room / 2;
  const [tw, th] = TILE.map((v) => v * bar);
  const lean = light ? 0 : LEAN * bar;
  const long = Math.min(w - 16 - lean, bar * LONG);

  ctx.save();
  ctx.globalAlpha = calm ? open : clamp(open * 2);
  // The game behind, dimmed to its ground.
  ctx.fillStyle = light ? "rgba(201, 199, 192, 0.72)" : "rgba(13, 14, 16, 0.72)";
  ctx.fillRect(0, 0, w, h);
  for (const [side, [name, what]] of [[-1, sides.me], [1, sides.them]]) {
    const mine = side < 0;
    const reach = (long / 2) * (calm ? 1 : open);
    const [x0, x1] = mine ? [cx - reach, cx] : [cx, cx + reach];
    ctx.save();
    slab(ctx, x0, cy - bar / 2, x1 - x0, bar, lean, light && bar * 0.22);
    if (light && mine) game.paper();
    else {
      ctx.fillStyle = mine ? DARK_CARD : light ? "#000" : C.panel;
      ctx.fill();
    }
    if (!light && !mine) {
      ctx.strokeStyle = C.line;
      ctx.lineWidth = 1;
      ctx.stroke();
    }
    ctx.clip();
    // Toward the tile, moving with the side's outer end.
    const inner = tw / 2 + bar * 0.24;
    const wide = long / 2 - inner - bar * (light ? 0.24 : 0.36);
    const off = (long / 2 - reach) * -side;
    const x = cx + side * inner + off;
    ctx.textAlign = mine ? "right" : "left";
    ctx.textBaseline = "alphabetic";
    fit(ctx, name, x, cy + bar * 0.13, wide, bar * 0.52, 700, 0.01, mine ? C.ink : LIGHT_WORD);
    fit(ctx, what, x, cy + bar * 0.35, wide, Math.max(11, bar * 0.15), 600, 0.1, mine ? "rgba(18, 19, 22, 0.66)" : "#a3a19a");
    ctx.restore();
  }
  const pop = calm ? 0 : 1 - clamp((t % STEP_MS) / POP_MS);
  drawCount(ctx, { x: cx, y: cy, h: th * (1 + 0.08 * pop), count, C, light });
  ctx.restore();
}

// The menu's cards, and words on black.
const DARK_CARD = "#e3e2dc";
const LIGHT_WORD = "#f4f3ee";

/** The path of a slab: leaning by `lean` from its foot to its head, or its corners rounded by `r`. */
function slab(ctx, x, y, w, h, lean, r) {
  ctx.beginPath();
  if (r) {
    ctx.roundRect(x, y, w, h, r);
    return;
  }
  ctx.moveTo(x + lean / 2, y);
  ctx.lineTo(x + w + lean / 2, y);
  ctx.lineTo(x + w - lean / 2, y + h);
  ctx.lineTo(x - lean / 2, y + h);
  ctx.closePath();
}

/** Sets `text` at (x, y) in `size`, or smaller to be no wider than `room`. */
function fit(ctx, text, x, y, room, size, weight, tracking, color) {
  const set = (px) => {
    ctx.font = `${weight} ${px}px ${DISPLAY}`;
    ctx.letterSpacing = `${(px * tracking).toFixed(1)}px`;
  };
  set(size);
  const wide = ctx.measureText(text).width;
  if (wide > room) set((size * room) / wide);
  ctx.fillStyle = color;
  ctx.fillText(text, x, y, room);
}

/** Draws the number counting down on its tile, `h` tall, in the middle of (x, y): on a board, and in the announcement. */
export function drawCount(ctx, { x, y, h, count, C, light }) {
  const w = (h * TILE[0]) / TILE[1];
  slab(ctx, x - w / 2, y - h / 2, w, h, light ? 0 : LEAN * h, light && h * 0.2);
  ctx.fillStyle = C.accent;
  ctx.fill();
  ctx.font = `700 ${h * 0.92}px ${DISPLAY}`;
  ctx.letterSpacing = "0px";
  ctx.fillStyle = C.onAccent;
  inkCentered(ctx, String(count), x, y);
}

/** Sets `text` with the middle of its ink, not of its line, at (x, y): a digit's ink sits off its line's middle. */
export function inkCentered(ctx, text, x = 0, y = 0) {
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  const m = ctx.measureText(text);
  const dx = (m.actualBoundingBoxLeft - m.actualBoundingBoxRight) / 2;
  const dy = (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
  ctx.fillText(text, x + dx, y + dy);
}
