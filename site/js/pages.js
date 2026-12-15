import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SDF_STEPS, files, resetKeys } from "./store.js";
import { ACTION_COLORS, fmtTime } from "./game.js";
import { drawBlock, drawPiece } from "./blocks.js";
import { ACTION_GLYPHS, keyboardSVG, padSVG } from "./devices.js";
import { Attract, icon, modeRecords } from "./console.js";

export const MODES = [
  { name: "40L Sprint", short: "Sprint", sub: "Clear 40 lines as fast as you can.", mode: 1, goal: 40, tint: 1, art: "sprint", icon: "sprint", key: "sprint" },
  { name: "Blitz", sub: "Two minutes. Score as much as you can; it speeds up every 10 lines.", mode: 4, goal: 120, tint: 3, art: "blitz", icon: "blitz", key: "blitz" },
  { name: "Cheese 100", short: "Cheese", sub: "A hundred rows of garbage to dig through.", mode: 2, goal: 100, tint: 2, art: "cheese", icon: "cheese", key: "cheese100" },
  { name: "Zen", sub: "No goal, no clock pressure. Just stack.", mode: 0, goal: 0, tint: 6, art: "zen", icon: "zen", key: "zen" },
  { name: "Versus", sub: "Battle Cold Clear 2 head to head: garbage, spins, combos and all.", mode: 3, goal: 0, tint: 7, art: "versus", icon: "versus", key: "versus" },
];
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
    if (page !== "play") this.attract?.stop();
    document.body.classList.toggle("console-on", page === "play");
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
    const first = this.root.querySelector(".card.on, .mode, button, [tabindex='0'], input");
    first?.focus({ preventScroll: true });
  }

  focusables() {
    const scope = this.app.drawerOpen ? document.getElementById("drawer") : this.root;
    return [...scope.querySelectorAll("button, [tabindex='0'], input, textarea")].filter((e) => e.offsetParent && e.tabIndex !== -1);
  }

  padNav(name) {
    if (this.current === "play" && this.consoleNav) {
      const dir = { b14: [-1, 0], "a0-": [-1, 0], b15: [1, 0], "a0+": [1, 0], b12: [0, -1], "a1-": [0, -1], b13: [0, 1], "a1+": [0, 1] }[name];
      if (dir) { this.consoleNav(dir); return; }
      if (name === "b0") { (document.activeElement?.closest?.(".console") ? document.activeElement : null)?.click(); return; }
    }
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
    const app = this.app;
    const s = app.settings;
    this.selected ??= s.mode;
    const a = JSON.parse(app.wasm.about_info());
    const name = el("b", { class: "fname" });
    const sub = el("span", { class: "fsub" });
    const lastPill = el("b", {});
    const runsPill = el("b", {}, "0");
    const left = el("canvas", { class: "attract", width: 200, height: 400 });
    const right = el("canvas", { class: "attract", width: 200, height: 400 });
    const vs = el("span", { class: "vs" }, "VS");
    const youTag = el("span", { class: "btag" }, s.name || "YOU");
    const ccTag = el("span", { class: "btag cc" }, "COLD CLEAR");
    const boards = el("div", { class: "boards" }, el("div", { class: "bslot" }, left, youTag), vs, el("div", { class: "bslot two" }, right, ccTag));
    const start = el("button", { class: "go", onclick: () => app.start(this.selected) }, icon("versus", "ico"), el("span", {}, "Start"), el("kbd", {}, "Enter"));
    const cards = MODES.map((m, i) => el("button", {
      class: "card", style: `--i:${i}`, "data-mode": i,
      onclick: () => (this.selected === i ? app.start(i) : select(i)), onfocus: () => select(i),
    }, icon(m.icon), el("span", { class: "cname" }, m.short ?? m.name), el("kbd", {}, String(i + 1)), el("i", { class: "cable" })));
    let records = {};
    let demos = [];
    let shown = null;
    const select = (i) => {
      const changed = shown !== null && shown !== i;
      shown = i;
      this.selected = i;
      const m = MODES[i];
      cards.forEach((c, j) => c.classList.toggle("on", j === i));
      name.textContent = m.name;
      sub.textContent = m.sub;
      const r = records[m.key] ?? { runs: 0, last: "" };
      lastPill.textContent = r.last || "—";
      start.querySelector("svg").replaceWith(icon(m.icon, "ico"));
      const versus = m.key === "versus";
      boards.classList.toggle("solo", !versus);
      root?.classList.toggle("solo", !versus);
      if (changed) sweep();
      demos.forEach((d) => d.stop());
      demos = [new Attract(left, app.skin, m.art === "cheese" ? 7 : 0)];
      if (versus) demos.push(new Attract(right, app.skin, 0));
      this.attract = { stop: () => demos.forEach((d) => d.stop()) };
    };
    let root = null;
    const fx = el("div", { class: "fx", "aria-hidden": "true" },
      el("b", { class: "s1" }), el("b", { class: "s2" }), el("b", { class: "s3" }),
      ...Array.from({ length: 60 }, (_, k) => {
        const c = k % 12;
        const r = Math.floor(k / 12);
        return el("i", { style: `left:${5 + c * 8.2}%;top:${10 + r * 19}%;--d:${(Math.abs(c - 5.5) * 0.035 + r * 0.02).toFixed(3)}s` });
      }));
    const sweep = () => {
      if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      fx.classList.remove("run");
      void fx.offsetWidth;
      fx.classList.add("run");
      app.audio.unlock();
      app.audio.play("menu");
    };
    select(this.selected);
    modeRecords().then((r) => {
      records = r;
      runsPill.textContent = String(Object.values(r).reduce((n, x) => n + x.runs, 0));
      if (left.isConnected) select(this.selected);
    });
    const settingsTab = (t) => () => { this.settingsTab = t; this.show("settings"); };
    const TILES = [
      ["Handling", "settings", settingsTab(0)], ["Controls", "controls", settingsTab(1)],
      ["Skins", "skins", settingsTab(4)], ["Sound", "sound", settingsTab(3)],
      ["Replays", "replays", () => this.show("replays")], ["Scoring", "scoring", () => this.show("scoring")],
      ["LAN Room", "lan", () => this.show("lan")], ["About", "about", () => this.show("about")],
    ];
    const tiles = TILES.map(([label, ic, go], i) => el("button", { class: "tile", style: `--r:${i >> 1};--c:${i & 1}`, "data-tile": i, onclick: go }, icon(ic), el("span", {}, label)));
    const sdfText = s.sdf >= SDF_INSTANT ? "Instant" : `${s.sdf}×`;
    const scoring = JSON.parse(app.wasm.scoring());
    const PREVIEWS = [
      () => ["How pieces move when you hold a direction.", [["DAS", `${s.das} ms`], ["ARR", `${s.arr} ms`], ["Soft drop", sdfText]]],
      () => ["Keyboard and controller bindings.", ACTION_ORDER.map((a) => [ACTION_LABELS[a], (s.keys[a] || []).map(keyLabel).join("  ") || "—"])],
      () => ["Block style for every board.", [["Skin", app.settings.skin]], "skin"],
      () => ["Sound pack, voice and volume.", [["Volume", `${s.volume}%`], ["Voice", s.voice], ["Pack", s.pack || "Built in"]]],
      () => ["Watch, export or delete your recent rounds.", [["Saved", "…"]], "replays"],
      () => ["How lines turn into attack.", scoring.rows.slice(0, 8).map(([k, v]) => [k, String(v)])],
      () => ["Play a friend on your network. One room code, no server.", [["Name", s.name], ["Bag", ["7-bag", "14-bag", "Random"][s.randomizer] ?? "7-bag"]]],
      () => [`${a.name} v${a.version}`, [["License", a.license], ["Bot", a.bot.name], ["Built with", (a.languages || []).join(", ")]]],
    ];
    const tview = el("div", { class: "tview" });
    let viewing = null;
    const preview = (t) => {
      const i = t ? Number(t.dataset.tile) : null;
      if (i === viewing) return;
      viewing = i;
      root.classList.toggle("viewing", i !== null);
      if (i === null) {
        name.textContent = MODES[this.selected].name;
        sub.textContent = MODES[this.selected].sub;
        fplayText.textContent = "Click the board to play";
        return;
      }
      const [sub2, rows, art] = PREVIEWS[i]();
      name.textContent = TILES[i][0];
      sub.textContent = sub2;
      fplayText.textContent = "Click to open";
      const list = el("dl", {}, rows.map(([k, v]) => [el("dt", {}, k), el("dd", {}, v)]).flat());
      tview.replaceChildren(list);
      if (art === "skin") {
        const c = el("canvas", { width: 300, height: 220 });
        const ctx = c.getContext("2d");
        for (let k = 1; k <= 7; k++) drawPiece(ctx, app.wasm.piece_cells(k), k, 22 + ((k - 1) % 3) * 92, 24 + Math.floor((k - 1) / 3) * 66, 18, app.skin);
        tview.append(c);
      }
      if (art === "replays") this.replayEntries().then((e) => {
        if (viewing !== i) return;
        list.replaceChildren(...[["Saved", String(e.length)], ...e.slice(0, 6).map((x) => [x.info.mode, x.info.result])].map(([k, v]) => [el("dt", {}, k), el("dd", {}, v)]).flat());
      });
    };
    const nameField = el("input", { type: "text", value: s.name, maxlength: 16, "aria-label": "player name", "data-key": "console-name",
      onchange: (e) => { app.set("name", e.target.value.trim() || s.name); youTag.textContent = s.name; } });
    const notice = app.canResume()
      ? el("button", { class: "notice live", onclick: () => app.resume() }, el("span", { class: "ntag" }, "In progress"), el("b", {}, "Resume"), el("span", {}, app.resumeSummary()))
      : el("button", { class: "notice", onclick: () => this.show("lan") }, el("span", { class: "ntag" }, "LAN"), el("b", {}, "Play a friend"), el("span", {}, "One room code, no server"));
    const fplayText = el("span", {}, "Click the board to play");
    const activate = () => (viewing === null ? app.start(this.selected) : TILES[viewing][2]());
    const frame = el("div", { class: "frame", role: "button", tabindex: 0, "aria-label": "start the selected mode",
      onclick: activate, onkeydown: (e) => { if (e.key === "Enter" || e.key === " ") { activate(); e.preventDefault(); e.stopPropagation(); } } },
      el("i", { class: "corner tl" }), el("i", { class: "corner tr" }), el("i", { class: "corner bl" }), el("i", { class: "corner br" }),
      el("i", { class: "mark ml" }), el("i", { class: "mark mr" }),
      el("div", { class: "well" }, boards,
        el("div", { class: "fhead" }, name, sub),
        tview,
        el("div", { class: "fplay" }, el("i"), fplayText)));
    const ring = el("div", { class: "fring", "aria-hidden": "true" }, el("i", { class: "tl" }), el("i", { class: "tr" }), el("i", { class: "bl" }), el("i", { class: "br" }));
    root = el("section", { class: `console${MODES[this.selected].key === "versus" ? "" : " solo"}` },
      el("div", { class: "stage" }, fx, ring,
        el("i", { class: "plus", style: "left:3%;top:4%" }), el("i", { class: "plus", style: "left:60%;top:7%" }), el("i", { class: "plus", style: "left:93%;top:46%" }),
        el("i", { class: "plus", style: "left:28%;top:93%" }), el("i", { class: "plus", style: "left:78%;top:95%" }), el("i", { class: "plus", style: "left:36%;top:15%" }),
        el("i", { class: "sweep s1" }), el("i", { class: "sweep s2" }),
        el("header", { class: "topl" },
          el("div", { class: "brand" }, el("span", { class: "logo" }, el("i"), el("i"), el("i"), el("i")), el("b", {}, "RICELTRIS"), el("span", {}, `v${a.version}`)),
          el("nav", { class: "quick" },
            el("button", { title: "Settings", onclick: settingsTab(0) }, icon("settings")),
            el("button", { title: "Replays", onclick: () => this.show("replays") }, icon("replays")),
            el("button", { title: "About", onclick: () => this.show("about") }, icon("about")))),
        el("div", { class: "pills" },
          el("span", { class: "pill" }, el("small", {}, "Last"), lastPill),
          el("span", { class: "pill" }, el("small", {}, "Runs"), runsPill),
          el("span", { class: "pill bag" }, el("small", {}, "Bag"), seg(["7", "14", "Rnd"], s.randomizer, (i) => { app.set("randomizer", i); this.redraw(); }))),
        notice,
        el("nav", { class: "cards" }, cards),
        frame,
        el("div", { class: "under" }, start,
          el("button", { class: "go alt", onclick: () => this.show("lan") }, icon("lan", "ico"), el("span", {}, "LAN Room"), el("kbd", {}, "L"))),
        el("div", { class: "tiles" }, tiles),
        el("footer", { class: "badge" },
          el("div", { class: "avatar" }, el("canvas", { width: 64, height: 64 })),
          el("div", { class: "who" }, el("label", {}, "Player"), nameField, el("i", { class: "bar" }))),
        el("div", { class: "foot" }, el("span", {}, el("i", { class: "dot" }), "P2P · no server"), el("span", {}, "Rust core · WASM"))));
    const av = root.querySelector(".avatar canvas").getContext("2d");
    const t = app.wasm.piece_cells(6);
    for (let i = 0; i < t.length; i += 2) drawBlock(av, 8 + t[i] * 12, 20 + t[i + 1] * 12, 12, 12, 6, app.skin);
    const stage = root.querySelector(".stage");
    let hovered = null;
    let lastXY = "";
    const focused = () => (stage.contains(document.activeElement) && document.activeElement.matches("button, .frame") ? document.activeElement : null);
    const target = () => (hovered?.isConnected ? hovered : null) || focused() || frame;
    stage.addEventListener("pointermove", (e) => {
      const xy = `${e.screenX},${e.screenY}`;
      if (xy === lastXY || e.pointerType === "touch") return;
      lastXY = xy;
      const over = e.target.closest("button, .frame");
      if (over && stage.contains(over)) hovered = over;
    });
    const follow = () => {
      if (!stage.isConnected) return;
      const t = target();
      if (t.classList.contains("tile")) preview(t);
      else if (t !== frame) preview(null);
      const sr = stage.getBoundingClientRect();
      const k = root.classList.contains("fitted") ? sr.width / 1600 : 1;
      const r = t.getBoundingClientRect();
      const pad = t === frame ? 22 : 9;
      ring.style.cssText = `left:${(r.left - sr.left) / k - pad}px;top:${(r.top - sr.top) / k - pad}px;width:${r.width / k + pad * 2}px;height:${r.height / k + pad * 2}px`;
      requestAnimationFrame(follow);
    };
    requestAnimationFrame(follow);
    this.selectMode = (i) => cards[i].focus();
    root.addEventListener("pointermove", (e) => {
      if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      root.style.setProperty("--sx", (e.clientX / innerWidth - 0.5).toFixed(3));
      root.style.setProperty("--sy", (e.clientY / innerHeight - 0.5).toFixed(3));
    });
    const fit = () => {
      if (!stage.isConnected) { removeEventListener("resize", fit); return; }
      const wide = innerWidth >= 900 && innerWidth / innerHeight >= 1.15;
      root.classList.toggle("fitted", wide);
      stage.style.transform = wide ? `scale(${Math.min(innerWidth / 1600, innerHeight / 900)})` : "";
    };
    addEventListener("resize", fit);
    requestAnimationFrame(fit);
    fit();
    this.consoleNav = (dir) => {
      const cur = (hovered?.isConnected ? hovered : null) || focused() || cards[this.selected];
      hovered = null;
      if (dir[0] === 0 && cur.classList.contains("card")) {
        cards[(this.selected + (dir[1] > 0 ? 1 : MODES.length - 1)) % MODES.length].focus();
        return;
      }
      const c = cur.getBoundingClientRect();
      const [cx, cy] = [c.left + c.width / 2, c.top + c.height / 2];
      const gap = (lo, hi, v) => (v < lo ? lo - v : v > hi ? v - hi : 0);
      let best = null;
      let bestScore = Infinity;
      for (const n of [...cards, frame, ...tiles, ...root.querySelectorAll(".under button, .notice")]) {
        if (n === cur || !n.getClientRects().length) continue;
        const r = n.getBoundingClientRect();
        if ((r.left + r.width / 2 - cx) * dir[0] + (r.top + r.height / 2 - cy) * dir[1] <= 4) continue;
        const along = dir[0] ? gap(r.left, r.right, cx) : gap(r.top, r.bottom, cy);
        const perp = dir[0] ? gap(r.top, r.bottom, cy) : gap(r.left, r.right, cx);
        const score = along + 2.5 * perp;
        if (score < bestScore) { bestScore = score; best = n; }
      }
      if (best?.classList.contains("card") && !cur.classList.contains("card")) best = cards[this.selected];
      best?.focus();
    };
    this.consoleKeys = (e) => {
      if (["INPUT", "TEXTAREA"].includes(e.target.tagName)) return false;
      const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.code];
      if (dir) { this.consoleNav(dir); return true; }
      if (e.code === "Enter" && hovered?.isConnected && hovered !== document.activeElement) { hovered.click(); return true; }
      if (e.code === "Tab") hovered = null;
      if (e.code === "Enter" && !(document.activeElement?.tagName === "BUTTON" && !document.activeElement.classList.contains("card"))) {
        app.start(this.selected);
        return true;
      }
      if (e.code === "KeyL") { this.show("lan"); return true; }
      return false;
    };
    return [root];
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

  drawerTabs() {
    return this.app.net.room && (this.app.net.info?.host || this.app.net.info?.welcomed) ? [...DRAWER_TABS, ["Room", "roomRules"]] : DRAWER_TABS;
  }

  drawerRoom() {
    return this.drawerTabs()[this.drawerTab]?.[1] === "roomRules";
  }

  roomRules() {
    return [this.app.net.rules(el, box, btn, seg, row)];
  }

  renderDrawer() {
    const d = document.getElementById("drawer");
    const y = d.scrollTop;
    const list = this.drawerTabs();
    if (this.drawerTab >= list.length) this.drawerTab = 0;
    const tabs = el("div", { class: "tabs" }, list.map(([label], i) => el("button", {
      class: i === this.drawerTab ? "on" : "", onclick: () => { this.drawerTab = i; this.renderDrawer(); },
    }, label)));
    const paused = !this.app.net.room;
    d.replaceChildren(
      el("div", { class: "dhead" }, el("b", {}, "Settings"), el("span", { class: "live" }, paused ? "GAME PAUSED" : "LIVE · GAME RUNNING"),
        el("button", { class: "chip-btn", onclick: () => this.app.closeDrawer() }, el("span", {}, "Close"), el("kbd", {}, "Tab"))),
      tabs, ...this[list[this.drawerTab][1]](true));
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
    const hud = box("Input display",
      row("Show", seg(["Off", "On"], s.input_hud ? 1 : 0, (i) => { this.app.set("input_hud", i === 1); this.redraw(); }), "the buttons you press, beside the board in solo play and replays"));
    if (compact) return [hud, box("Bindings", table, el("div", { class: "bar" }, reset)), box("Keyboard", kb), box("Controller", pad), legend];
    return [hud, box("Keyboard", kb), box("Controller", pad), legend,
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
