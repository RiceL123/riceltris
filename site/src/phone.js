/** Where things go on a touch screen: your board is as large as it can be, and opponents fit in what is left over. */

// The sides of the screen below which every row counts.
const SMALL = 600;
const STRIP = 70;
const FOOT = 22;
const BAR = 40;
const REPLAY_BAR = 34;
const ACTIONS = 46;
const MARGIN = 8;
// The room a small board needs around it, in its own cells, and above it for a name.
const SPARE = 1.6;
const NAME = 14;

export const isSmall = (w, h) => Math.min(w, h) < SMALL;

/** The on-screen buttons: three columns on the left, two on the right, in two rows along the bottom. */
export function buttonBlock(w, h, insets) {
  const size = Math.max(48, Math.min(92, Math.min(w, h) * 0.14));
  const gap = size * 0.14;
  const across = (n) => n * size + (n - 1) * gap + gap * 2;
  return { size, gap, left: insets.left + across(3), right: insets.right + across(2), height: insets.bottom + 2 * size + gap * 3 };
}

/** Fits `n` boards of 10 × `rows` cells into a rectangle, as large as they go up to `cap` per cell. */
export function fitBoards([x, y, w, h], n, rows, cap, name, dpr) {
  let best = null;
  for (let cols = 1; cols <= n; cols++) {
    const deep = Math.ceil(n / cols);
    const cell = Math.floor(Math.min(cap, w / cols / (10 + SPARE), (h / deep - name) / (rows + 0.4)) * dpr) / dpr;
    if (!best || cell > best.cell) best = { cell, cols };
  }
  const { cols } = best;
  const cell = Math.max(1 / dpr, best.cell);
  const snap = (v) => Math.round(v * dpr) / dpr;
  const wide = (10 + SPARE) * cell;
  const tall = (rows + 0.4) * cell + name;
  return {
    width: cols * wide,
    boards: Array.from({ length: n }, (_, i) => ({
      x: snap(x + (i % cols) * wide + cell), y: snap(y + Math.floor(i / cols) * tall + name), cell, h: rows, room: wide,
    })),
  };
}

/**
 * An upright phone. Hold, next and the opponents sit in a strip over a board as wide as fits, or beside the board
 * when the screen is too short for that. How many opponents there are never changes the size of your board.
 */
export function upright({ w, h, dpr, insets, opponents, above, rows, replay, actions, buttons }) {
  const k = Math.max(0.85, Math.min(1.6, w / 390));
  const top = insets.top + BAR * k + (replay ? REPLAY_BAR * k : 0);
  const bottom = (buttons ? buttons.height : insets.bottom) + (actions ? ACTIONS : 0) + 4;
  const foot = FOOT * k;
  const all = rows + above;
  const wide = w - insets.left - insets.right - 2 * MARGIN;
  const room = h - top - bottom - foot;
  const over = Math.min(wide / 10.4, (room - STRIP * k) / all);
  const beside = Math.min(wide / 16.2, room / all);
  const strip = over >= beside;
  const cw = Math.max(3, Math.floor((Math.max(over, beside) / 2) * dpr) / dpr);
  const cell = cw * 2;
  const snap = (v) => Math.round(v * dpr) / dpr;
  const x = snap(insets.left + MARGIN + (wide - 10 * cell) / 2);
  const start = top + (strip ? STRIP * k : 0);
  const y = snap(start + Math.max(0, (h - bottom - foot - start - all * cell) / 2) + above * cell);
  const left = insets.left + MARGIN;
  const right = w - insets.right - MARGIN;
  const out = { cw, ch: cell, ox: x - cw, oy: y - above * cell, k, foot: y + rows * cell + foot / 2, bar: [left, insets.top + BAR * k, right - left, REPLAY_BAR * k], boards: [] };
  const cap = cell * 0.6;
  if (strip) {
    const boxY = y - above * cell - STRIP * k + 10 * k;
    const boxH = (STRIP - 14) * k;
    const holdW = 58 * k;
    const gap = 6 * k;
    let from = left;
    if (opponents) {
      const roomy = right - left - holdW - 3 * 38 * k - 2 * gap;
      const boardsY = insets.top + 6;
      const fitted = fitBoards([left, boardsY, roomy, boxY + boxH - boardsY], opponents, rows, cap, NAME * k, dpr);
      out.boards = fitted.boards;
      from += fitted.width + gap;
      out.bar[0] = from;
      out.bar[2] = right - from;
    }
    out.hold = [from, boxY, holdW, boxH];
    const nextX = from + holdW + gap;
    out.count = Math.max(3, Math.min(5, Math.floor((right - nextX) / (38 * k))));
    out.next = [nextX, boxY, right - nextX, boxH];
    out.across = true;
    out.piece = Math.min((holdW - 10 * k) / 4, ((right - nextX) / out.count - 6 * k) / 4, (boxH - 18 * k) / 2);
  } else {
    const side = x - left - 0.5 * cell;
    // As wide as the side has room for, but the five pieces end with the board.
    out.piece = Math.min((side - 8 * k) / 4, ((all * cell - 18 * k) / 5 - 9 * k) / 2);
    const boxY = y - above * cell + 6 * k;
    out.hold = [left, boxY, side, out.piece * 2 + 22 * k];
    out.count = 5;
    out.next = [right - side, boxY, side, (out.piece * 2 + 9 * k) * 5 + 12 * k];
    out.across = false;
    if (opponents) {
      const under = boxY + out.hold[3] + 6 * k;
      out.boards = fitBoards([left - 2, under, side + 4, y + rows * cell - under], opponents, rows, cap, NAME * k, dpr).boards;
    }
  }
  return out;
}

/** A phone on its side, or a tablet: opponents go to the right of your panel, over the buttons if they are there. */
export function beside({ w, h, dpr, insets, opponents, rows, cell, panelRight, actions, buttons, k }) {
  const x = panelRight + 10;
  const y = insets.top + 44;
  const bottom = (buttons ? h - buttons.height - 8 : h - Math.max(8, insets.bottom)) - (actions ? ACTIONS : 0);
  return fitBoards([x, y, w - insets.right - MARGIN - x, bottom - y], opponents, rows, cell * 0.65, NAME * k, dpr).boards;
}
