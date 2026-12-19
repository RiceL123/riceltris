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

// The pad, in the 620 by 340 it is drawn in, from curves: what it is made of is shared with the desktop's drawing of it
// (godot/ui/diagrams.gd), so the two look the same.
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

const arc = (cx, cy, r, from, to, steps = 12) =>
  Array.from({ length: steps + 1 }, (_, i) => { const t = from + ((to - from) * i) / steps; return [cx + r * Math.cos(t), cy + r * Math.sin(t)]; });

// Half the body, from the middle of its top edge round the left grip to the middle of its bottom edge, as a modern pad
// is seen from the front: a wide top edge dipping a little at the middle, round shoulders, sides falling and splaying
// a little outward into full round grips, and between the grips a bottom edge arched up under the D-pad and the right
// stick.
const HALF = curve([310, 73], [
  [[270, 73], [236, 65], [199, 65]],
  [[160, 65], [134, 80], [126, 110]],
  [[118, 140], [112, 190], [114, 240]],
  [[116, 300], [140, 334], [172, 332]],
  [[200, 330], [218, 302], [234, 284]],
  [[252, 266], [280, 262], [310, 262]],
]);

// A bar lying along the outline from point `from` to point `to`, between `inner` and `outer` off it, with round ends:
// the bumper over a shoulder.
function band(list, from, to, inner, outer) {
  const outs = [], ins = [], dirs = [];
  for (let i = from; i <= to; i++) {
    const a = list[i - 1], b = list[i + 1];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const n = [(a[1] - b[1]) / d, (b[0] - a[0]) / d];
    dirs.push([(b[0] - a[0]) / d, (b[1] - a[1]) / d]);
    outs.push([list[i][0] + n[0] * outer, list[i][1] + n[1] * outer]);
    ins.push([list[i][0] + n[0] * inner, list[i][1] + n[1] * inner]);
  }
  // A half circle from `p` to `q` bulging along `t`.
  const cap = (p, q, t) => {
    const c = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2], h = [(p[0] - q[0]) / 2, (p[1] - q[1]) / 2];
    return Array.from({ length: 7 }, (_, i) => {
      const s = (Math.PI * (i + 1)) / 8;
      return [c[0] + h[0] * Math.cos(s) + t[0] * Math.hypot(...h) * Math.sin(s), c[1] + h[1] * Math.cos(s) + t[1] * Math.hypot(...h) * Math.sin(s)];
    });
  };
  const last = dirs.length - 1;
  return [...outs, ...cap(outs[last], ins[last], dirs[last]), ...[...ins].reverse(), ...cap(ins[0], outs[0], dirs[0].map((v) => -v))];
}

const PAD = {
  body: [...HALF, ...mirror(HALF).slice(1, -1)],
  bumper: band(HALF, 5, 25, -1, 15),
  seam: curve(HALF[36], [[[160, 188], [212, 232], HALF[68]]]),
  trigger: curve([140, 92], [[[134, 60], [156, 30], [194, 28]], [[226, 26], [250, 36], [256, 56]], [[259, 66], [259, 80], [258, 92]]]),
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
  const pts = (list) => list.map((p) => p.map((v) => +v.toFixed(1)).join(",")).join(" ");
  const poly = (list) => () => svg("polygon", { points: pts(list), "stroke-linejoin": "round" });
  const circle = (cx, cy, r) => () => svg("circle", { cx, cy, r });
  const shape = (el, fill, stroke, width = 1.5) => {
    for (const [k, v] of Object.entries({ fill, stroke, "stroke-width": width, "stroke-linejoin": "round" })) el.setAttribute(k, v);
    add(el);
  };

  // A part the player can press, lit in the colour of what it does, with that action's glyph on it, or else its own
  // name; `r` is how far from its middle a line to it starts.
  const anchors = [];
  // `around` is the middle and radius of the group the part is in (a stick, the D-pad, the face buttons), or that
  // stands between it and its name, for a line from its far side to go round rather than across; `over`, to go over
  // the top of it.
  const part = (name, make, label, lx, ly, { size = 14, r = 14, glyph = true, around, over = false } = {}) => {
    const acts = does(name);
    const a = acts[0];
    const g = bound(acts);
    // Solid beneath, so a dimmed part does not show what it lies over.
    const under = make();
    under.setAttribute("fill", THEME.plate);
    add(under);
    const el = make();
    el.setAttribute("fill", a ? colors[a] : "#2e3137");
    el.setAttribute("stroke", a ? "#0d0e10" : "#4a4d56");
    el.setAttribute("stroke-width", 1.5);
    g.append(el);
    const text = a ? (glyph ? ACTION_GLYPHS[a] : "") : label;
    if (text) g.append(svg("text", { x: lx, y: ly, fill: a ? THEME.ink : THEME.label, "text-anchor": "middle", "dominant-baseline": "central",
      "font-family": "JetBrains Mono", "font-size": size, "font-weight": 700 }, text));
    if (acts.length) {
      g.append(svg("title", {}, acts.map((x) => ACTION_LABELS[x]).join(", ")));
      anchors.push({ x: lx, y: ly, r, acts, around, key: over ? around[1] - around[2] : ly });
    }
    add(g);
  };

  // Where the parts sit is measured from photographs of a modern pad: the left stick high on the left and the face
  // buttons level with it on the right, the D-pad and the right stick lower and closer in, the guide button high in
  // the middle with the view and menu buttons either side under it.
  part("b6", poly(PAD.trigger), "LT", 196, 41, { size: 12, r: 12 });
  part("b7", poly(mirror(PAD.trigger)), "RT", 424, 41, { size: 12, r: 12 });
  shape(svg("polygon", { points: pts(PAD.body) }), "#202226", "#3e414a", 2);
  // The grips, a shade darker below where they meet the face.
  const grip = [...PAD.seam, ...HALF.slice(37, 68).reverse()];
  for (const g of [grip, mirror(grip)]) add(svg("polygon", { points: pts(g), fill: "#1c1e22" }));
  for (const seam of [PAD.seam, mirror(PAD.seam)]) add(svg("polyline", { points: pts(seam), fill: "none", stroke: "#2f3238", "stroke-width": 1.5 }));
  part("b4", poly(PAD.bumper), "LB", 186, 57, { size: 10, r: 8, glyph: false });
  part("b5", poly(mirror(PAD.bumper)), "RB", 434, 57, { size: 10, r: 8, glyph: false });

  // A stick: its cap in a round well, and round the cap four arcs, one for each way it is pushed.
  const stick = (cx, cy, axes, press, label) => {
    shape(svg("circle", { cx, cy, r: 34 }), "#17181b", "#33363d");
    const sector = (mid) => poly([...arc(cx, cy, 31, mid - 0.6, mid + 0.6), ...arc(cx, cy, 23, mid + 0.6, mid - 0.6)]);
    const at = (mid) => [cx + 27 * Math.cos(mid), cy + 27 * Math.sin(mid)];
    for (const [name, mid] of [[`${axes[1]}-`, -Math.PI / 2], [`${axes[1]}+`, Math.PI / 2], [`${axes[0]}-`, Math.PI], [`${axes[0]}+`, 0]])
      part(name, sector(mid), "", ...at(mid), { r: 7, glyph: false, around: [cx, cy, 38] });
    part(press, circle(cx, cy, 19.5), label, cx, cy, { size: 12, r: 19 });
    // The cap's dished top: a ring inside its rim.
    add(svg("circle", { cx, cy, r: 14, fill: "none", stroke: "#000", "stroke-opacity": 0.3, "stroke-width": 1.5, "pointer-events": "none" }));
  };
  stick(212, 133, ["a0", "a1"], "b10", "LS");
  stick(359, 199, ["a2", "a3"], "b11", "RS");

  // The D-pad: a cross of four arms meeting under a round middle, in a well.
  const dx = 261, dy = 199, w = 10, l = 28;
  shape(svg("circle", { cx: dx, cy: dy, r: 34 }), "#17181b", "#33363d");
  const arm = (list) => poly(rounded(list, [0, 5, 5, 0, 0]));
  part("b12", arm([[dx - w, dy - w], [dx - w, dy - l], [dx + w, dy - l], [dx + w, dy - w], [dx, dy]]), "", dx, dy - 18, { size: 12, around: [dx, dy, 38] });
  part("b13", arm([[dx + w, dy + w], [dx + w, dy + l], [dx - w, dy + l], [dx - w, dy + w], [dx, dy]]), "", dx, dy + 18, { size: 12, around: [dx, dy, 38] });
  part("b14", arm([[dx - w, dy + w], [dx - l, dy + w], [dx - l, dy - w], [dx - w, dy - w], [dx, dy]]), "", dx - 18, dy, { size: 12, around: [dx, dy, 38] });
  part("b15", arm([[dx + w, dy - w], [dx + l, dy - w], [dx + l, dy + w], [dx + w, dy + w], [dx, dy]]), "", dx + 18, dy, { size: 12, around: [dx, dy, 38] });
  shape(svg("circle", { cx: dx, cy: dy, r: 7 }), "#26282d", "#4a4d56");

  // The face buttons, a diamond: Y at the top, B right, A at the bottom and X left.
  const fx = 406, fy = 134, s = 26;
  part("b3", circle(fx, fy - s, 13), "Y", fx, fy - s, { size: 12, r: 13, around: [fx, fy, s + 17] });
  part("b2", circle(fx - s, fy, 13), "X", fx - s, fy, { size: 12, r: 13, around: [fx, fy, s + 17] });
  part("b1", circle(fx + s, fy, 13), "B", fx + s, fy, { size: 12, r: 13, around: [fx, fy, s + 17] });
  part("b0", circle(fx, fy + s, 13), "A", fx, fy + s, { size: 12, r: 13, around: [fx, fy, s + 17] });

  // The guide button, and the view and menu buttons, each marked as on the pad when nothing is set to it.
  shape(svg("circle", { cx: 310, cy: 95, r: 14 }), "#2a2d33", "#4a4d56");
  add(svg("circle", { cx: 310, cy: 95, r: 9, fill: "none", stroke: "#3e414a", "stroke-width": 1.5 }));
  part("b8", circle(278, 133, 8), "", 278, 133, { size: 11, r: 8, around: [212, 133, 45], over: true });
  part("b9", circle(342, 133, 8), "", 342, 133, { size: 11, r: 8, around: [406, 134, 47], over: true });
  if (!does("b8").length) {
    add(svg("rect", { x: 273.5, y: 129, width: 6, height: 5, fill: "none", stroke: THEME.label, "stroke-width": 1.1 }));
    add(svg("rect", { x: 276.5, y: 132, width: 6, height: 5, fill: "#2e3137", stroke: THEME.label, "stroke-width": 1.1 }));
  }
  if (!does("b9").length) for (const y of [130.5, 133, 135.5]) add(svg("line", { x1: 338.5, y1: y, x2: 345.5, y2: y, stroke: THEME.label, "stroke-width": 1.1 }));
  shape(svg("rect", { x: 303, y: 148, width: 14, height: 7, rx: 3.5 }), "#2a2d33", "#4a4d56", 1.2);

  // The lines out to the names, in a column down each side. Each starts at its part and runs straight to a bend at the
  // column's edge; where two would cross, the two names swap places.
  const sides = [anchors.filter((p) => p.x < 310), anchors.filter((p) => p.x >= 310)];
  sides.forEach((list, side) => {
    const gap = 30;
    const elbow = side ? 620 + 4 : -4;
    const slots = (order) => {
      let y = 24 - gap;
      const ys = order.map((p) => (y = Math.max(p.key, y + gap)));
      for (let i = ys.length - 1, floor = H - 24; i >= 0; i--, floor -= gap) ys[i] = Math.min(ys[i], floor);
      return ys;
    };
    // The line's way from its part to the bend: straight out, or from a part on the far side of its group round the
    // group's edge until it can run straight.
    const route = (p, ty) => {
      const c = p.around;
      if (c && (p.x - c[0]) * (elbow - c[0]) < 0) {
        const [cx, cy, R] = c;
        const t0 = Math.atan2(p.y - cy, p.x - cx);
        const way = Math.sign(Math.sin((ty > cy - 4 ? Math.PI / 2 : -Math.PI / 2) - t0)) || 1;
        const D = Math.hypot(elbow - cx, ty - cy), phi = Math.atan2(ty - cy, elbow - cx), al = Math.acos(Math.min(1, R / D));
        const turn = Math.min(...[phi + al, phi - al].map((t) => (((way * (t - t0)) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)));
        const bend = arc(cx, cy, R, t0, t0 + way * turn, Math.max(2, Math.ceil(turn * 8)));
        // From a part outside the group, first straight to it.
        const off = Math.hypot(p.x - cx, p.y - cy) - R;
        return off > p.r ? [[p.x - (p.r + 4) * Math.cos(t0), p.y - (p.r + 4) * Math.sin(t0)], ...bend] : bend;
      }
      const len = Math.hypot(elbow - p.x, ty - p.y) || 1;
      return [[p.x + ((elbow - p.x) / len) * (p.r + 4), p.y + ((ty - p.y) / len) * (p.r + 4)]];
    };
    const crosses = (a, ay, b, by) => {
      const [p, q] = [route(a, ay).at(-1), route(b, by).at(-1)];
      const side_ = (o, e, c) => Math.sign((e[0] - o[0]) * (c[1] - o[1]) - (e[1] - o[1]) * (c[0] - o[0]));
      const p2 = [elbow, ay], q2 = [elbow, by];
      return side_(p, p2, q) * side_(p, p2, q2) < 0 && side_(q, q2, p) * side_(q, q2, p2) < 0;
    };
    list.sort((p, q) => p.key - q.key || (side ? q.x - p.x : p.x - q.x));
    let ys = slots(list);
    for (let pass = 0, swapped = true; swapped && pass < 40; pass++) {
      swapped = false;
      for (let i = 0; i + 1 < list.length; i++) for (let j = i + 1; j < list.length; j++) {
        if (!crosses(list[i], ys[i], list[j], ys[j])) continue;
        [list[i], list[j]] = [list[j], list[i]];
        ys = slots(list);
        swapped = true;
      }
    }
    list.forEach((p, i) => {
      const ty = ys[i];
      const edge = side ? W - 12 : 12;
      const g = bound(p.acts);
      const color = colors[p.acts[0]];
      const way = route(p, ty);
      const [ex, ey] = way[0];
      const line = `${pts(way.map(([x, y]) => [M + x, y]))} ${M + elbow},${ty} ${side ? edge - 118 : edge + 118},${ty}`;
      // Dark beneath, so a line reads where it runs over the pad.
      g.append(svg("polyline", { points: line, fill: "none", stroke: THEME.plate, "stroke-width": 4, "stroke-linejoin": "round" }));
      g.append(svg("polyline", { points: line, fill: "none", stroke: color, "stroke-width": 1.5, "stroke-linejoin": "round" }));
      g.append(svg("circle", { cx: M + ex, cy: ey, r: 2.5, fill: color, stroke: THEME.plate, "stroke-width": 1 }));
      const tx = side ? edge - 118 : edge;
      g.append(svg("rect", { x: tx, y: ty - 11, width: 118, height: 22, fill: color }));
      g.append(svg("text", { x: tx + 8, y: ty + 1, fill: THEME.ink, "dominant-baseline": "central", "font-family": "Barlow Condensed, sans-serif", "font-size": 14, "font-weight": 700, "letter-spacing": "0.06em" },
        p.acts.map((x) => ACTION_LABELS[x]).join(" / ").toUpperCase()));
      leaders.append(g);
    });
  });
  return root;
}
