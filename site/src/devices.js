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

  add(svg("path", { d: "M150 96 L250 84 H370 L470 96 L540 136 L590 268 L562 312 L498 312 L440 248 H180 L122 312 L58 312 L30 268 L80 136 Z", fill: "#202226", stroke: "#3a3d45", "stroke-width": 2 }));
  add(svg("path", { d: "M250 84 H370 L380 104 H240 Z", fill: "#2a2d33" }));
  add(svg("path", { d: "M80 136 L150 96 M540 136 L470 96", stroke: "#3a3d45", "stroke-width": 1 }));
  const well = (cx, cy, r) => {
    const k = r * 0.41;
    add(svg("polygon", { points: [[cx - k, cy - r], [cx + k, cy - r], [cx + r, cy - k], [cx + r, cy + k], [cx + k, cy + r], [cx - k, cy + r], [cx - r, cy + k], [cx - r, cy - k]].map((p) => p.join(",")).join(" "), fill: "#17181b", stroke: "#33363d", "stroke-width": 1.5 }));
  };

  const anchors = [];
  const part = (name, shape, label, lx, ly) => {
    const acts = does(name);
    const a = acts[0];
    const g = bound(acts);
    const el = shape();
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
  const poly = (pts) => () => svg("polygon", { points: pts.map((p) => p.join(",")).join(" ") });
  const rect = (x, y, w, h) => () => svg("rect", { x, y, width: w, height: h });
  const diamond = (cx, cy, r) => poly([[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]]);
  const oct = (cx, cy, r) => {
    const k = r * 0.41;
    return poly([[cx - k, cy - r], [cx + k, cy - r], [cx + r, cy - k], [cx + r, cy + k], [cx + k, cy + r], [cx - k, cy + r], [cx - r, cy + k], [cx - r, cy - k]]);
  };

  part("b6", poly([[150, 46], [232, 38], [236, 64], [150, 72]]), "LT", 192, 56);
  part("b7", poly([[470, 46], [388, 38], [384, 64], [470, 72]]), "RT", 428, 56);
  part("b4", poly([[136, 78], [240, 68], [244, 86], [150, 98]]), "LB", 192, 83);
  part("b5", poly([[484, 78], [380, 68], [376, 86], [470, 98]]), "RB", 428, 83);

  const lx = 160, ly = 158;
  well(lx, ly, 52);
  part("a1-", poly([[lx - 14, ly - 34], [lx + 14, ly - 34], [lx, ly - 46]]), "", lx, ly - 39);
  part("a1+", poly([[lx - 14, ly + 34], [lx + 14, ly + 34], [lx, ly + 46]]), "", lx, ly + 39);
  part("a0-", poly([[lx - 34, ly - 14], [lx - 34, ly + 14], [lx - 46, ly]]), "", lx - 39, ly);
  part("a0+", poly([[lx + 34, ly - 14], [lx + 34, ly + 14], [lx + 46, ly]]), "", lx + 39, ly);
  part("b10", oct(lx, ly, 26), "LS", lx, ly);

  const dx = 240, dy = 232, a = 17, l = 44;
  well(dx, dy, 52);
  part("b12", poly([[dx - a, dy - a], [dx - a, dy - l], [dx + a, dy - l], [dx + a, dy - a], [dx, dy - 4]]), "↑", dx, dy - 30);
  part("b13", poly([[dx - a, dy + a], [dx - a, dy + l], [dx + a, dy + l], [dx + a, dy + a], [dx, dy + 4]]), "↓", dx, dy + 30);
  part("b14", poly([[dx - a, dy - a], [dx - l, dy - a], [dx - l, dy + a], [dx - a, dy + a], [dx - 4, dy]]), "←", dx - 30, dy);
  part("b15", poly([[dx + a, dy - a], [dx + l, dy - a], [dx + l, dy + a], [dx + a, dy + a], [dx + 4, dy]]), "→", dx + 30, dy);

  const fx = 460, fy = 158, s = 36;
  well(fx, fy, 62);
  part("b3", diamond(fx, fy - s, 20), "Y", fx, fy - s);
  part("b2", diamond(fx - s, fy, 20), "X", fx - s, fy);
  part("b1", diamond(fx + s, fy, 20), "B", fx + s, fy);
  part("b0", diamond(fx, fy + s, 20), "A", fx, fy + s);

  const rx = 380, ry = 232;
  well(rx, ry, 48);
  part("a3-", poly([[rx - 12, ry - 30], [rx + 12, ry - 30], [rx, ry - 41]]), "", rx, ry - 35);
  part("a3+", poly([[rx - 12, ry + 30], [rx + 12, ry + 30], [rx, ry + 41]]), "", rx, ry + 35);
  part("a2-", poly([[rx - 30, ry - 12], [rx - 30, ry + 12], [rx - 41, ry]]), "", rx - 35, ry);
  part("a2+", poly([[rx + 30, ry - 12], [rx + 30, ry + 12], [rx + 41, ry]]), "", rx + 35, ry);
  part("b11", oct(rx, ry, 22), "RS", rx, ry);

  part("b8", rect(266, 140, 32, 16), "", 282, 148);
  part("b9", rect(322, 140, 32, 16), "", 338, 148);
  add(svg("text", { x: 282, y: 172, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 10 }, "BACK"));
  add(svg("text", { x: 338, y: 172, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 10 }, "START"));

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
