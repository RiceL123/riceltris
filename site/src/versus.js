// The announcement before a versus game: through the countdown a band crosses the middle of the screen, cut in two
// along a slanted seam, the player's name on the left plate and the other side's on the right, with "VS" stamped on
// the seam. Against Cold Clear the right plate sums up how it is tuned; in a room it names the others. The plates are
// gone again before the last of the count, so GO lands on a clear board.
// Each theme has a look of its own over the same motion: the dark one a screen, near-black plates lined like a
// monitor, edges and seam that glow; the light one print, paper plates in halftone with a heavy ink outline and a hard
// shadow, the other side's inverted in black, and VS a rubber stamp.

const DARK_FACE = '"Barlow Condensed", "Arial Narrow", sans-serif';
const LIGHT_FACE = '"Anybody", "Arial Black", sans-serif';
const LIGHT_SANS = '"Outfit", system-ui, sans-serif';
const MONO = '"JetBrains Mono", monospace';
// The seam leans this far off upright.
const SLANT = Math.tan((12 * Math.PI) / 180);
// When things happen, in ms from the start of the count: the plates arrive, VS lands, the lines come in one after the
// other, and the plates leave, ending this long before the count does.
const IN_MS = 260;
const VS_AT = 180;
const VS_MS = 240;
const TEXT_AT = 260;
const TEXT_MS = 200;
const STAGGER = 60;
const OUT_MS = 350;
export const CLEAR_MS = 250;
// VS sits this far above the band's middle, and the count this far below, in radii of the VS.
const VS_UP = 0.55;
const COUNT_DOWN = 1.3;

const clamp = (v) => Math.max(0, Math.min(1, v));
const easeOut = (p) => 1 - (1 - p) ** 3;
const easeIn = (p) => p ** 3;
const easeBack = (p) => 1 + 2.4 * (p - 1) ** 3 + 1.4 * (p - 1) ** 2;

/** How Cold Clear is set up, as lines of [what, how]. */
export function botLines(settings, params) {
  const nodes = params.node_limit ?? 0;
  const changed = Object.keys(settings.bot_params || {}).filter((k) => k !== "node_limit").length;
  return [
    ["PACE", settings.bot_turn_based ? "TURN-BASED" : `REAL-TIME · ${settings.bot_pps.toFixed(1)} PPS`],
    ["THINK", `${settings.bot_think} MS`],
    ["SEARCH", nodes <= 0 || nodes >= 1e6 ? "1M" : `${+(nodes / 1000).toFixed(1)}k`],
    ["WEIGHTS", changed ? `CUSTOM · ${changed} CHANGED` : "DEFAULT"],
  ];
}

/**
 * Who is on each side, for `opps` the game's opponents: { me: [label, name, lines], them: [label, name, lines] }, lines
 * being [what, how] pairs (how may be empty).
 */
export function sidesFor(app, opps) {
  const me = ["PLAYER", (app.settings.name || "").trim().toUpperCase() || "YOU", []];
  if (opps.length === 1 && opps[0].bot) {
    let params = {};
    try { params = JSON.parse(app.session.bot_params()); } catch { /* the engine's own defaults */ }
    return { me, them: ["BOT · COLD CLEAR 2", "COLD CLEAR", botLines(app.settings, params)] };
  }
  const info = app.net?.info;
  const teams = info?.mode?.kind === "teams";
  const named = (o) => `${teams && o.team !== undefined ? `T${o.team + 1} ` : ""}${o.name}`.toUpperCase();
  if (opps.length === 1) return { me, them: ["OPPONENT", named(opps[0]), []] };
  const list = opps.slice(0, 4).map((o) => [named(o), ""]);
  if (opps.length > 4) list.push([`+${opps.length - 4} MORE`, ""]);
  return { me, them: [(info?.mode_name || "FREE FOR ALL").toUpperCase(), `${opps.length} PLAYERS`, list] };
}

/** Starts the fonts the light theme's plates are set in loading, so they are there by the time the names come in. */
export function loadFaces(light) {
  if (!document.fonts?.load) return;
  const faces = light ? [`900 40px ${LIGHT_FACE}`, `700 20px ${LIGHT_SANS}`] : [`700 40px ${DARK_FACE}`];
  for (const f of faces) document.fonts.load(f).catch(() => {});
}

/**
 * Draws the announcement on `ctx`, set to CSS pixels, over a screen `w` by `h`, `t` ms into a count of `total` ms.
 * `count` is the number counting down; `C` the game's colours; `light` the theme; `calm` drops the motion for fades;
 * `top` and `bottom` how much of the screen's top and bottom to keep the band off, for what lies over the canvas.
 */
export function drawVersus(ctx, { w, h, t, total, count, sides, C, light, calm, top: over = 0, bottom: under = 0 }) {
  if (t < 0 || t >= total - CLEAR_MS) return;
  const outAt = total - CLEAR_MS - OUT_MS;
  const gone = easeIn(clamp((t - outAt) / OUT_MS));
  const shown = calm ? Math.min(clamp(t / 200), 1 - gone) : 1 - gone * 0.6;
  // The band keeps to the room between `over` and `under`, clear of the touch buttons along the bottom.
  const room = h - over - under;
  const bh = Math.min(Math.max(150, Math.min(h * 0.4, 360, w * 0.42)), room - 16);
  const cy = over + room / 2;
  const top = cy - bh / 2;
  const bot = cy + bh / 2;
  const mid = w / 2;
  const lean = (bh * SLANT) / 2;
  const gap = light ? 5 : 3;
  // How far each plate is from home: in from the side, then back out at the end.
  const away = calm ? 0 : (1 - easeBack(clamp(t / IN_MS))) + gone;
  const reach = mid + lean * 2 + 20;
  const L = -away * reach;
  const R = away * reach;
  // The seam's x at height y.
  const seam = (y) => mid + ((cy - y) / bh) * lean * 2;

  ctx.save();
  ctx.globalAlpha = shown;
  // The game behind, dimmed.
  const dim = calm ? 1 : clamp(t / 200) * (1 - gone);
  ctx.fillStyle = light ? `rgba(201, 199, 192, ${0.72 * dim})` : `rgba(4, 5, 7, ${0.62 * dim})`;
  ctx.fillRect(0, 0, w, h);

  const left = new Path2D();
  left.moveTo(-40 + L, top);
  left.lineTo(seam(top) - gap + L, top);
  left.lineTo(seam(bot) - gap + L, bot);
  left.lineTo(-40 + L, bot);
  left.closePath();
  const right = new Path2D();
  right.moveTo(seam(top) + gap + R, top);
  right.lineTo(w + 40 + R, top);
  right.lineTo(w + 40 + R, bot);
  right.lineTo(seam(bot) + gap + R, bot);
  right.closePath();

  const look = light ? LIGHT_LOOK : DARK_LOOK;
  look.plate(ctx, left, { x0: L, side: -1, top, bot, w, mid, color: C.accent, C, t });
  look.plate(ctx, right, { x0: R, side: 1, top, bot, w, mid, color: C.bad, C, t });
  if (!calm) look.streaks?.(ctx, { left, right, top, bh, w, t, C });

  // The words, toward the seam on each side: right-aligned on the left plate, left-aligned on the right.
  const vsR = bh * 0.25;
  const margin = vsR + bh * 0.12;
  const edge = Math.max(16, w * 0.04);
  const words = (side, [label, name, lines], x0) => {
    const rows = [];
    const nameSize = bh * (lines.length ? 0.22 : 0.3);
    const small = bh * 0.072;
    rows.push({ kind: "label", text: label, size: small * 1.05, h: small * 2 });
    rows.push({ kind: "name", text: name, size: nameSize, h: nameSize * 1.08 });
    if (lines.length) rows.push({ kind: "gap", h: bh * 0.04 });
    const lineSize = Math.min(small, (bh * 0.42) / Math.max(4, lines.length) / 1.45);
    for (const [k, v] of lines) rows.push({ kind: "line", key: k, text: v, size: lineSize, h: lineSize * 1.5 });
    const height = rows.reduce((a, r) => a + r.h, 0);
    let y = cy - height / 2;
    rows.forEach((r, i) => {
      const yMid = y + r.h / 2;
      y += r.h;
      if (r.kind === "gap") return;
      const p = calm ? 1 : easeOut(clamp((t - TEXT_AT - i * STAGGER) / TEXT_MS));
      if (p <= 0) return;
      const x = side < 0 ? seam(yMid) - margin + x0 : seam(yMid) + margin + x0;
      const room = side < 0 ? x - edge - x0 : w - edge - x + x0;
      ctx.save();
      ctx.globalAlpha *= p;
      ctx.translate((1 - p) * 28 * side, 0);
      look.row(ctx, r, { x, y: yMid, room, side, C, color: side < 0 ? C.accent : C.bad });
      ctx.restore();
    });
  };
  ctx.save();
  ctx.clip(left);
  words(-1, sides.me, L);
  ctx.restore();
  ctx.save();
  ctx.clip(right);
  words(1, sides.them, R);
  ctx.restore();

  // VS, stamped on the seam.
  const vp = clamp((t - VS_AT) / VS_MS);
  if (vp > 0) {
    let scale = calm ? 1 : 2.2 - 1.2 * easeBack(vp);
    let alpha = calm ? 1 : clamp(vp * 3);
    scale += gone * 0.8;
    alpha *= 1 - gone;
    const landed = t - VS_AT - VS_MS;
    const jolt = !calm && landed > 0 && landed < 160 ? Math.sin(landed / 14) * (1 - landed / 160) * bh * 0.02 : 0;
    ctx.save();
    ctx.globalAlpha *= alpha;
    ctx.translate(mid + VS_UP * vsR * SLANT + jolt, cy - VS_UP * vsR - jolt * 0.5);
    ctx.scale(scale, scale);
    look.vs(ctx, { r: vsR, C, landed: calm ? 1e9 : landed });
    ctx.restore();
    // The count, under it on the seam, big: it does not zoom in as VS does, only fades with it.
    ctx.save();
    ctx.globalAlpha *= calm ? 1 : clamp(vp * 3) * (1 - gone);
    ctx.translate(mid - COUNT_DOWN * vsR * SLANT, cy + COUNT_DOWN * vsR);
    look.count(ctx, { r: vsR, count, C });
    ctx.restore();
  }
  ctx.restore();
}

/** Draws the number counting down in the middle of a board, at (x, y), as the announcement has it under a VS of radius `r`. */
export function drawCount(ctx, { x, y, r, count, C, light }) {
  ctx.save();
  ctx.translate(x, y);
  (light ? LIGHT_LOOK : DARK_LOOK).count(ctx, { r, count, C });
  ctx.restore();
}

/** Sets `text` at (x, y), across at most `room`, aligned away from the seam. */
function fill(ctx, text, x, y, room, side) {
  ctx.textAlign = side < 0 ? "right" : "left";
  ctx.textBaseline = "middle";
  ctx.fillText(text, x, y, Math.max(10, room));
}

const DARK_LOOK = {
  plate(ctx, path, { x0, side, top, bot, w, mid, color, t }) {
    ctx.save();
    ctx.fillStyle = "rgba(11, 12, 14, 0.97)";
    ctx.fill(path);
    ctx.clip(path);
    // Lit from the seam in the side's colour.
    const g = ctx.createLinearGradient(mid + x0, 0, side < 0 ? x0 : w + x0, 0);
    g.addColorStop(0, withAlpha(color, 0.28));
    g.addColorStop(0.55, withAlpha(color, 0.06));
    g.addColorStop(1, withAlpha(color, 0));
    ctx.fillStyle = g;
    ctx.fillRect(-60, top, w + 120, bot - top);
    // A monitor's lines, drifting.
    ctx.fillStyle = "rgba(255, 255, 255, 0.035)";
    const drift = (t / 40) % 3;
    for (let y = top + drift; y < bot; y += 3) ctx.fillRect(-60, Math.round(y), w + 120, 1);
    // Edges top and bottom, glowing.
    ctx.shadowColor = color;
    ctx.shadowBlur = 14;
    ctx.fillStyle = color;
    ctx.fillRect(-60, top, w + 120, 2);
    ctx.fillRect(-60, bot - 2, w + 120, 2);
    ctx.restore();
    // The seam's edge of the plate, in a hotter line.
    ctx.save();
    ctx.shadowColor = color;
    ctx.shadowBlur = 18;
    ctx.strokeStyle = withAlpha(color, 0.9);
    ctx.lineWidth = 2;
    ctx.stroke(path);
    ctx.restore();
  },

  streaks(ctx, { left, right, top, bh, w, t }) {
    const fade = 1 - clamp((t - 120) / 520);
    if (fade <= 0) return;
    for (const [path, side] of [[left, -1], [right, 1]]) {
      ctx.save();
      ctx.clip(path);
      for (let i = 0; i < 9; i++) {
        const y = top + bh * ((i * 0.618 + 0.13 * side + 1) % 1);
        const len = w * (0.12 + ((i * 37) % 11) / 40);
        const speed = 2.4 + ((i * 13) % 7) / 3;
        // Moving toward the seam from the plate's outer edge.
        const run = ((t * speed + i * 211) % (w + len)) - len;
        const x = side < 0 ? run : w - run - len;
        ctx.fillStyle = `rgba(255, 255, 255, ${0.16 * fade})`;
        ctx.fillRect(x, y, len, i % 3 ? 1 : 2);
      }
      ctx.restore();
    }
  },

  row(ctx, r, { x, y, room, side, C, color }) {
    if (r.kind === "label") {
      ctx.font = `700 ${r.size}px ${DARK_FACE}`;
      ctx.letterSpacing = `${Math.round(r.size * 0.35)}px`;
      ctx.fillStyle = color;
      ctx.shadowColor = color;
      ctx.shadowBlur = 10;
      fill(ctx, r.text, x, y, room, side);
    } else if (r.kind === "name") {
      ctx.font = `700 ${r.size}px ${DARK_FACE}`;
      ctx.letterSpacing = `${Math.round(r.size * 0.03)}px`;
      // Leaning forward, as the seam does.
      ctx.setTransform(ctx.getTransform().multiply(new DOMMatrix([1, 0, -SLANT, 1, SLANT * y, 0])));
      ctx.shadowColor = withAlpha(color, 0.8);
      ctx.shadowBlur = r.size * 0.35;
      ctx.fillStyle = C.text;
      fill(ctx, r.text, x, y, room, side);
    } else {
      ctx.font = `700 ${r.size}px ${MONO}`;
      ctx.letterSpacing = "0px";
      ctx.textBaseline = "middle";
      const key = `${r.key}  `;
      if (!r.text) {
        ctx.fillStyle = C.text;
        fill(ctx, r.key, x, y, room, side);
        return;
      }
      // What in the dim colour, how in the bright, the pair aligned as one.
      const kw = ctx.measureText(key).width;
      const vw = Math.min(ctx.measureText(r.text).width, room - kw);
      const x0 = side < 0 ? x - vw - kw : x;
      ctx.textAlign = "left";
      ctx.fillStyle = C.dim;
      ctx.fillText(key, x0, y);
      ctx.fillStyle = C.text;
      ctx.fillText(r.text, x0 + kw, y, Math.max(10, vw));
    }
  },

  vs(ctx, { r, C, landed }) {
    // A flash as it lands.
    if (landed > 0 && landed < 220) {
      const f = 1 - landed / 220;
      const g = ctx.createRadialGradient(0, 0, 0, 0, 0, r * (2 + landed / 60));
      g.addColorStop(0, `rgba(255, 255, 255, ${0.55 * f})`);
      g.addColorStop(1, "rgba(255, 255, 255, 0)");
      ctx.fillStyle = g;
      ctx.fillRect(-r * 6, -r * 6, r * 12, r * 12);
    }
    // A slanted plate under it.
    ctx.save();
    ctx.transform(1, 0, -SLANT, 1, 0, 0);
    ctx.fillStyle = "#0b0c0e";
    ctx.shadowColor = C.accent;
    ctx.shadowBlur = 24;
    ctx.fillRect(-r * 0.95, -r * 0.78, r * 1.9, r * 1.56);
    ctx.shadowBlur = 0;
    ctx.strokeStyle = C.accent;
    ctx.lineWidth = 2;
    ctx.strokeRect(-r * 0.95, -r * 0.78, r * 1.9, r * 1.56);
    ctx.restore();
    ctx.font = `700 ${r * 1.25}px ${DARK_FACE}`;
    ctx.letterSpacing = "0px";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.save();
    ctx.transform(1, 0, -SLANT * 1.4, 1, 0, 0);
    ctx.shadowColor = C.accent;
    for (const blur of [28, 10]) {
      ctx.shadowBlur = blur;
      ctx.fillStyle = C.accent;
      ctx.fillText("VS", 0, -r * 0.08);
    }
    ctx.shadowBlur = 0;
    ctx.lineWidth = 1;
    ctx.strokeStyle = "rgba(255, 255, 255, 0.7)";
    ctx.strokeText("VS", 0, -r * 0.08);
    ctx.restore();
  },

  count(ctx, { r, count, C }) {
    // In a box of its own, slanted and lit as the one under VS is.
    const bw = r * 1.3;
    const bh = r * 1.3;
    ctx.save();
    ctx.transform(1, 0, -SLANT, 1, 0, 0);
    ctx.fillStyle = "#0b0c0e";
    ctx.shadowColor = C.accent;
    ctx.shadowBlur = 18;
    ctx.fillRect(-bw / 2, -bh / 2, bw, bh);
    ctx.shadowBlur = 0;
    ctx.strokeStyle = C.accent;
    ctx.lineWidth = 2;
    ctx.strokeRect(-bw / 2, -bh / 2, bw, bh);
    ctx.restore();
    ctx.font = `700 ${r * 1.3}px ${DARK_FACE}`;
    ctx.letterSpacing = "0px";
    ctx.fillStyle = C.text;
    ctx.shadowColor = C.accent;
    ctx.shadowBlur = r * 0.3;
    inkCentered(ctx, String(count));
  },
};

const LIGHT_LOOK = {
  plate(ctx, path, { x0, side, top, bot, w, mid, color, C }) {
    const ink = side > 0;
    // The hard shadow of print, offset down and right.
    ctx.save();
    ctx.translate(7, 7);
    ctx.fillStyle = "#000";
    ctx.fill(path);
    ctx.restore();
    ctx.save();
    ctx.fillStyle = ink ? "#0a0a0a" : "#f4f3ee";
    ctx.fill(path);
    ctx.clip(path);
    // Halftone, densest at the seam, fading outward: ink dots on paper, paper dots on ink.
    const step = 9;
    const from = side < 0 ? -40 + x0 : mid + x0;
    const to = side < 0 ? mid + x0 + 40 : w + 40 + x0;
    for (let y = top + step / 2; y < bot; y += step) {
      for (let x = from + ((y / step) % 2 ? step / 2 : 0); x < to; x += step) {
        const d = Math.abs(x - (mid + x0)) / (w / 2);
        const rad = 2.4 * (1 - d) ** 1.4;
        if (rad < 0.35) continue;
        ctx.fillStyle = ink ? "rgba(244, 243, 238, 0.16)" : "rgba(0, 0, 0, 0.16)";
        ctx.beginPath();
        ctx.arc(x, y, rad, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    // A band of the side's colour along its top, like tape.
    ctx.fillStyle = color;
    ctx.fillRect(-60, top, w + 120, Math.max(6, (bot - top) * 0.045));
    ctx.restore();
    ctx.save();
    ctx.strokeStyle = "#000";
    ctx.lineWidth = 3.5;
    ctx.lineJoin = "miter";
    ctx.stroke(path);
    ctx.restore();
    void C;
  },

  row(ctx, r, { x, y, room, side, C, color }) {
    const ink = side > 0;
    const paper = "#f4f3ee";
    if (r.kind === "label") {
      // On a chip of the side's colour, as the light theme sets coloured words.
      ctx.font = `700 ${r.size}px ${LIGHT_SANS}`;
      ctx.letterSpacing = `${Math.round(r.size * 0.18)}px`;
      const tw = Math.min(ctx.measureText(r.text).width, room);
      const pad = r.size * 0.55;
      const hgt = r.size * 1.6;
      const x0 = side < 0 ? x - tw - pad : x - pad;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.roundRect(x0, y - hgt / 2, tw + pad * 2, hgt, hgt / 2);
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = "#000";
      ctx.stroke();
      ctx.fillStyle = color === C.accent ? C.onAccent : "#000";
      fill(ctx, r.text, side < 0 ? x : x, y + r.size * 0.05, tw, side);
    } else if (r.kind === "name") {
      ctx.font = `900 ${r.size}px ${LIGHT_FACE}`;
      ctx.fontStretch = "expanded";
      ctx.letterSpacing = "0px";
      // Ink set twice, the second a little off, as a cheap press would.
      ctx.fillStyle = color;
      fill(ctx, r.text, x + 3, y + 3, room, side);
      ctx.fillStyle = ink ? paper : "#000";
      fill(ctx, r.text, x, y, room, side);
      ctx.fontStretch = "normal";
    } else {
      ctx.font = `600 ${r.size}px ${LIGHT_SANS}`;
      ctx.letterSpacing = `${Math.round(r.size * 0.06)}px`;
      ctx.textBaseline = "middle";
      if (!r.text) {
        ctx.fillStyle = ink ? paper : "#000";
        fill(ctx, r.key, x, y, room, side);
        return;
      }
      ctx.font = `800 ${r.size}px ${LIGHT_SANS}`;
      const key = `${r.key}  `;
      const kw = ctx.measureText(key).width;
      const vw = Math.min(ctx.measureText(r.text).width, room - kw);
      const x0 = side < 0 ? x - vw - kw : x;
      ctx.textAlign = "left";
      ctx.fillStyle = ink ? "rgba(244, 243, 238, 0.55)" : "#4a4944";
      ctx.fillText(key, x0, y);
      ctx.fillStyle = ink ? paper : "#000";
      ctx.fillText(r.text, x0 + kw, y, Math.max(10, vw));
    }
  },

  vs(ctx, { r, C, landed }) {
    // Ink thrown out as it lands.
    if (landed > 0 && landed < 260) {
      const f = landed / 260;
      ctx.save();
      ctx.strokeStyle = "#000";
      ctx.lineCap = "butt";
      for (let i = 0; i < 14; i++) {
        const a = (i / 14) * Math.PI * 2 + 0.2;
        const r0 = r * (1.15 + f * 0.6);
        const r1 = r0 + r * (0.5 - f * 0.4) * (i % 2 ? 0.6 : 1);
        ctx.lineWidth = (1 - f) * 5;
        ctx.beginPath();
        ctx.moveTo(Math.cos(a) * r0, Math.sin(a) * r0);
        ctx.lineTo(Math.cos(a) * r1, Math.sin(a) * r1);
        ctx.stroke();
      }
      ctx.restore();
    }
    ctx.rotate((-8 * Math.PI) / 180);
    ctx.fillStyle = "#000";
    ctx.beginPath();
    ctx.arc(6, 6, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = C.accent;
    ctx.beginPath();
    ctx.arc(0, 0, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.lineWidth = 4;
    ctx.strokeStyle = "#000";
    ctx.stroke();
    // The stamp's inner ring.
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.84, 0, Math.PI * 2);
    ctx.stroke();
    ctx.font = `900 ${r * 0.95}px ${LIGHT_FACE}`;
    ctx.fontStretch = "expanded";
    ctx.letterSpacing = "0px";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = C.onAccent;
    ctx.fillText("VS", 0, r * 0.04, r * 1.5);
    ctx.fontStretch = "normal";
  },

  count(ctx, { r, count, C }) {
    // A smaller stamp, set straight.
    const rad = r * 0.7;
    ctx.fillStyle = C.accent;
    ctx.beginPath();
    ctx.arc(0, 0, rad, 0, Math.PI * 2);
    ctx.fill();
    ctx.lineWidth = 4;
    ctx.strokeStyle = "#000";
    ctx.stroke();
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(0, 0, rad * 0.84, 0, Math.PI * 2);
    ctx.stroke();
    ctx.font = `900 ${r * 0.9}px ${LIGHT_FACE}`;
    ctx.fontStretch = "expanded";
    ctx.letterSpacing = "0px";
    ctx.fillStyle = C.onAccent;
    inkCentered(ctx, String(count));
    ctx.fontStretch = "normal";
  },
};

/** Sets `text` with the middle of its ink, not of its line, at (x, y): a digit's ink sits off its line's middle. */
export function inkCentered(ctx, text, x = 0, y = 0) {
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  const m = ctx.measureText(text);
  const dx = (m.actualBoundingBoxLeft - m.actualBoundingBoxRight) / 2;
  const dy = (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
  ctx.fillText(text, x + dx, y + dy);
}

/** `hex` (#rgb or #rrggbb) at opacity `a`. */
function withAlpha(hex, a) {
  let h = hex.replace("#", "");
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  const n = parseInt(h.slice(0, 6), 16);
  return `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
}
