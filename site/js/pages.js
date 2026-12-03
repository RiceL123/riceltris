import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SDF_STEPS, files, resetKeys } from "./store.js";
import { ACTION_COLORS, fmtTime } from "./game.js";
import { drawBlock, drawPiece } from "./blocks.js";

export const MODES = [
  { name: "40L Sprint", sub: "clear 40 lines as fast as you can", mode: 1, goal: 40, tint: 1 },
  { name: "Cheese 10", sub: "dig through 10 garbage rows", mode: 2, goal: 10, tint: 3 },
  { name: "Cheese 18", sub: "dig through 18 garbage rows", mode: 2, goal: 18, tint: 5 },
  { name: "Cheese 100", sub: "a hundred rows of garbage", mode: 2, goal: 100, tint: 2 },
  { name: "Zen", sub: "no goal, no pressure", mode: 0, goal: 0, tint: 6 },
  { name: "Versus", sub: "battle Cold Clear, garbage and all", mode: 3, goal: 0, tint: 7 },
];
const RANDOMIZERS = ["7-bag", "14-bag", "Random"];
const TABS = [["play", "Play"], ["lan", "LAN"], ["replays", "Replays"], ["scoring", "Scoring"], ["settings", "Settings"], ["about", "About"]];
const SETTING_TABS = ["Handling", "Controls", "Cold Clear", "Sound & Skin"];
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

const KEY_ROWS = [
  ["Escape", "", "F1", "F2", "F3", "F4", "", "F5", "F6", "F7", "F8", "", "F9", "F10", "F11", "F12"],
  ["Backquote", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal", "Backspace"],
  ["Tab", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight", "Backslash"],
  ["CapsLock", "KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "Enter"],
  ["ShiftLeft", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash", "ShiftRight", "", "ArrowUp"],
  ["ControlLeft", "MetaLeft", "AltLeft", "Space", "AltRight", "MetaRight", "ControlRight", "", "ArrowLeft", "ArrowDown", "ArrowRight"],
];
const KEY_LABEL = {
  Escape: "Esc", Backquote: "`", Minus: "-", Equal: "=", Backspace: "Bksp", Tab: "Tab", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", CapsLock: "Caps", Semicolon: ";", Quote: "'", Enter: "Enter", ShiftLeft: "Shift", ShiftRight: "Shift",
  Comma: ",", Period: ".", Slash: "/", ControlLeft: "Ctrl", ControlRight: "Ctrl", MetaLeft: "Meta", MetaRight: "Meta",
  AltLeft: "Alt", AltRight: "Alt", Space: "      Space       ", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
};
const PAD_LABEL = {
  b0: "A", b1: "B", b2: "X", b3: "Y", b4: "LB", b5: "RB", b6: "LT", b7: "RT", b8: "Back", b9: "Start", b10: "LS", b11: "RS",
  b12: "D↑", b13: "D↓", b14: "D←", b15: "D→", "a0-": "L←", "a0+": "L→", "a1-": "L↑", "a1+": "L↓",
  "a2-": "R←", "a2+": "R→", "a3-": "R↑", "a3+": "R↓",
};

export function keyLabel(code) {
  if (KEY_LABEL[code]) return KEY_LABEL[code].trim();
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

function btn(label, onclick, cls = "") {
  return el("button", { class: cls, onclick }, `[ ${label} ]`);
}

function seg(labels, current, pick) {
  return el("span", { class: "seg" }, labels.map((l, i) => el("button", { class: i === current ? "on" : "", onclick: () => pick(i) }, ` ${l} `)));
}

function row(label, control, hint = "") {
  return el("div", { class: "row" }, el("label", {}, label), control, el("span", { class: "hint" }, hint));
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
  const wrap = el("span", { class: "stepper", tabindex: 0, onkeydown: (e) => {
    if (e.key === "ArrowLeft") { nudge(-1); e.preventDefault(); }
    if (e.key === "ArrowRight") { nudge(1); e.preventDefault(); }
  } }, el("button", { tabindex: -1, onclick: () => nudge(-1) }, "‹"), out, el("button", { tabindex: -1, onclick: () => nudge(1) }, "›"));
  return wrap;
}

function ago(t) {
  const d = Math.floor(Date.now() / 1000) - t;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} h ago`;
  if (d < 604800) return `${Math.floor(d / 86400)} days ago`;
  return new Date(t * 1000).toISOString().slice(0, 10);
}

export class Pages {
  constructor(app) {
    this.app = app;
    this.current = "play";
    this.settingsTab = 0;
    this.root = document.getElementById("page");
    this.nav = document.getElementById("nav");
    this.capturing = null;
    for (const [id, label] of TABS) {
      this.nav.append(el("button", { "data-tab": id, onclick: () => this.show(id) }, label));
    }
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

  focusFirst() {
    const first = this.root.querySelector("button, [tabindex='0'], input");
    first?.focus({ preventScroll: true });
  }

  padNav(name) {
    const items = [...this.root.querySelectorAll("button, [tabindex='0'], input")].filter((e) => e.offsetParent && e.tabIndex !== -1);
    const i = items.indexOf(document.activeElement);
    if (name === "b12" || name === "a1-") items[Math.max(0, i - 1)]?.focus();
    if (name === "b13" || name === "a1+") items[Math.min(items.length - 1, i + 1)]?.focus();
    if (name === "b0") document.activeElement?.click();
    if (name === "b1") this.back();
    if (name === "b4" || name === "b5") {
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
    if (this.current !== "play") this.show("play");
    else if (this.app.canResume()) this.app.resume();
  }

  build(page) {
    switch (page) {
      case "play": return this.play();
      case "lan": return this.app.net.page(el, box, btn, seg, row);
      case "replays": return this.replays();
      case "scoring": return this.scoring();
      case "settings": return this.settings();
      case "about": return this.about();
    }
    return [];
  }

  play() {
    const s = this.app.settings;
    const cards = MODES.map((m, i) => el("button", {
      class: `card${s.mode === i ? " current" : ""}`,
      style: `--tint:${this.app.skin.colors[m.tint]}`,
      onclick: () => this.app.start(i),
    }, el("kbd", {}, String(i + 1)), el("b", {}, m.name), el("span", {}, m.sub)));
    const out = [el("h1", {}, "play"), el("p", { class: "lede" }, "Pick a mode. Number keys work too. Esc brings you back here mid-game.")];
    if (this.app.canResume()) out.push(btn(`continue ${this.app.resumeSummary()}`, () => this.app.resume(), "accent"));
    out.push(el("div", { class: "grid" }, cards));
    out.push(box("pieces", seg(RANDOMIZERS, s.randomizer, (i) => { this.app.set("randomizer", i); this.show(); }),
      el("span", { class: "hint muted" }, "   applies from the next game")));
    out.push(box("against a friend", el("p", { class: "muted", style: "margin:0 0 8px" }, "LAN or VPN, no server: swap two codes."), btn("LAN match", () => this.show("lan"), "accent")));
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
    const list = el("div", {}, el("p", { class: "muted" }, "loading…"));
    this.replayEntries().then((entries) => {
      if (!entries.length) {
        list.replaceChildren(el("p", { class: "muted" }, "Nothing yet. Finish a round and it is saved here."));
        return;
      }
      list.replaceChildren(el("table", { class: "t" },
        el("tr", {}, el("th", {}, "mode"), el("th", {}, "result"), el("th", {}, "when"), el("th", {}, "")),
        entries.map((e) => el("tr", {},
          el("td", {}, e.info.mode), el("td", {}, e.info.result), el("td", { class: "muted" }, ago(e.info.date)),
          el("td", { style: "text-align:right" },
            btn("watch", () => this.app.watch(e.text), "accent"),
            btn("save", () => download(`${e.key}.rrp`, e.text)),
            btn("delete", async () => { await files.delete("replays", e.key); this.refresh("replays"); }, "danger"))))));
    });
    const importer = el("input", { type: "file", accept: ".rrp,text/plain", hidden: true, onchange: async (ev) => {
      for (const f of ev.target.files) await files.put("replays", `${Math.floor(Date.now() / 1000)}-${f.name.replace(/\.rrp$/, "")}`, await f.text());
      this.refresh("replays");
    } });
    return [el("h1", {}, "replays"), el("p", { class: "lede" }, "Every finished round is kept in this browser (last 100)."),
      box("saved", list, el("div", { class: "bar" }, btn("open a replay file", () => importer.click()), importer))];
  }

  scoring() {
    const sc = JSON.parse(this.app.wasm.scoring());
    const colors = this.app.skin.colors;
    const rows = sc.rows.map(([name, n]) => {
      const tint = name.startsWith("T-Spin") ? colors[6] : name === "Quad" ? colors[1] : name.startsWith("Other") ? colors[5] : "var(--text)";
      return el("tr", {}, el("td", {}, el("span", { class: "chip", style: `color:${tint}` }, "█"), " ", name), el("td", { class: `n${n ? "" : " zero"}` }, String(n)));
    });
    const top = Math.max(...sc.combo);
    const bars = [];
    for (let level = top; level >= 1; level--) {
      bars.push(sc.combo.map((v) => (v >= level ? "██ " : "   ")).join(""));
    }
    bars.push(sc.combo.map((_, i) => String(i).padEnd(2) + (i === sc.combo.length - 1 ? "+" : " ")).join(""));
    return [el("h1", {}, "scoring"),
      el("p", { class: "lede" }, "Lines sent to your opponent. Attacks cancel garbage waiting on your own board first; the rest is sent."),
      box("clears", el("table", { class: "t" }, rows)),
      box("bonuses", el("table", { class: "t" },
        el("tr", {}, el("td", {}, "Back-to-back (quad or spin in a row)"), el("td", { class: "n" }, `+${sc.b2b}`)),
        el("tr", {}, el("td", {}, "All clear"), el("td", { class: "n" }, `+${sc.all_clear}`)))),
      box("combo bonus", el("pre", { class: "art", style: "color:var(--accent)" }, bars.join("\n")),
        el("p", { class: "muted", style: "margin:6px 0 0" }, `bonus by combo count: ${sc.combo.map((v, i) => `${i}:+${v}`).join("  ")}`))];
  }

  settings() {
    const tabs = seg(SETTING_TABS, this.settingsTab, (i) => { this.settingsTab = i; this.show("settings"); });
    const body = [this.handling, this.controls, this.coldClear, this.soundSkin][this.settingsTab].call(this);
    return [el("h1", {}, "settings"), tabs, ...body];
  }

  handling() {
    const s = this.app.settings;
    return [box("handling",
      row("DAS", stepper(s.das, { lo: 0, hi: 500, onchange: (v) => this.app.set("das", v) }), "ms before auto-shift"),
      row("ARR", stepper(s.arr, { lo: 0, hi: 100, onchange: (v) => this.app.set("arr", v) }), "ms per column, 0 is instant"),
      row("SDF", stepper(s.sdf, { ladder: SDF_STEPS, fmt: (v) => (v >= SDF_INSTANT ? "∞" : `${v}×`), onchange: (v) => this.app.set("sdf", v) }), "soft drop speed")),
    box("pieces", seg(RANDOMIZERS, s.randomizer, (i) => { this.app.set("randomizer", i); this.show(); }))];
  }

  controls() {
    const s = this.app.settings;
    const art = el("div", {});
    const draw = (focus) => art.replaceChildren(this.keyboardArt(focus), this.padArt(focus));
    draw(null);
    const table = el("table", { class: "t" }, el("tr", {}, el("th", {}, "action"), el("th", {}, "keyboard"), el("th", {}, "controller"), el("th", {}, "")));
    for (const a of ACTION_ORDER) {
      const color = ACTION_COLORS[a];
      const keys = el("button", { onclick: () => capture("key"), onmouseenter: () => draw(a), onfocus: () => draw(a) }, s.keys[a].map(keyLabel).join("  ") || "—");
      const pads = el("button", { onclick: () => capture("pad"), onmouseenter: () => draw(a), onfocus: () => draw(a) }, s.pad[a].map((p) => PAD_LABEL[p] || p).join("  ") || "—");
      const capture = (kind) => {
        const b = kind === "key" ? keys : pads;
        b.textContent = kind === "key" ? "press a key…" : "press a button…";
        b.classList.add("accent");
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
          this.show("settings");
        } };
      };
      table.append(el("tr", {},
        el("td", {}, el("span", { class: "chip", style: `color:${color}` }, "■"), " ", ACTION_LABELS[a]),
        el("td", {}, keys), el("td", {}, pads),
        el("td", {}, el("button", { class: "muted", onclick: () => { s.keys[a] = []; s.pad[a] = []; this.app.save(); this.show("settings"); } }, "clear"))));
    }
    return [box("layout", art), box("bindings", table,
      el("div", { class: "bar" }, btn("reset to defaults", () => { resetKeys(s); this.app.save(); this.show("settings"); })))];
  }

  keyboardArt(focus) {
    const s = this.app.settings;
    const owner = (code) => ACTION_ORDER.filter((a) => s.keys[a].includes(code));
    const pre = el("pre", { class: "art" });
    for (const keys of KEY_ROWS) {
      for (const code of keys) {
        if (!code) { pre.append("   "); continue; }
        const label = KEY_LABEL[code] ?? keyLabel(code);
        const acts = owner(code);
        const a = acts[0];
        const dim = focus && !acts.includes(focus);
        const style = a ? `background:${ACTION_COLORS[a]};color:#0b0d12;opacity:${dim ? 0.35 : 1}` : "color:var(--faint)";
        pre.append(el("span", { style, title: acts.map((x) => ACTION_LABELS[x]).join(", ") }, `[${label}]`), " ");
      }
      pre.append("\n");
    }
    return pre;
  }

  padArt(focus) {
    const s = this.app.settings;
    const W = 44;
    const tokens = [
      [0, 5, "b6"], [0, 33, "b7"], [1, 5, "b4"], [1, 33, "b5"],
      [3, 7, "a1-"], [3, 17, "b8"], [3, 24, "b9"], [3, 34, "b3"],
      [4, 4, "a0-"], [4, 8, "b10"], [4, 12, "a0+"], [4, 30, "b2"], [4, 38, "b1"],
      [5, 7, "a1+"], [5, 34, "b0"],
      [6, 9, "b12"], [6, 26, "a3-"],
      [7, 5, "b14"], [7, 13, "b15"], [7, 22, "a2-"], [7, 26, "b11"], [7, 30, "a2+"],
      [8, 9, "b13"], [8, 26, "a3+"],
    ];
    const frame = { 2: "┌" + "─".repeat(W - 2) + "┐", 9: "└" + "─".repeat(W - 2) + "┘" };
    const pre = el("pre", { class: "art", style: "margin-top:14px" });
    for (let r = 0; r <= 9; r++) {
      if (frame[r]) { pre.append("  " + frame[r] + "\n"); continue; }
      const inBox = r > 2 && r < 9;
      let col = 0;
      pre.append(inBox ? "  │" : "   ");
      col = 1;
      for (const [tr, tc, name] of tokens.filter((t) => t[0] === r).sort((a, b) => a[1] - b[1])) {
        if (tc > col) pre.append(" ".repeat(tc - col));
        const acts = ACTION_ORDER.filter((a) => s.pad[a].includes(name));
        const a = acts[0];
        const dim = focus && !acts.includes(focus);
        const label = `[${PAD_LABEL[name]}]`;
        pre.append(el("span", { style: a ? `background:${ACTION_COLORS[a]};color:#0b0d12;opacity:${dim ? 0.35 : 1}` : "color:var(--faint)" }, label));
        col = Math.max(col, tc) + [...label].length;
      }
      if (inBox) pre.append(" ".repeat(Math.max(0, W - 1 - col)) + "│");
      pre.append("\n");
    }
    return pre;
  }

  coldClear() {
    const s = this.app.settings;
    const params = JSON.parse(this.app.session.bot_params());
    const cap = "1M";
    const rows = BOT_PARAMS.map(([key, label, lo, hi, step, hint]) => row(label, stepper(params[key], {
      lo, hi, step, ladder: key === "node_limit" ? NODE_LADDER : null,
      fmt: key === "node_limit" ? (v) => (v <= 0 ? `${cap} (max)` : `${Math.floor(v / 1000)}k`) : (v) => (step < 1 ? Number(v).toFixed(step < 0.1 ? 2 : 1) : String(v)),
      onchange: (v) => { this.app.session.set_bot_param(key, v); s.bot_params[key] = v; this.app.save(); },
    }), hint));
    return [box("pace",
      row("Pace", seg(["turn-based", "real-time"], s.bot_turn_based ? 0 : 1, (i) => { this.app.set("bot_turn_based", i === 0); this.show(); }), "turn-based: one piece for each of yours"),
      row("Speed", stepper(s.bot_pps, { lo: 0.2, hi: 10, step: 0.1, fmt: (v) => `${v.toFixed(1)} pps`, onchange: (v) => this.app.set("bot_pps", v) }), "when real-time"),
      row("Think", stepper(s.bot_think, { lo: 0, hi: 5000, step: 50, fmt: (v) => `${v} ms`, onchange: (v) => this.app.set("bot_think", v) }), "pause before each move")),
    box("engine", ...rows, el("div", { class: "bar" }, btn("reset engine", () => { this.app.session.reset_bot_params(); s.bot_params = {}; this.app.save(); this.show(); })))];
  }

  soundSkin() {
    const s = this.app.settings;
    const voices = JSON.parse(this.app.wasm.sound_voices());
    const packs = el("span", { class: "seg" });
    files.keys("sounds").then((names) => {
      packs.replaceChildren(seg(["none", ...names], names.indexOf(s.pack) + 1, async (i) => {
        this.app.set("pack", i === 0 ? "" : names[i - 1]);
        await this.app.audio.loadPack(s.pack);
        this.app.audio.play("line_clear", 4);
        this.show();
      }));
    });
    const packInput = el("input", { type: "file", accept: "audio/*,.ogg,.wav,.mp3", multiple: true, hidden: true, onchange: async (ev) => {
      const out = {};
      for (const f of ev.target.files) out[f.name] = await f.arrayBuffer();
      const name = prompt("Name this sound pack", "my pack") || "pack";
      await files.put("sounds", name, out);
      this.app.set("pack", name);
      await this.app.audio.loadPack(name);
      this.show();
    } });
    const skinInput = el("input", { type: "file", accept: "image/*", hidden: true, onchange: async (ev) => {
      const f = ev.target.files[0];
      if (!f) return;
      await files.put("skins", f.name, await f.arrayBuffer());
      this.app.set("skin", `file:${f.name}`);
      await this.app.loadSkin();
      this.show();
    } });
    const grid = el("div", { class: "skins" });
    this.app.skinChoices().then((choices) => {
      for (const c of choices) {
        const canvas = el("canvas", { width: 380, height: 144 });
        const current = s.skin === c.id;
        const card = el("button", { class: `skin${current ? " current" : ""}`, onclick: async () => {
          this.app.set("skin", c.id);
          await this.app.loadSkin();
          this.show();
        } }, canvas, el("div", { class: "name" }, el("span", {}, c.name), current ? el("span", { class: "use" }, "IN USE") : null));
        grid.append(card);
        c.load().then((skin) => {
          if (!skin) return;
          const ctx = canvas.getContext("2d");
          const size = 36;
          drawPiece(ctx, this.app.wasm.piece_cells(6), 6, 12, 8, size, skin);
          drawBlock(ctx, 12 + 5 * size, 8 + size, size, size, 6, skin, true);
          for (let k = 1; k <= 8; k++) drawBlock(ctx, 12 + (k - 1) * 44, 92, 40, 40, k, skin);
        });
      }
    });
    return [box("sound",
      row("Volume", stepper(s.volume, { lo: 0, hi: 100, step: 5, fmt: (v) => (v ? `${v}%` : "off"), onchange: (v) => { this.app.set("volume", v); this.app.audio.unlock(); this.app.audio.setVolume(v); this.app.audio.play("rotate"); } }), "0 mutes"),
      row("Voice", seg(voices, voices.indexOf(s.voice), (i) => { this.app.set("voice", voices[i]); this.app.audio.setVoice(); this.app.audio.unlock(); this.app.audio.play("line_clear", 4); this.show(); }), "built-in synthesized sounds"),
      row("Sound pack", packs, "TETR.IO PLUS names: harddrop.ogg, clearquad.wav…"),
      el("div", { class: "bar" }, btn("import sound files", () => packInput.click()), packInput)),
    box("skin", grid, el("div", { class: "bar" }, btn("import image skin", () => skinInput.click()), skinInput,
      el("span", { class: "muted" }, "Jstris (9:1) or TETR.IO legacy (372×30) strips")))];
  }

  about() {
    const a = JSON.parse(this.app.wasm.about_info());
    const credit = (c, big) => el("tr", {},
      el("td", {}, el("a", { href: c.url, target: "_blank", rel: "noopener" }, c.name), el("div", { class: "muted" }, `by ${c.author}`)),
      el("td", {}, c.role), el("td", { class: "n", style: big ? "" : "color:var(--dim);font-weight:500" }, c.license));
    return [el("h1", {}, "about"),
      el("pre", { class: "art", style: "color:var(--accent);margin-bottom:14px" },
        " ▄█▄   r i c e l t r i s\n ▀▀▀   v" + a.version),
      el("p", { class: "lede" }, "A falling-block puzzle game that runs here, on the desktop and in the terminal. Rules, replays and sync live in one Rust core compiled to WebAssembly; this page is a thin, server-free shell around it."),
      box("opponent", el("table", { class: "t" }, credit(a.bot, true))),
      box("built with", el("table", { class: "t" }, a.libraries.map((c) => credit(c)))),
      box("languages", el("p", { style: "margin:0" }, a.languages.map((l) => `[ ${l} ]`).join("  "))),
      box("license", el("p", { style: "margin:0" }, `${a.license}. Source: `, el("a", { href: a.repository, target: "_blank", rel: "noopener" }, a.repository)))];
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
