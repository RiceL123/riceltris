import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SDF_STEPS, files, resetKeys } from "./store.js";
import { ACTION_COLORS, fmtTime } from "./game.js";
import { drawBlock, drawPiece } from "./blocks.js";
import { ACTION_GLYPHS, keyboardSVG, padSVG } from "./devices.js";

export const MODES = [
  { name: "40L Sprint", sub: "Clear 40 lines as fast as you can.", mode: 1, goal: 40, tint: 1, art: "sprint" },
  { name: "Cheese 10", sub: "Dig through 10 rows of garbage.", mode: 2, goal: 10, tint: 3, art: "cheese" },
  { name: "Cheese 18", sub: "Dig through 18 rows of garbage.", mode: 2, goal: 18, tint: 5, art: "cheese" },
  { name: "Cheese 100", sub: "A hundred rows. Bring snacks.", mode: 2, goal: 100, tint: 2, art: "cheese" },
  { name: "Zen", sub: "No goal, no clock pressure.", mode: 0, goal: 0, tint: 6, art: "zen" },
  { name: "Versus", sub: "Battle Cold Clear 2 head to head: garbage, spins, combos and all.", mode: 3, goal: 0, tint: 7, art: "versus" },
];
const MODE_ORDER = [5, 0, 1, 2, 3, 4];
const RANDOMIZERS = ["7-bag", "14-bag", "Random"];
const TABS = [["play", "Play"], ["lan", "LAN"], ["replays", "Replays"], ["scoring", "Scoring"], ["settings", "Settings"], ["about", "About"]];
const SETTING_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "coldClear"], ["Sound", "sound"], ["Skin", "skins"]];
const DRAWER_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Sound", "sound"], ["Skin", "skins"]];
const NODE_LADDER = [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 250000, 500000, 1000000];
const BOT_PARAMS = [
  ["node_limit", "Search limit", 0, 1000000, 1000, "nodes per move"],
  ["exploration", "Exploration", 0, 5, 0.05, "search breadth"],
  ["holes", "Holes", -20, 20, 0.1, "penalty"],
  ["height", "Height", -20, 20, 0.1, "penalty"],
  ["well_depth", "Well depth", -20, 20, 0.1, "reward"],
  ["quad", "Quad", -20, 20, 0.1, "reward"],
  ["tspin_double", "T-spin double", -20, 20, 0.1, "reward"],
  ["combo", "Combo", -20, 20, 0.1, "reward"],
  ["back_to_back", "Back-to-back", -20, 20, 0.1, "reward"],
  ["all_clear", "All clear", -50, 50, 0.5, "reward"],
];

const KEY_LABEL = {
  Escape: "Esc", Backquote: "`", Minus: "-", Equal: "=", Backspace: "Bksp", Tab: "Tab", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", CapsLock: "Caps", Semicolon: ";", Quote: "'", Enter: "Enter", ShiftLeft: "LShift", ShiftRight: "RShift",
  Comma: ",", Period: ".", Slash: "/", ControlLeft: "LCtrl", ControlRight: "RCtrl", MetaLeft: "Meta", MetaRight: "Meta",
  AltLeft: "LAlt", AltRight: "RAlt", Space: "Space", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
};
const PAD_LABEL = {
  b0: "A", b1: "B", b2: "X", b3: "Y", b4: "LB", b5: "RB", b6: "LT", b7: "RT", b8: "Back", b9: "Start", b10: "LS", b11: "RS",
  b12: "D↑", b13: "D↓", b14: "D←", b15: "D→", "a0-": "L←", "a0+": "L→", "a1-": "L↑", "a1+": "L↓",
  "a2-": "R←", "a2+": "R→", "a3-": "R↑", "a3+": "R↓",
};

export function keyLabel(code) {
  if (KEY_LABEL[code]) return KEY_LABEL[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  return code;
}

function el(tag, attrs = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") e.className = v;
    else if (k === "style") e.style.cssText = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== undefined && v !== null && v !== false) e.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat()) if (c !== null && c !== undefined && c !== false) e.append(c);
  return e;
}

function box(title, ...children) {
  return el("section", { class: "box" }, title ? el("span", { class: "title" }, title) : null, ...children);
}

const BTN_CLASS = { accent: "btn primary", danger: "btn danger", "": "btn" };

function btn(label, onclick, cls = "") {
  return el("button", { class: BTN_CLASS[cls] ?? `btn ${cls}`, onclick }, label);
}

function seg(labels, current, pick) {
  return el("span", { class: "seg" }, labels.map((l, i) => el("button", { class: i === current ? "on" : "", onclick: () => pick(i) }, l)));
}

function row(label, control, hint = "") {
  return el("div", { class: "row" }, el("label", {}, label), control, el("span", { class: "hint" }, hint));
}

function head(idx, section, title, lede) {
  return el("header", { class: "head" },
    el("div", { class: "kicker" }, el("span", { class: "idx" }, idx), el("span", {}, section), el("span", { class: "rule" }), el("span", {}, "RCL/TRS")),
    el("h1", {}, title),
    lede ? el("p", { class: "lede" }, lede) : null);
}

function stepper(value, { lo, hi, step = 1, ladder = null, fmt = (v) => String(v), onchange }) {
  const out = el("output", {}, fmt(value));
  let v = value;
  const nudge = (d) => {
    if (ladder) {
      let i = 0;
      ladder.forEach((x, j) => { if (x <= v + 1e-6) i = j; });
      v = ladder[Math.max(0, Math.min(ladder.length - 1, i + d))];
    } else {
      v = Math.max(lo, Math.min(hi, Math.round((v + d * step) / step) * step));
      v = Number(v.toFixed(4));
    }
    out.textContent = fmt(v);
    onchange(v);
  };
  return el("span", { class: "stepper", tabindex: 0, onkeydown: (e) => {
    if (e.key === "ArrowLeft") { nudge(-1); e.preventDefault(); }
    if (e.key === "ArrowRight") { nudge(1); e.preventDefault(); }
  } }, el("button", { tabindex: -1, onclick: () => nudge(-1), "aria-label": "less" }, "−"), out, el("button", { tabindex: -1, onclick: () => nudge(1), "aria-label": "more" }, "+"));
}

function ago(t) {
  const d = Math.floor(Date.now() / 1000) - t;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} h ago`;
  if (d < 604800) return `${Math.floor(d / 86400)} days ago`;
  return new Date(t * 1000).toISOString().slice(0, 10);
}

function rng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

function modeArt(canvas, m, skin, cells) {
  const ctx = canvas.getContext("2d");
  const S = 16;
  const cols = Math.floor(canvas.width / S);
  const rows = Math.floor(canvas.height / S);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = "rgba(255,255,255,0.06)";
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) ctx.fillRect(x * S + S / 2 - 1, y * S + S / 2 - 1, 2, 2);
  const r = rng(m.goal * 31 + m.mode * 7 + 3);
  const put = (x, y, k) => drawBlock(ctx, x * S, y * S, S, S, k, skin);
  if (m.art === "cheese") {
    const n = Math.min(rows - 4, Math.round(Math.log2(m.goal) * 1.6) - 2);
    ctx.globalAlpha = 0.6;
    for (let y = rows - n; y < rows; y++) {
      const hole = 2 + Math.floor(r() * (cols - 3));
      for (let x = 2; x < cols; x++) if (x !== hole) put(x, y, 8);
    }
    ctx.globalAlpha = 1;
    drawPiece(ctx, cells[m.tint], m.tint, (cols - 5) * S, (rows - n - 4) * S, S, skin);
  } else if (m.art === "sprint") {
    for (let y = rows - 5; y < rows; y++) for (let x = 2; x < cols; x++) if (x !== cols - 2) put(x, y, 1 + Math.floor(r() * 7));
    for (let y = 2; y < 6; y++) put(cols - 2, y, 1);
    ctx.fillStyle = "rgba(255,255,255,0.18)";
    for (let i = 0; i < 4; i++) ctx.fillRect((cols - 2) * S + 4 + i * 3, 0, 1, 2 * S - 2);
  } else if (m.art === "zen") {
    drawPiece(ctx, cells[6], 6, (cols - 6) * S, 3 * S, S, skin);
    drawPiece(ctx, cells[4], 4, (cols - 3) * S, (rows - 3) * S, S, skin);
    drawPiece(ctx, cells[2], 2, (cols - 8) * S, (rows - 3) * S, S, skin);
  } else {
    const mid = Math.floor(cols / 2);
    for (let x = 1; x < cols; x++) {
      if (x === mid) continue;
      const h = x < mid ? 3 + Math.floor(r() * 4) : 2 + Math.floor(r() * 5);
      for (let y = rows - h; y < rows; y++) put(x, y, x < mid && y > rows - 3 ? 8 : 1 + Math.floor(r() * 7));
    }
    ctx.fillStyle = "#ffe100";
    ctx.fillRect(mid * S + S / 2 - 2, (rows - 7) * S, 4, 7 * S);
  }
  const fade = ctx.createLinearGradient(0, 0, canvas.width * 0.7, 0);
  fade.addColorStop(0, "rgba(27,29,33,1)");
  fade.addColorStop(1, "rgba(27,29,33,0)");
  ctx.fillStyle = fade;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
}

export class Pages {
  constructor(app) {
    this.app = app;
    this.current = "play";
    this.settingsTab = 0;
    this.drawerTab = 0;
    this.root = document.getElementById("page");
    this.nav = document.getElementById("nav");
    this.capturing = null;
    TABS.forEach(([id, label], i) => {
      this.nav.append(el("button", { "data-tab": id, onclick: () => this.show(id) }, el("i", {}, String(i + 1).padStart(2, "0")), label));
    });
    document.getElementById("build").textContent = `v${JSON.parse(app.wasm.about_info()).version}`;
  }

  show(page = this.current) {
    this.current = page;
    for (const b of this.nav.children) b.classList.toggle("active", b.dataset.tab === page);
    document.getElementById("resume").hidden = !this.app.canResume();
    this.root.replaceChildren(...this.build(page));
    window.scrollTo(0, 0);
    this.focusFirst();
  }

  refresh(page) {
    if (this.current === page && !this.app.playing) {
      const y = window.scrollY;
      const active = document.activeElement;
      const key = active?.dataset?.key;
      const caret = key ? [active.selectionStart, active.selectionEnd] : null;
      this.root.replaceChildren(...this.build(page));
      window.scrollTo(0, y);
      const again = key && this.root.querySelector(`[data-key="${CSS.escape(key)}"]`);
      if (again) {
        again.focus({ preventScroll: true });
        again.setSelectionRange(...caret);
      }
    }
  }

  redraw() {
    if (this.app.drawerOpen) this.renderDrawer();
    else {
      const y = window.scrollY;
      this.root.replaceChildren(...this.build(this.current));
      window.scrollTo(0, y);
    }
  }

  focusFirst() {
    const first = this.root.querySelector(".mode, button, [tabindex='0'], input");
    first?.focus({ preventScroll: true });
  }

  focusables() {
    const scope = this.app.drawerOpen ? document.getElementById("drawer") : this.root;
    return [...scope.querySelectorAll("button, [tabindex='0'], input")].filter((e) => e.offsetParent && e.tabIndex !== -1);
  }

  padNav(name) {
    const items = this.focusables();
    const i = items.indexOf(document.activeElement);
    if (name === "b12" || name === "a1-") items[Math.max(0, i - 1)]?.focus();
    if (name === "b13" || name === "a1+") items[Math.min(items.length - 1, i + 1)]?.focus();
    if (name === "b0") document.activeElement?.click();
    if (name === "b1") this.back();
    if ((name === "b4" || name === "b5") && !this.app.drawerOpen) {
      const ids = TABS.map((t) => t[0]);
      this.show(ids[(ids.indexOf(this.current) + (name === "b5" ? 1 : ids.length - 1)) % ids.length]);
    }
    if (document.activeElement?.classList.contains("stepper")) {
      const key = name === "b14" || name === "a0-" ? "ArrowLeft" : name === "b15" || name === "a0+" ? "ArrowRight" : null;
      if (key) document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key }));
    }
  }

  back() {
    if (this.capturing) return;
    if (this.app.drawerOpen) this.app.closeDrawer();
    else if (this.current !== "play") this.show("play");
    else if (this.app.canResume()) this.app.resume();
  }

  build(page) {
    switch (page) {
      case "play": return this.play();
      case "lan": {
        const out = this.app.net.page(el, box, btn, seg, row);
        if (out[0]?.tagName === "H1") {
          const lede = out[1]?.classList?.contains("lede") ? out[1].textContent : "";
          out.splice(0, lede ? 2 : 1, head("02", "Local network", "LAN", lede));
        }
        return out;
      }
      case "replays": return this.replays();
      case "scoring": return this.scoring();
      case "settings": return this.settings();
      case "about": return this.about();
    }
    return [];
  }

  play() {
    const s = this.app.settings;
    const cells = [null, ...Array.from({ length: 7 }, (_, k) => this.app.wasm.piece_cells(k + 1))];
    const tiles = MODE_ORDER.map((i) => {
      const m = MODES[i];
      const hero = i === 5;
      const canvas = el("canvas", { width: hero ? 400 : 208, height: hero ? 352 : 176 });
      const tile = el("button", {
        class: `mode${hero ? " hero" : ""}`,
        style: `--tint:${this.app.skin.colors[m.tint]}`,
        onclick: () => this.app.start(i),
      }, canvas,
      el("span", { class: "idx" }, el("b", {}, `[${i + 1}]`), ` MODE ${String(i + 1).padStart(2, "0")}`),
      s.mode === i ? el("span", { class: "tag last" }, "last played") : null,
      el("span", { class: "name" }, m.name),
      el("span", { class: "sub" }, m.sub),
      hero ? el("span", { class: "btn primary go" }, "Start match") : null);
      modeArt(canvas, m, this.app.skin, cells);
      return tile;
    });
    const out = [head("01", "Mode select", "Play", "Pick a mode, or press 1–6. Esc steps back here mid-game; Tab opens settings beside the board without leaving it.")];
    if (this.app.canResume()) {
      out.push(el("div", { class: "continue" }, el("span", { class: "tag" }, "paused"), el("span", { class: "what" }, this.app.resumeSummary()),
        btn("Resume", () => this.app.resume(), "accent")));
    }
    out.push(el("div", { class: "modes" }, tiles));
    out.push(el("h2", {}, "Piece order"));
    out.push(el("div", { class: "bar", style: "margin-top:0" }, seg(RANDOMIZERS, s.randomizer, (i) => { this.app.set("randomizer", i); this.redraw(); }),
      el("span", { class: "muted" }, "Applies from the next game.")));
    out.push(el("h2", {}, "Multiplayer"));
    out.push(el("div", { class: "cta" },
      el("div", { class: "big" }, "Play", el("br"), "a friend"),
      el("p", {}, "Up to eight players over your LAN, a VPN like WireGuard or Tailscale, or a forwarded port. No accounts, no server: browser, desktop and terminal all play together."),
      btn("Open LAN", () => this.show("lan"))));
    return out;
  }

  async replayEntries() {
    const keys = (await files.keys("replays")).sort().reverse();
    const out = [];
    for (const k of keys) {
      const text = await files.get("replays", k);
      const info = JSON.parse(this.app.wasm.replay_summary(text));
      if (!info.error) out.push({ key: k, text, info });
    }
    return out;
  }

  replays() {
    const list = el("div", {}, el("p", { class: "muted" }, "Loading…"));
    this.replayEntries().then((entries) => {
      if (!entries.length) {
        list.replaceChildren(el("p", { class: "muted", style: "margin:0" }, "Nothing yet. Finish a round and it is saved here."));
        return;
      }
      list.replaceChildren(el("table", { class: "t" },
        el("tr", {}, el("th", {}, "Mode"), el("th", {}, "Result"), el("th", {}, "When"), el("th", {}, "")),
        entries.map((e) => el("tr", {},
          el("td", { style: "font:600 16px var(--display);letter-spacing:.06em;text-transform:uppercase" }, e.info.mode),
          el("td", { class: "mono" }, e.info.result), el("td", { class: "muted" }, ago(e.info.date)),
          el("td", { style: "text-align:right;white-space:nowrap" },
            btn("Watch", () => this.app.watch(e.text), "small"), " ",
            btn("Save", () => download(`${e.key}.rrp`, e.text), "small ghost"), " ",
            btn("Delete", async () => { await files.delete("replays", e.key); this.refresh("replays"); }, "small danger"))))));
    });
    const importer = el("input", { type: "file", accept: ".rrp,text/plain", hidden: true, onchange: async (ev) => {
      for (const f of ev.target.files) await files.put("replays", `${Math.floor(Date.now() / 1000)}-${f.name.replace(/\.rrp$/, "")}`, await f.text());
      this.refresh("replays");
    } });
    return [head("03", "Archive", "Replays", "Every finished round is kept in this browser, the latest 100. Watch with ← → to seek, ↑ ↓ for speed, Space to pause."),
      box("Saved rounds", list, el("div", { class: "bar" }, btn("Open a replay file", () => importer.click()), importer))];
  }

  scoring() {
    const sc = JSON.parse(this.app.wasm.scoring());
    const colors = this.app.skin.colors;
    const rows = sc.rows.map(([name, n]) => {
      const tint = name.startsWith("T-Spin") ? colors[6] : name === "Quad" ? colors[1] : name.startsWith("Other") ? colors[5] : "#121316";
      return el("tr", {}, el("td", {}, el("span", { class: "chip", style: `background:${tint}` }), name), el("td", { class: `n${n ? "" : " zero"}` }, String(n)));
    });
    const top = Math.max(...sc.combo, 1);
    const chart = el("div", { class: "combo" }, sc.combo.map((v, i) => el("div", { class: v >= top ? "hot" : "" },
      el("em", {}, v ? `+${v}` : ""), el("b", { style: `height:${(v / top) * 110}px` }), el("span", {}, i === sc.combo.length - 1 ? `${i}+` : String(i)))));
    return [head("04", "Reference", "Scoring", "Lines sent to your opponent. Attacks cancel garbage waiting on your own board first; whatever is left is sent."),
      el("div", { class: "grid" },
        box("Clears", el("table", { class: "t" }, el("tr", {}, el("th", {}, "Clear"), el("th", { style: "text-align:right" }, "Lines")), rows)),
        el("div", { class: "stack" },
          box("Bonuses", el("table", { class: "t" },
            el("tr", {}, el("td", {}, "Back-to-back", el("div", { class: "muted", style: "font-size:13px" }, "quads or spins in a row")), el("td", { class: "n" }, `+${sc.b2b}`)),
            el("tr", {}, el("td", {}, "All clear", el("div", { class: "muted", style: "font-size:13px" }, "empty the board")), el("td", { class: "n" }, `+${sc.all_clear}`)))),
          box("Combo bonus", chart, el("p", { class: "muted", style: "margin:10px 0 0;font-size:13px" }, "Extra lines by combo count: consecutive pieces that each clear at least one line.")))),
    ];
  }

  settings() {
    const tabs = el("div", { class: "tabs" }, SETTING_TABS.map(([label], i) => el("button", {
      class: i === this.settingsTab ? "on" : "", onclick: () => { this.settingsTab = i; this.redraw(); },
    }, el("i", {}, String(i + 1).padStart(2, "0")), label)));
    const body = this[SETTING_TABS[this.settingsTab][1]]();
    return [head("05", "Configuration", "Settings", "Saved in this browser. Everything except Cold Clear can also be changed mid-game with Tab."), tabs, ...body];
  }

  renderDrawer() {
    const d = document.getElementById("drawer");
    const y = d.scrollTop;
    const tabs = el("div", { class: "tabs" }, DRAWER_TABS.map(([label], i) => el("button", {
      class: i === this.drawerTab ? "on" : "", onclick: () => { this.drawerTab = i; this.renderDrawer(); },
    }, label)));
    const paused = !this.app.net.room;
    d.replaceChildren(
      el("div", { class: "dhead" }, el("b", {}, "Settings"), el("span", { class: "live" }, paused ? "GAME PAUSED" : "LIVE · GAME RUNNING"),
        el("button", { class: "chip-btn", onclick: () => this.app.closeDrawer() }, el("span", {}, "Close"), el("kbd", {}, "Tab"))),
      tabs, ...this[DRAWER_TABS[this.drawerTab][1]](true));
    d.scrollTop = y;
  }

  handling() {
    const s = this.app.settings;
    return [box("Handling",
      row("DAS", stepper(s.das, { lo: 0, hi: 500, fmt: (v) => `${v} ms`, onchange: (v) => this.app.set("das", v) }), "delay before auto-shift"),
      row("ARR", stepper(s.arr, { lo: 0, hi: 100, fmt: (v) => (v ? `${v} ms` : "instant"), onchange: (v) => this.app.set("arr", v) }), "time per column while shifting"),
      row("SDF", stepper(s.sdf, { ladder: SDF_STEPS, fmt: (v) => (v >= SDF_INSTANT ? "instant" : `${v}×`), onchange: (v) => this.app.set("sdf", v) }), "soft drop speed")),
    box("Piece order", seg(RANDOMIZERS, s.randomizer, (i) => { this.app.set("randomizer", i); this.redraw(); }),
      el("p", { class: "muted", style: "margin:10px 0 0;font-size:13px" }, "Applies from the next game."))];
  }

  controls(compact) {
    const s = this.app.settings;
    const kb = el("div", {});
    const pad = el("div", {});
    const legend = el("div", { class: "legend" });
    const draw = (focus) => {
      kb.replaceChildren(keyboardSVG(s.keys, focus, ACTION_COLORS, keyLabel));
      pad.replaceChildren(padSVG(s.pad, focus, ACTION_COLORS));
      legend.replaceChildren(...ACTION_ORDER.map((a) => el("span", { class: !focus || focus === a ? "on" : "" },
        el("i", { style: `background:${ACTION_COLORS[a]}` }), ACTION_LABELS[a])));
    };
    draw(null);
    const table = el("table", { class: "t" }, el("tr", {}, el("th", {}, "Action"), el("th", {}, "Keyboard"), el("th", {}, "Controller"), compact ? null : el("th", {}, "")));
    for (const a of ACTION_ORDER) {
      const caps = (list, label) => (list.length ? list.map((n) => el("span", { class: "keycap" }, label(n))) : [el("span", { class: "muted" }, "—")]);
      const keys = el("button", { class: "bind", title: "Click, then press a key to add it", onclick: () => capture("key") }, caps(s.keys[a], keyLabel));
      const pads = el("button", { class: "bind", title: "Click, then press a controller button", onclick: () => capture("pad") }, caps(s.pad[a], (p) => PAD_LABEL[p] || p));
      const capture = (kind) => {
        const b = kind === "key" ? keys : pads;
        b.replaceChildren(kind === "key" ? "press a key…" : "press a button…");
        b.classList.add("listening");
        draw(a);
        this.capturing = true;
        this.app.input.capture = { kind, done: (name) => {
          this.app.input.capture = null;
          this.capturing = false;
          if (name) {
            const map = kind === "key" ? s.keys : s.pad;
            for (const other of ACTION_ORDER) map[other] = map[other].filter((n) => n !== name);
            map[a] = [...map[a], name].slice(-4);
            this.app.save();
          }
          this.redraw();
        } };
      };
      const tr = el("tr", { onmouseenter: () => draw(a), onmouseleave: () => draw(null) },
        el("td", { style: "white-space:nowrap" }, el("span", { class: "icon", style: `background:${ACTION_COLORS[a]}` }, ACTION_GLYPHS[a]), compact ? null : ACTION_LABELS[a]),
        el("td", {}, keys), el("td", {}, pads),
        compact ? null : el("td", { style: "text-align:right" }, btn("Clear", () => { s.keys[a] = []; s.pad[a] = []; this.app.save(); this.redraw(); }, "small ghost")));
      tr.title = ACTION_LABELS[a];
      table.append(tr);
    }
    const reset = btn("Reset to defaults", () => { resetKeys(s); this.app.save(); this.redraw(); }, "small");
    if (compact) return [box("Bindings", table, el("div", { class: "bar" }, reset)), box("Keyboard", kb), box("Controller", pad), legend];
    return [el("div", { class: "grid", style: "grid-template-columns:minmax(0,1.45fr) minmax(0,1fr);margin-top:22px" },
      box("Keyboard", kb), box("Controller", pad)), legend,
    box("Bindings", table, el("div", { class: "bar" }, reset, el("span", { class: "muted" }, "Click a binding and press a key or button to add it; up to four each.")))];
  }

  coldClear() {
    const s = this.app.settings;
    const params = JSON.parse(this.app.session.bot_params());
    const rows = BOT_PARAMS.map(([key, label, lo, hi, step, hint]) => row(label, stepper(params[key], {
      lo, hi, step, ladder: key === "node_limit" ? NODE_LADDER : null,
      fmt: key === "node_limit" ? (v) => (v <= 0 ? "1M (max)" : `${Math.floor(v / 1000)}k`) : (v) => (step < 1 ? Number(v).toFixed(step < 0.1 ? 2 : 1) : String(v)),
      onchange: (v) => { this.app.session.set_bot_param(key, v); s.bot_params[key] = v; this.app.save(); },
    }), hint));
    return [box("Pace",
      row("Pace", seg(["Turn-based", "Real-time"], s.bot_turn_based ? 0 : 1, (i) => { this.app.set("bot_turn_based", i === 0); this.redraw(); }), "turn-based: one piece for each of yours"),
      row("Speed", stepper(s.bot_pps, { lo: 0.2, hi: 10, step: 0.1, fmt: (v) => `${v.toFixed(1)} pps`, onchange: (v) => this.app.set("bot_pps", v) }), "when real-time"),
      row("Think", stepper(s.bot_think, { lo: 0, hi: 5000, step: 50, fmt: (v) => `${v} ms`, onchange: (v) => this.app.set("bot_think", v) }), "pause before each move")),
    box("Engine weights", ...rows, el("div", { class: "bar" }, btn("Reset engine", () => { this.app.session.reset_bot_params(); s.bot_params = {}; this.app.save(); this.redraw(); }, "small")))];
  }

  sound() {
    const s = this.app.settings;
    const voices = JSON.parse(this.app.wasm.sound_voices());
    const packs = el("span", {});
    files.keys("sounds").then((names) => {
      packs.replaceChildren(seg(["None", ...names], names.indexOf(s.pack) + 1, async (i) => {
        this.app.set("pack", i === 0 ? "" : names[i - 1]);
        await this.app.audio.loadPack(s.pack);
        this.app.audio.play("line_clear", 4);
        this.redraw();
      }));
    });
    const packInput = el("input", { type: "file", accept: "audio/*,.ogg,.wav,.mp3", multiple: true, hidden: true, onchange: async (ev) => {
      const out = {};
      for (const f of ev.target.files) out[f.name] = await f.arrayBuffer();
      const name = prompt("Name this sound pack", "my pack") || "pack";
      await files.put("sounds", name, out);
      this.app.set("pack", name);
      await this.app.audio.loadPack(name);
      this.redraw();
    } });
    return [box("Sound",
      row("Volume", stepper(s.volume, { lo: 0, hi: 100, step: 5, fmt: (v) => (v ? `${v}%` : "muted"), onchange: (v) => { this.app.set("volume", v); this.app.audio.unlock(); this.app.audio.setVolume(v); this.app.audio.play("rotate"); } }), ""),
      row("Voice", seg(voices, voices.indexOf(s.voice), (i) => { this.app.set("voice", voices[i]); this.app.audio.setVoice(); this.app.audio.unlock(); this.app.audio.play("line_clear", 4); this.redraw(); }), "built-in synthesized sounds"),
      row("Pack", packs, "files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…"),
      el("div", { class: "bar" }, btn("Import sound files", () => packInput.click(), "small"), packInput))];
  }

  skins() {
    const s = this.app.settings;
    const skinInput = el("input", { type: "file", accept: "image/*", hidden: true, onchange: async (ev) => {
      const f = ev.target.files[0];
      if (!f) return;
      await files.put("skins", f.name, await f.arrayBuffer());
      this.app.set("skin", `file:${f.name}`);
      await this.app.loadSkin();
      this.redraw();
    } });
    const grid = el("div", { class: "skins" });
    this.app.skinChoices().then((choices) => {
      for (const c of choices) {
        const canvas = el("canvas", { width: 360, height: 150 });
        const current = s.skin === c.id;
        grid.append(el("button", { class: `skin${current ? " current" : ""}`, onclick: async () => {
          this.app.set("skin", c.id);
          await this.app.loadSkin();
          this.redraw();
        } }, canvas, el("div", { class: "name" }, el("span", {}, c.name), current ? el("span", { class: "mono", style: "font-size:11px" }, "■ IN USE") : null)));
        c.load().then((skin) => {
          if (!skin) return;
          const ctx = canvas.getContext("2d");
          ctx.fillStyle = "#1b1d21";
          ctx.fillRect(0, 0, 360, 150);
          const size = 30;
          drawPiece(ctx, this.app.wasm.piece_cells(6), 6, 20, 22, size, skin);
          drawBlock(ctx, 20 + 5 * size, 22 + size, size, size, 6, skin, true);
          drawBlock(ctx, 20 + 6 * size, 22 + size, size, size, 6, skin, true);
          for (let k = 1; k <= 8; k++) drawBlock(ctx, 20 + (k - 1) * 40, 100, 36, 36, k, skin);
        });
      }
    });
    return [box("Skin", grid, el("div", { class: "bar" }, btn("Import image skin", () => skinInput.click(), "small"), skinInput,
      el("span", { class: "muted", style: "font-size:13px" }, "Jstris (9:1) or TETR.IO legacy (372×30) strips")))];
  }

  about() {
    const a = JSON.parse(this.app.wasm.about_info());
    const credit = (c) => el("div", {},
      el("a", { href: c.url, target: "_blank", rel: "noopener" }, c.name),
      el("div", { class: "role" }, `${c.role} · by ${c.author}`),
      el("div", { class: "lic" }, c.license));
    return [head("06", "Credits", "About", "A falling-block puzzle game for the browser, the desktop and the terminal. Rules, replays and netcode live in one Rust core compiled to WebAssembly; this page is a thin shell around it, with no server behind it."),
      el("section", { class: "box dark" }, el("span", { class: "title" }, "Opponent"),
        el("div", { style: "display:flex;gap:24px;align-items:baseline;flex-wrap:wrap" },
          el("a", { href: a.bot.url, target: "_blank", rel: "noopener", style: "font:700 44px/1 var(--display);text-transform:uppercase;color:#fff;text-decoration:none" }, a.bot.name),
          el("span", { style: "color:#a9abb2" }, `${a.bot.role} · by ${a.bot.author} · ${a.bot.license}`))),
      el("h2", {}, "Built with"),
      el("div", { class: "credits" }, a.libraries.map(credit)),
      el("h2", {}, "Languages"),
      el("div", { class: "bar", style: "margin-top:0" }, a.languages.map((l) => el("span", { class: "tag", style: "font-size:14px;padding:5px 10px" }, l))),
      el("h2", {}, "License"),
      el("p", {}, `${a.license}. Source: `, el("a", { href: a.repository, target: "_blank", rel: "noopener" }, a.repository), ` · v${a.version}`)];
  }
}

export function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const a = el("a", { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

export { el, box, btn, seg, row, stepper, fmtTime };
