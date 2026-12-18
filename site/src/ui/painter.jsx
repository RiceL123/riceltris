import { createEffect, createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { accent } from "../accent.js";
import { drawBlock } from "../blocks.js";
import { brush, setBrush, skin } from "../state.js";

const BRUSHES = [[8, "Garbage (8)"], [1, "I (1)"], [2, "J (2)"], [3, "L (3)"], [4, "O (4)"], [5, "S (5)"], [6, "T (6)"], [7, "Z (7)"], [0, "Erase (0 or right-click)"]];
const W = 10;
// The tallest map the game takes.
const ROWS = 16;
const TILES = ".IJLOSTZ#";
const EMPTY = ".".repeat(W);

/** The colours and the eraser, for painting on any board. */
export function Brushes() {
  const canvases = [];
  createEffect(() => skin(), (sk) => {
    if (!sk.colors.length) return;
    BRUSHES.forEach(([k], i) => {
      const c = canvases[i];
      const ctx = c.getContext("2d");
      ctx.clearRect(0, 0, c.width, c.height);
      if (k) drawBlock(ctx, 4, 4, 32, 32, k, sk);
      else {
        ctx.strokeStyle = "#8b8e96";
        ctx.lineWidth = 3;
        ctx.strokeRect(6, 6, 28, 28);
        ctx.beginPath();
        ctx.moveTo(10, 10); ctx.lineTo(30, 30); ctx.moveTo(30, 10); ctx.lineTo(10, 30);
        ctx.stroke();
      }
    });
  });
  return (
    <For each={BRUSHES}>
      {([k, label], i) => (
        <button title={label} data-k={k} class={{ on: brush() === k }} onClick={() => setBrush(k)}>
          <canvas width="40" height="40" ref={(el) => (canvases[i()] = el)} />
        </button>
      )}
    </For>
  );
}

// A map as text is its rows from the top down, as the game reads them: see maps.rs.
function gridOf(text) {
  const rows = text.split(/[|\n/]/).map((r) => r.replace(/\r$/, "")).filter((r) => r.trim()).slice(-ROWS);
  const tile = (c) => ("XG".includes(c) ? 8 : Math.max(0, TILES.indexOf(c)));
  return Array.from({ length: ROWS }, (_, y) => {
    const row = (rows[y - (ROWS - rows.length)] ?? EMPTY).toUpperCase();
    return Array.from({ length: W }, (_, x) => tile(row[x] ?? "."));
  });
}

function textOf(grid) {
  const rows = grid.map((r) => r.map((k) => TILES[k]).join(""));
  const top = rows.findIndex((r) => r !== EMPTY);
  return top < 0 ? "" : rows.slice(top).join("|");
}

/** Whether some row of the map has no gap: the game doesn't take one. */
export const hasFullRow = (text) => gridOf(text).some((r) => r.every(Boolean));

function drawMap(canvas, grid, cursor) {
  const ctx = canvas.getContext("2d");
  const s = canvas.height / ROWS;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = "rgba(255,255,255,0.14)";
  const dot = Math.max(2, Math.round(s / 15));
  for (let y = 0; y < ROWS; y++) for (let x = 0; x < W; x++) ctx.fillRect(x * s + (s - dot) / 2, y * s + (s - dot) / 2, dot, dot);
  grid.forEach((r, y) => r.forEach((k, x) => { if (k) drawBlock(ctx, x * s, y * s, s, s, k, skin()); }));
  const line = Math.max(2, Math.round(s / 14));
  ctx.lineWidth = line;
  ctx.strokeStyle = "#ff7a6b";
  grid.forEach((r, y) => { if (r.every(Boolean)) ctx.strokeRect(line / 2, y * s + line / 2, W * s - line, s - line); });
  if (!cursor) return;
  ctx.strokeStyle = accent.hex;
  ctx.strokeRect(cursor[0] * s + line / 2, cursor[1] * s + line / 2, s - line, s - line);
}

// Keeps as many pixels in the canvas as it is shown with, in whole ones to a tile.
function sharp(canvas, draw) {
  const ro = new ResizeObserver(() => {
    const h = Math.max(ROWS, Math.round((canvas.clientHeight * (devicePixelRatio || 1) * 1.25) / ROWS) * ROWS);
    if (canvas.height === h) return;
    canvas.height = h;
    canvas.width = (h / ROWS) * W;
    draw();
  });
  ro.observe(canvas);
  return () => ro.disconnect();
}

/** The map `value`, to look at. */
export function MapView(props) {
  let canvas;
  const draw = () => drawMap(canvas, gridOf(props.value), null);
  createEffect(() => [props.value, skin()], draw);
  onSettled(() => sharp(canvas, draw));
  return <div class="mapper view"><canvas width="300" height="480" role="img" aria-label={`The map, ${props.name}`} ref={canvas} /></div>;
}

/** The map `value`, painted with the same tools as a Zen board. `onLeave` is where Esc goes. */
export function MapPainter(props) {
  const grid = createMemo(() => gridOf(props.value));
  const [cursor, setCursor] = createSignal(null);
  let canvas;
  let at = [4, ROWS - 1];
  let stroke = null;

  const draw = () => drawMap(canvas, grid(), cursor());
  createEffect(() => [grid(), cursor(), skin()], draw);
  onSettled(() => sharp(canvas, draw));

  // Everything from the last cell to this one, so a fast stroke leaves no gaps.
  const paint = (from, to, k) => {
    const next = grid().map((r) => r.slice());
    const n = Math.max(Math.abs(to[0] - from[0]), Math.abs(to[1] - from[1]), 1);
    for (let i = 0; i <= n; i++) {
      const x = Math.round(from[0] + ((to[0] - from[0]) * i) / n);
      const y = Math.round(from[1] + ((to[1] - from[1]) * i) / n);
      if (next[y]?.[x] !== undefined) next[y][x] = k;
    }
    const text = textOf(next);
    if (text !== props.value) props.onChange(text);
  };
  // Where the pointer is on the board itself, however the menu is tilted.
  const cellAt = (e) => [Math.floor((e.offsetX / canvas.clientWidth) * W), Math.floor((e.offsetY / canvas.clientHeight) * ROWS)];
  const down = (e) => {
    if (e.button !== 0 && e.button !== 2) return;
    canvas.setPointerCapture(e.pointerId);
    at = cellAt(e);
    stroke = { k: e.button === 2 ? 0 : brush(), from: at };
    paint(stroke.from, stroke.from, stroke.k);
  };
  const move = (e) => {
    const to = cellAt(e);
    if (e.pointerType === "mouse") setCursor((was) => (was?.[0] === to[0] && was?.[1] === to[1] ? was : to));
    if (!stroke) return;
    paint(stroke.from, to, stroke.k);
    stroke.from = to;
    if (to[0] >= 0 && to[0] < W && to[1] >= 0 && to[1] < ROWS) at = to;
  };
  const up = () => { stroke = null; };

  const STEPS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  const key = (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const step = STEPS[e.code];
    if (step) {
      at = [Math.max(0, Math.min(W - 1, at[0] + step[0])), Math.max(0, Math.min(ROWS - 1, at[1] + step[1]))];
      setCursor(at);
    } else if (e.code === "Space" || e.code === "Enter") {
      // The press that came in here can still be held.
      if (!e.repeat) paint(at, at, brush());
    }
    else if (e.code === "Backspace" || e.code === "Delete") paint(at, at, 0);
    else if (/^[0-8]$/.test(e.key)) setBrush(Number(e.key));
    else if (e.code === "Escape" && props.onLeave) props.onLeave();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <div class="mapper" data-group="centre">
      <canvas
        width="300" height="480" tabindex="0" data-keys="" aria-label="The map. Arrows move, Space paints, Backspace erases, 0 to 8 pick a colour."
        ref={(el) => {
          canvas = el;
          // Bound here and not through Solid, which listens on the document, where it is too late to stop the key.
          el.addEventListener("keydown", key);
        }}
        onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
        onPointerLeave={() => setCursor(document.activeElement === canvas ? at : null)}
        onContextMenu={(e) => e.preventDefault()}
        onFocus={() => { if (!stroke) setCursor(at); }}
        onBlur={() => setCursor(null)}
      />
      <div class="brushes"><Brushes /></div>
      <Show when={hasFullRow(props.value)}><p class="bad">A full row can't stay: leave a gap in it.</p></Show>
    </div>
  );
}
