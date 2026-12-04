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

function owners(map, name) {
  return ACTION_ORDER.filter((a) => (map[a] || []).includes(name));
}

const THEME = {
  plate: "#17181b", plateEdge: "#2c2f35", key: "#24262b", keyEdge: "#0d0e10", label: "#7e818a", ink: "#121316",
};

function keyShape(g, x, y, w, h, acts, focus, colors, label, sub) {
  const a = acts[0];
  const dim = focus && !acts.includes(focus);
  const fill = a ? colors[a] : THEME.key;
  const grp = svg("g", { opacity: a && dim ? 0.28 : 1 });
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

export function keyboardSVG(keys, focus, colors, label) {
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
      const acts = owners(keys, code);
      keyShape(g, x * U, y, w * U - G, U - G, acts, focus, colors, text, acts.length ? ACTION_GLYPHS[acts[0]] : "");
      if (r !== 0) x += w;
    }
  });
  for (const [code, text, x, r] of ARROWS) {
    const acts = owners(keys, code);
    keyShape(g, x * U, (r + 0.4) * U, U - G, U - G, acts, focus, colors, text, acts.length ? ACTION_GLYPHS[acts[0]] : "");
  }
  return root;
}

export function padSVG(pad, focus, colors) {
  const W = 620;
  const H = 330;
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "device", role: "img", "aria-label": "controller bindings" });
  root.append(svg("rect", { x: 0, y: 0, width: W, height: H, fill: THEME.plate }));
  root.append(svg("path", { d: `M0 0H${W - 18}L${W} 18V${H}H0Z`, fill: "none", stroke: THEME.plateEdge, "stroke-width": 2 }));
  const body = "M150 92 L250 80 H370 L470 92 L540 132 L585 262 L560 300 L500 300 L440 240 H180 L120 300 L60 300 L35 262 L80 132 Z";
  root.append(svg("path", { d: body, fill: "#202226", stroke: "#3a3d45", "stroke-width": 2 }));
  root.append(svg("path", { d: "M250 80 H370 L380 100 H240 Z", fill: "#2a2d33" }));

  const part = (name, shape, label, lx, ly) => {
    const acts = owners(pad, name);
    const a = acts[0];
    const dim = focus && !acts.includes(focus);
    const g = svg("g", { opacity: a && dim ? 0.28 : 1 });
    const el = shape();
    el.setAttribute("fill", a ? colors[a] : "#2e3137");
    el.setAttribute("stroke", a ? "#0d0e10" : "#44474f");
    el.setAttribute("stroke-width", 1.5);
    g.append(el);
    g.append(svg("text", { x: lx, y: ly, fill: a ? THEME.ink : THEME.label, "text-anchor": "middle", "dominant-baseline": "central",
      "font-family": "JetBrains Mono", "font-size": 12, "font-weight": 700 }, a ? ACTION_GLYPHS[a] : label));
    if (acts.length) g.append(svg("title", {}, acts.map((x) => ACTION_LABELS[x]).join(", ")));
    root.append(g);
  };
  const poly = (pts) => () => svg("polygon", { points: pts.map((p) => p.join(",")).join(" ") });
  const rect = (x, y, w, h) => () => svg("rect", { x, y, width: w, height: h });
  const diamond = (cx, cy, r) => poly([[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]]);
  const oct = (cx, cy, r) => {
    const k = r * 0.41;
    return poly([[cx - k, cy - r], [cx + k, cy - r], [cx + r, cy - k], [cx + r, cy + k], [cx + k, cy + r], [cx - k, cy + r], [cx - r, cy + k], [cx - r, cy - k]]);
  };

  part("b6", poly([[150, 44], [232, 36], [236, 62], [150, 70]]), "LT", 192, 54);
  part("b7", poly([[470, 44], [388, 36], [384, 62], [470, 70]]), "RT", 428, 54);
  part("b4", poly([[136, 76], [240, 66], [244, 82], [150, 94]]), "LB", 192, 80);
  part("b5", poly([[484, 76], [380, 66], [376, 82], [470, 94]]), "RB", 428, 80);

  const lx = 160, ly = 150;
  part("a1-", poly([[lx - 14, ly - 34], [lx + 14, ly - 34], [lx, ly - 46]]), "", lx, ly - 38);
  part("a1+", poly([[lx - 14, ly + 34], [lx + 14, ly + 34], [lx, ly + 46]]), "", lx, ly + 38);
  part("a0-", poly([[lx - 34, ly - 14], [lx - 34, ly + 14], [lx - 46, ly]]), "", lx - 38, ly);
  part("a0+", poly([[lx + 34, ly - 14], [lx + 34, ly + 14], [lx + 46, ly]]), "", lx + 38, ly);
  part("b10", oct(lx, ly, 26), "LS", lx, ly);

  const dx = 240, dy = 220, a = 15, l = 38;
  part("b12", poly([[dx - a, dy - a], [dx - a, dy - l], [dx + a, dy - l], [dx + a, dy - a], [dx, dy - 4]]), "↑", dx, dy - 26);
  part("b13", poly([[dx - a, dy + a], [dx - a, dy + l], [dx + a, dy + l], [dx + a, dy + a], [dx, dy + 4]]), "↓", dx, dy + 26);
  part("b14", poly([[dx - a, dy - a], [dx - l, dy - a], [dx - l, dy + a], [dx - a, dy + a], [dx - 4, dy]]), "←", dx - 26, dy);
  part("b15", poly([[dx + a, dy - a], [dx + l, dy - a], [dx + l, dy + a], [dx + a, dy + a], [dx + 4, dy]]), "→", dx + 26, dy);

  const fx = 460, fy = 150, s = 32;
  part("b3", diamond(fx, fy - s, 17), "Y", fx, fy - s);
  part("b2", diamond(fx - s, fy, 17), "X", fx - s, fy);
  part("b1", diamond(fx + s, fy, 17), "B", fx + s, fy);
  part("b0", diamond(fx, fy + s, 17), "A", fx, fy + s);

  const rx = 380, ry = 220;
  part("a3-", poly([[rx - 12, ry - 30], [rx + 12, ry - 30], [rx, ry - 41]]), "", rx, ry - 34);
  part("a3+", poly([[rx - 12, ry + 30], [rx + 12, ry + 30], [rx, ry + 41]]), "", rx, ry + 34);
  part("a2-", poly([[rx - 30, ry - 12], [rx - 30, ry + 12], [rx - 41, ry]]), "", rx - 34, ry);
  part("a2+", poly([[rx + 30, ry - 12], [rx + 30, ry + 12], [rx + 41, ry]]), "", rx + 34, ry);
  part("b11", oct(rx, ry, 22), "RS", rx, ry);

  part("b8", rect(268, 136, 30, 14), "", 283, 143);
  part("b9", rect(322, 136, 30, 14), "", 337, 143);
  root.append(svg("text", { x: 283, y: 165, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 9 }, "BACK"));
  root.append(svg("text", { x: 337, y: 165, fill: THEME.label, "text-anchor": "middle", "font-family": "JetBrains Mono", "font-size": 9 }, "START"));
  return root;
}
