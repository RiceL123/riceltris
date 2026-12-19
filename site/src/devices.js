import { ACTION_ORDER, ACTION_LABELS } from "./store.js";

const NS = "http://www.w3.org/2000/svg";

export const ACTION_GLYPHS = {
  move_left: "←", move_right: "→", soft_drop: "↓", hard_drop: "⤓",
  rotate_ccw: "↺", rotate_cw: "↻", rotate_180: "⟲", hold: "H", restart: "R",
};

const KEYBOARD = [
  [[0, "Escape", "Esc"], [2, "F1"], [3, "F2"], [4, "F3"], [5, "F4"], [6.5, "F5"], [7.5, "F6"], [8.5, "F7"], [9.5, "F8"], [11, "F9"], [12, "F10"], [13, "F11"], [14, "F12"]],
  [["Backquote", "`"], "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", ["Minus", "-"], ["Equal", "="], ["Backspace", "Bksp", 2]],
  [["Tab", "Tab", 1.5], "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", ["BracketLeft", "["], ["BracketRight", "]"], ["Backslash", "\\", 1.5]],
  [["CapsLock", "Caps", 1.75], "KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", ["Semicolon", ";"], ["Quote", "'"], ["Enter", "Enter", 2.25]],
  [["ShiftLeft", "Shift", 2.25], "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", ["Comma", ","], ["Period", "."], ["Slash", "/"], ["ShiftRight", "Shift", 2.75]],
  [["ControlLeft", "Ctrl", 1.25], ["MetaLeft", "Meta", 1.25], ["AltLeft", "Alt", 1.25], ["Space", "", 6.25], ["AltRight", "Alt", 1.25], ["MetaRight", "Meta", 1.25], ["ContextMenu", "Menu", 1.25], ["ControlRight", "Ctrl", 1.25]],
];
const ARROWS = [["ArrowUp", "↑", 16.25, 4], ["ArrowLeft", "←", 15.25, 5], ["ArrowDown", "↓", 16.25, 5], ["ArrowRight", "→", 17.25, 5]];

function svg(tag, attrs = {}, text) {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (text !== undefined) e.textContent = text;
  return e;
}

// What each key or button does: a lookup from its name to its actions.
function owners(map) {
  const out = new Map();
  for (const a of ACTION_ORDER) for (const name of new Set(map[a] || [])) out.set(name, [...(out.get(name) ?? []), a]);
  return (name) => out.get(name) ?? [];
}

// A part that goes dim while some other action is pointed at; see highlight().
function bound(acts) {
  return svg("g", acts.length ? { "data-acts": acts.join(" ") } : {});
}

export function highlight(device, action) {
  for (const g of device.querySelectorAll("[data-acts]")) g.setAttribute("opacity", action && !g.dataset.acts.split(" ").includes(action) ? 0.28 : 1);
}

const THEME = {
  plate: "#17181b", plateEdge: "#2c2f35", key: "#24262b", keyEdge: "#0d0e10", label: "#7e818a", ink: "#121316",
};

function keyShape(g, x, y, w, h, acts, colors, label, sub) {
  const a = acts[0];
  const fill = a ? colors[a] : THEME.key;
  const grp = bound(acts);
  grp.append(svg("rect", { x, y: y + 3, width: w, height: h - 3, fill: a ? "#000" : THEME.keyEdge, opacity: a ? 0.35 : 1 }));
  grp.append(svg("rect", { x, y, width: w, height: h - 3, fill }));
  if (a) grp.append(svg("rect", { x, y, width: w, height: 3, fill: "#fff", opacity: 0.25 }));
  if (label) grp.append(svg("text", { x: x + 6, y: y + 15, fill: a ? THEME.ink : THEME.label, "font-family": "JetBrains Mono", "font-size": 11, "font-weight": 600 }, label));
  if (sub) grp.append(svg("text", { x: x + w / 2, y: y + h - 9, fill: THEME.ink, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 15, "font-weight": 700 }, sub));
  if (acts.length) {
    const title = svg("title", {}, acts.map((x) => ACTION_LABELS[x]).join(", "));
    grp.append(title);
  }
  g.append(grp);
}

export function keyboardSVG(keys, colors, label) {
  const does = owners(keys);
  const U = 40;
  const G = 4;
  const W = 18.25 * U + 28;
  const H = 6 * U + 0.4 * U + 28;
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "device", role: "img", "aria-label": "keyboard bindings" });
  root.append(svg("rect", { x: 0, y: 0, width: W, height: H, fill: THEME.plate }));
  root.append(svg("path", { d: `M0 0H${W - 18}L${W} 18V${H}H0Z`, fill: "none", stroke: THEME.plateEdge, "stroke-width": 2 }));
  const g = svg("g", { transform: "translate(14 14)" });
  root.append(g);
  KEYBOARD.forEach((row, r) => {
    let x = 0;
    const y = r === 0 ? 0 : (r + 0.4) * U;
    for (const k of row) {
      let code, text, w = 1;
      if (r === 0) { [x, code, text] = k; text ??= code; }
      else if (Array.isArray(k)) [code, text, w = 1] = k;
      else { code = k; text = label(code); }
      const acts = does(code);
      keyShape(g, x * U, y, w * U - G, U - G, acts, colors, text, acts.length ? ACTION_GLYPHS[acts[0]] : "");
      if (r !== 0) x += w;
    }
  });
  for (const [code, text, x, r] of ARROWS) {
    const acts = does(code);
    keyShape(g, x * U, (r + 0.4) * U, U - G, U - G, acts, colors, text, acts.length ? ACTION_GLYPHS[acts[0]] : "");
  }
  return root;
}

// The pad's outline, in the 620 by 340 it is drawn in, from curves: what it is made of is shared with the desktop's
// drawing of it (godot/ui/diagrams.gd), so the two look the same.
function cubic(from, c1, c2, to, steps = 14) {
  const out = [];
  for (let i = 1; i <= steps; i++) {
    const t = i / steps, u = 1 - t;
    out.push([0, 1].map((k) => u * u * u * from[k] + 3 * u * u * t * c1[k] + 3 * u * t * t * c2[k] + t * t * t * to[k]));
  }
  return out;
}

function curve(start, segments) {
  const out = [start];
  for (const [c1, c2, to] of segments) out.push(...cubic(out[out.length - 1], c1, c2, to));
  return out;
}

const mirror = (list) => list.map(([x, y]) => [620 - x, y]).reverse();

// A polygon with each corner rounded off by up to `r`, or by its own radius where `r` is a list.
function rounded(list, radii) {
  const out = [];
  list.forEach((p, i) => {
    const prev = list[(i + list.length - 1) % list.length];
    const next = list[(i + 1) % list.length];
    const r = Array.isArray(radii) ? radii[i] : radii;
    const cut = (q) => {
      const d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      const k = Math.min(r, d / 2) / d;
      return [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
    };
    const a = cut(prev), b = cut(next);
    for (let s = 0; s <= 6; s++) {
      const t = s / 6, u = 1 - t;
      out.push([0, 1].map((k) => u * u * a[k] + 2 * u * t * p[k] + t * t * b[k]));
    }
  });
  return out;
}

// Half the body, from the middle of its top edge round the left grip to the middle of its bottom edge: the outline of
// a modern pad seen from the front (drawn after photographs of one), about one and a half times as wide as it is tall,
// its top edge almost level to round shoulders, its sides falling nearly straight to full round grips, and between the
// grips a level edge a little under the D-pad and the right stick.
const HALF = curve([310, 70], [
  [[260, 70], [205, 62], [168, 63]],
  [[138, 64], [120, 80], [113, 104]],
  [[104, 135], [96, 190], [96, 236]],
  [[96, 290], [112, 336], [140, 335]],
  [[164, 334], [180, 314], [196, 290]],
  [[211, 267], [250, 262], [310, 262]],
]);

// A band wrapping the outline from point `from` to point `to`, standing out of it by up to `width` and tapering round
// at both ends: the bumper over a shoulder. It reaches a little inside the outline, where the body covers it.
function band(list, from, to, width) {
  const outer = [], inner = [];
  for (let i = from; i <= to; i++) {
    const a = list[Math.max(i - 1, 0)], b = list[Math.min(i + 1, list.length - 1)];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    const n = [(a[1] - b[1]) / d, (b[0] - a[0]) / d];
    const out = width * Math.sqrt(Math.sin((Math.PI * (i - from)) / (to - from)));
    outer.push([list[i][0] + n[0] * out, list[i][1] + n[1] * out]);
    inner.push([list[i][0] - n[0] * 8, list[i][1] - n[1] * 8]);
  }
  return [...outer, ...inner.reverse()];
}

const PAD = {
  body: [...HALF, ...mirror(HALF).slice(1, -1)],
  bumper: band(HALF, 5, 30, 17),
  trigger: curve([142, 74], [[[142, 50], [148, 30], [174, 26]], [[198, 22], [222, 22], [236, 30]], [[248, 38], [250, 56], [250, 74]]]),
};

export function padSVG(pad, colors) {
  const does = owners(pad);
  const M = 150;
  const W = 620 + 2 * M;
  const H = 340;
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "device pad", role: "img", "aria-label": "controller bindings" });
  root.append(svg("rect", { x: 0, y: 0, width: W, height: H, fill: THEME.plate }));
  root.append(svg("path", { d: `M0 0H${W - 18}L${W} 18V${H}H0Z`, fill: "none", stroke: THEME.plateEdge, "stroke-width": 2 }));
  const pad0 = svg("g", { transform: `translate(${M} 0)` });
  const leaders = svg("g", {});
  root.append(pad0, leaders);
  const add = (e) => pad0.append(e);

  const anchors = [];
  const part = (name, shape, label, lx, ly) => {
    const acts = does(name);
    const a = acts[0];
    const g = bound(acts);
    const el = shape();
    // Solid beneath, so a dimmed part does not show what it lies over.
    const under = shape();
    under.setAttribute("fill", THEME.plate);
    add(under);
    el.setAttribute("fill", a ? colors[a] : "#2e3137");
    el.setAttribute("stroke", a ? "#0d0e10" : "#44474f");
    el.setAttribute("stroke-width", 1.5);
    g.append(el);
    g.append(svg("text", { x: lx, y: ly, fill: a ? THEME.ink : THEME.label, "text-anchor": "middle", "dominant-baseline": "central",
      "font-family": "JetBrains Mono", "font-size": 14, "font-weight": 700 }, a ? ACTION_GLYPHS[a] : label));
    if (acts.length) {
      g.append(svg("title", {}, acts.map((x) => ACTION_LABELS[x]).join(", ")));
      anchors.push({ x: lx, y: ly, acts });
    }
    add(g);
  };
  const pts = (list) => list.map((p) => p.map((v) => +v.toFixed(1)).join(",")).join(" ");
  const poly = (list) => () => svg("polygon", { points: pts(list), "stroke-linejoin": "round" });
  const circle = (cx, cy, r) => () => svg("circle", { cx, cy, r });

  // The pad is drawn in curves, as one is held: the grips, the shoulders and the buttons are all round. Where its parts
  // sit is taken from photographs of a modern pad: the left stick high on the left and the face buttons level with it
  // on the right, the D-pad and the right stick lower and closer in.
  for (const [side, label, x] of [["b6", "LT", 196], ["b7", "RT", 424]]) {
    const shape = side === "b6" ? PAD.trigger : mirror(PAD.trigger);
    part(side, poly(shape), label, x, 40);
  }
  for (const [side, label, x] of [["b4", "LB", 156], ["b5", "RB", 464]]) {
    const shape = side === "b4" ? PAD.bumper : mirror(PAD.bumper);
    part(side, poly(shape), label, x, 57);
  }
  add(svg("polygon", { points: pts(PAD.body), fill: "#202226", stroke: "#3a3d45", "stroke-width": 2, "stroke-linejoin": "round" }));
  add(svg("circle", { cx: 310, cy: 94, r: 13, fill: "#2a2d33", stroke: "#3a3d45", "stroke-width": 1.5 }));
  const well = (cx, cy, r) => add(svg("circle", { cx, cy, r, fill: "#17181b", stroke: "#33363d", "stroke-width": 1.5 }));
  const stick = (cx, cy, r, axes, press, label) => {
    const [w, n, tip] = [r * 0.54, r * 1.3, r * 1.77];
    const arrow = (list) => poly(rounded(list, 2.5));
    part(`${axes[1]}-`, arrow([[cx - w, cy - n], [cx + w, cy - n], [cx, cy - tip]]), "", cx, cy - n - 5);
    part(`${axes[1]}+`, arrow([[cx - w, cy + n], [cx + w, cy + n], [cx, cy + tip]]), "", cx, cy + n + 5);
    part(`${axes[0]}-`, arrow([[cx - n, cy - w], [cx - n, cy + w], [cx - tip, cy]]), "", cx - n - 5, cy);
    part(`${axes[0]}+`, arrow([[cx + n, cy - w], [cx + n, cy + w], [cx + tip, cy]]), "", cx + n + 5, cy);
    part(press, circle(cx, cy, r), label, cx, cy);
    // The cap's dished top: a ring inside its rim.
    add(svg("circle", { cx, cy, r: r * 0.74, fill: "none", stroke: "#000", "stroke-opacity": 0.3, "stroke-width": 1.5, "pointer-events": "none" }));
  };

  well(187, 134, 44);
  stick(187, 134, 22, ["a0", "a1"], "b10", "LS");

  const dx = 243, dy = 204, a = 13, l = 34;
  well(dx, dy, 40);
  const arm = (list) => poly(rounded(list, [1, 7, 7, 1, 1]));
  part("b12", arm([[dx - a, dy - a], [dx - a, dy - l], [dx + a, dy - l], [dx + a, dy - a], [dx, dy - 4]]), "↑", dx, dy - 23);
  part("b13", arm([[dx - a, dy + a], [dx - a, dy + l], [dx + a, dy + l], [dx + a, dy + a], [dx, dy + 4]]), "↓", dx, dy + 23);
  part("b14", arm([[dx - a, dy - a], [dx - l, dy - a], [dx - l, dy + a], [dx - a, dy + a], [dx - 4, dy]]), "←", dx - 23, dy);
  part("b15", arm([[dx + a, dy - a], [dx + l, dy - a], [dx + l, dy + a], [dx + a, dy + a], [dx + 4, dy]]), "→", dx + 23, dy);

  const fx = 433, fy = 134, s = 31;
  part("b3", circle(fx, fy - s, 16), "Y", fx, fy - s);
  part("b2", circle(fx - s, fy, 16), "X", fx - s, fy);
  part("b1", circle(fx + s, fy, 16), "B", fx + s, fy);
  part("b0", circle(fx, fy + s, 16), "A", fx, fy + s);

  well(377, 204, 44);
  stick(377, 204, 22, ["a2", "a3"], "b11", "RS");

  part("b8", circle(268, 134, 10), "", 268, 134);
  part("b9", circle(352, 134, 10), "", 352, 134);
  add(svg("text", { x: 268, y: 159, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 10 }, "BACK"));
  add(svg("text", { x: 352, y: 159, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 10 }, "START"));

  const sides = [anchors.filter((p) => p.x < 310), anchors.filter((p) => p.x >= 310)];
  sides.forEach((list, side) => {
    list.sort((p, q) => p.y - q.y);
    const gap = 30;
    let y = 24;
    const ys = list.map((p) => (y = Math.max(p.y, y + gap)));
    const over = ys.length ? ys[ys.length - 1] - (H - 24) : 0;
    if (over > 0) for (let i = ys.length - 1, floor = H - 24; i >= 0; i--, floor -= gap) ys[i] = Math.min(ys[i], floor);
    list.forEach((p, i) => {
      const ty = ys[i];
      const px = M + p.x;
      const edge = side ? W - 12 : 12;
      const elbow = side ? W - M + 4 : M - 4;
      const g = bound(p.acts);
      const color = colors[p.acts[0]];
      const len = Math.hypot(elbow - px, ty - p.y) || 1;
      const ex = px + ((elbow - px) / len) * 20;
      const ey = p.y + ((ty - p.y) / len) * 20;
      g.append(svg("polyline", { points: `${ex},${ey} ${elbow},${ty} ${side ? edge - 118 : edge + 118},${ty}`, fill: "none", stroke: color, "stroke-width": 1.5 }));
      g.append(svg("rect", { x: ex - 2.5, y: ey - 2.5, width: 5, height: 5, fill: color }));
      const tx = side ? edge - 118 : edge;
      g.append(svg("rect", { x: tx, y: ty - 11, width: 118, height: 22, fill: color }));
      g.append(svg("text", { x: tx + 8, y: ty + 1, fill: THEME.ink, "dominant-baseline": "central", "font-family": "Barlow Condensed, sans-serif", "font-size": 14, "font-weight": 700, "letter-spacing": "0.06em" },
        p.acts.map((x) => ACTION_LABELS[x]).join(" / ").toUpperCase()));
      leaders.append(g);
    });
  });
  return root;
}
