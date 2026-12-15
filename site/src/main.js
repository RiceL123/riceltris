import init, * as wasm from "../pkg/riceltris_web.js";
import { loadSettings, saveSettings, files, REPLAY_KEEP, SDF_INSTANT, ACTION_ORDER } from "./store.js";
import { Audio } from "./audio.js";
import { Input } from "./input.js";
import { GameScreen, ACTION_COLORS } from "./game.js";
import { Pages, MODES } from "./pages.js";
import { Net } from "./net.js";
import { SessionFeed } from "./feeds.js";
import { drawBlock } from "./blocks.js";

const URL_MODES = ["sprint", "blitz", "cheese100", "zen", "versus"];
const TOUCH_LAYOUT = [
  ["hard_drop", "⤓", 1, 0, "left"], ["move_left", "←", 0, 1, "left"], ["soft_drop", "↓", 1, 1, "left"], ["move_right", "→", 2, 1, "left"],
  ["hold", "H", 0, 0, "right"], ["rotate_180", "⟲", 1, 0, "right"], ["rotate_ccw", "↺", 0, 1, "right"], ["rotate_cw", "↻", 1, 1, "right"],
];

const BRUSHES = [[8, "Garbage (8)"], [1, "I (1)"], [2, "J (2)"], [3, "L (3)"], [4, "O (4)"], [5, "S (5)"], [6, "T (6)"], [7, "Z (7)"], [0, "Erase (0 or right-click)"]];

class App {
  constructor() {
    this.wasm = wasm;
    this.settings = loadSettings();
    this.session = new wasm.Session();
    this.solo = new SessionFeed(this);
    this.feed = this.solo;
    this.playing = false;
    this.played = false;
    this.touchOn = matchMedia("(pointer: coarse)").matches;
    this.audio = new Audio(wasm, this.settings);
    this.input = new Input(this);
    this.stage = document.getElementById("stage");
    this.screen = new GameScreen(this, document.getElementById("screen"));
    this.skin = { style: "flat", colors: [] };
    this.net = new Net(this);
    this.pages = new Pages(this);
    this.touchButtons = new Map();
    this.fingers = new Map();
    this.drawerOpen = false;
    this.last = performance.now();
  }

  async boot() {
    for (const [k, v] of Object.entries(this.settings.bot_params)) this.session.set_bot_param(k, v);
    this.apply();
    await this.loadSkin();
    this.audio.loadPack(this.settings.pack).catch((e) => console.warn(e));
    this.startWorker();
    this.bindKeys();
    this.buildTouch();
    this.buildBrush();
    this.renderBrush();
    document.getElementById("resume").onclick = () => this.resume();
    document.getElementById("menu-button").onclick = () => this.openMenu();
    document.getElementById("logo").onclick = (e) => { e.preventDefault(); this.openMenu("play"); };
    document.getElementById("settings-button").onclick = () => this.toggleDrawer();
    document.getElementById("watch-button").onclick = () => this.watchLast();
    document.getElementById("retry-button").onclick = () => this.retry();
    document.getElementById("practice-button").onclick = () => this.practice();
    document.getElementById("back-button").onclick = () => this.backToReplay();
    addEventListener("paste", (e) => this.pastedCode(e));
    const invite = location.hash.match(/^#join=(RT1-[A-Za-z0-9_-]+)/);
    const q = URL_MODES.indexOf(new URLSearchParams(location.search).get("mode") || "");
    if (invite) {
      history.replaceState(null, "", location.pathname + location.search);
      this.pages.show("lan");
      this.net.join(invite[1]);
    } else if (q >= 0) this.start(q);
    else this.pages.show("play");
    requestAnimationFrame((t) => this.frame(t));
  }

  pastedCode(e) {
    if (this.playing || ["INPUT", "TEXTAREA"].includes(e.target.tagName)) return;
    const text = e.clipboardData?.getData("text") || "";
    const m = text.match(/RT1-[A-Za-z0-9_-]+/);
    if (!m) return;
    e.preventDefault();
    const waiting = this.net.room?.is_host() && this.net.invites.find((i) => !i.connected && !i.waiting && i.code);
    if (waiting) this.net.accept(waiting, m[0]);
    else if (!this.net.room) this.net.join(m[0]);
    this.pages.show("lan");
  }

  startWorker() {
    this.worker = new Worker("cc-worker.js");
    this.worker.onmessage = (e) => this.session.bot_deliver(e.data);
    this.worker.onerror = () => {
      this.worker.terminate();
      this.startWorker();
      this.session.bot_engine_restarted();
    };
  }

  apply() {
    const s = this.settings;
    this.session.set_handling(s.das, s.arr, s.sdf, SDF_INSTANT);
    this.session.set_bot(s.bot_turn_based, s.bot_pps, s.bot_think);
    this.net?.room?.set_handling(s.das, s.arr, s.sdf, SDF_INSTANT);
  }

  set(key, value) {
    this.settings[key] = value;
    this.apply();
    this.save();
  }

  save() {
    saveSettings(this.settings);
  }

  async skinChoices() {
    const builtins = JSON.parse(wasm.builtin_skins()).map((b) => ({ id: b.name, name: b.name, load: async () => ({ style: b.style, colors: b.colors }) }));
    const stored = await files.keys("skins");
    return [...builtins, ...stored.map((name) => ({ id: `file:${name}`, name: name.replace(/\.[^.]+$/, ""), load: () => this.imageSkin(name) }))];
  }

  async imageSkin(name) {
    const bytes = await files.get("skins", name);
    if (!bytes) return null;
    const image = await createImageBitmap(new Blob([bytes]));
    const rects = JSON.parse(wasm.skin_rects(image.width, image.height, "", ""));
    if (!rects) return null;
    const base = JSON.parse(wasm.builtin_skins())[0];
    return { style: base.style, colors: base.colors, image, rects };
  }

  async loadSkin() {
    const choices = await this.skinChoices();
    const pick = choices.find((c) => c.id === this.settings.skin) || choices[0];
    this.skin = (await pick.load()) || (await choices[0].load());
    this.renderBrush();
    this.screen.dirty = true;
  }

  buildBrush() {
    this.brush = 8;
    const bar = document.getElementById("brush");
    bar.append(...BRUSHES.map(([k, label]) => {
      const b = document.createElement("button");
      b.title = label;
      b.dataset.k = k;
      b.append(Object.assign(document.createElement("canvas"), { width: 40, height: 40 }));
      b.onclick = () => { this.brush = k; this.renderBrush(); };
      return b;
    }));
    const canvas = this.screen.canvas;
    let painting = null;
    const paintAt = (e) => {
      const r = canvas.getBoundingClientRect();
      const cell = this.screen.cellAt(e.clientX - r.left, e.clientY - r.top);
      if (cell && this.session.paint(cell.x, cell.y, painting)) this.screen.dirty = true;
      return cell;
    };
    canvas.addEventListener("pointerdown", (e) => {
      if (!this.canPaint() || (e.button !== 0 && e.button !== 2)) return;
      painting = e.button === 2 ? 0 : this.brush;
      if (!paintAt(e)) { painting = null; return; }
      canvas.setPointerCapture(e.pointerId);
      e.preventDefault();
    });
    canvas.addEventListener("pointermove", (e) => { if (painting !== null) paintAt(e); });
    const stop = () => { painting = null; };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
    canvas.addEventListener("contextmenu", (e) => { if (this.canPaint()) e.preventDefault(); });
  }

  renderBrush() {
    if (!this.skin) return;
    for (const b of document.querySelectorAll("#brush button")) {
      const k = Number(b.dataset.k);
      b.classList.toggle("on", k === this.brush);
      const c = b.firstChild;
      const ctx = c.getContext("2d");
      ctx.clearRect(0, 0, c.width, c.height);
      if (k) drawBlock(ctx, 4, 4, 32, 32, k, this.skin);
      else {
        ctx.strokeStyle = "#8b8e96";
        ctx.lineWidth = 3;
        ctx.strokeRect(6, 6, 28, 28);
        ctx.beginPath();
        ctx.moveTo(10, 10); ctx.lineTo(30, 30); ctx.moveTo(30, 10); ctx.lineTo(10, 30);
        ctx.stroke();
      }
    }
  }

  canPaint() {
    return this.playing && !this.net.room && !this.session.in_replay() && !!this.screen.stats.paint;
  }

  syncBrush() {
    const show = this.canPaint();
    const bar = document.getElementById("brush");
    if (bar.hidden === show) bar.hidden = !show;
  }

  start(i) {
    this.net.leave();
    const m = MODES[i];
    this.set("mode", i);
    this.session.reset(Math.random() * 2 ** 52, m.mode, m.goal, this.settings.randomizer);
    this.played = true;
    this.show();
  }

  show() {
    document.activeElement?.blur();
    this.pages.attract?.stop();
    this.audio.unlock();
    this.playing = true;
    this.stage.hidden = false;
    document.body.classList.add("in-game");
    document.getElementById("touch").hidden = !this.touchOn;
    this.screen.resize();
    this.screen.dirty = true;
    this.last = performance.now();
  }

  openDrawer() {
    if (this.drawerOpen) return;
    this.input.releaseAll();
    this.drawerOpen = true;
    this.stage.classList.add("drawer-open");
    document.getElementById("drawer").hidden = false;
    this.pages.renderDrawer();
    this.screen.dirty = true;
  }

  closeDrawer() {
    if (!this.drawerOpen) return;
    if (this.input.capture) this.input.capture.done(null);
    this.drawerOpen = false;
    this.stage.classList.remove("drawer-open");
    document.getElementById("drawer").hidden = true;
    document.activeElement?.blur();
    this.screen.dirty = true;
    this.last = performance.now();
  }

  toggleDrawer() {
    if (this.drawerOpen) this.closeDrawer();
    else this.openDrawer();
  }

  paused() {
    return this.drawerOpen && !this.net.room && !this.session.in_replay();
  }

  openMenu(page) {
    this.closeDrawer();
    this.input.releaseAll();
    this.playing = false;
    this.stage.hidden = true;
    document.body.classList.remove("in-game");
    this.pages.show(page || this.pages.current);
  }

  toggleMenu() {
    if (this.playing) this.openMenu();
    else if (this.canResume()) this.resume();
  }

  canResume() {
    if (this.net.room) return this.net.playing();
    if (this.session.in_replay()) return true;
    const st = this.screen.stats.state;
    return this.played && (st === "countdown" || st === "playing");
  }

  resumeSummary() {
    const s = this.screen.stats;
    return `${this.feed.title(s)} · ${Math.floor(s.time_ms / 1000)}s in`;
  }

  resume() {
    this.show();
  }

  async roundOver() {
    if (this.feed.inReplay() || this.session.in_practice()) return;
    if (this.net.room) {
      this.net.saveReplay();
      return;
    }
    const now = Math.floor(Date.now() / 1000);
    const key = `${now}-${URL_MODES[this.settings.mode] || "lan"}`;
    try {
      this.lastReplay = this.session.replay_text(now);
      await files.put("replays", key, this.lastReplay);
      const keys = (await files.keys("replays")).sort();
      for (const k of keys.slice(0, Math.max(0, keys.length - REPLAY_KEEP))) await files.delete("replays", k);
    } catch (e) {
      console.warn("could not save replay", e);
    }
  }

  canWatchLast() {
    const st = this.screen.stats.state;
    return this.playing && !!this.lastReplay && !this.net.room && !this.session.in_replay() && (st === "finished" || st === "top_out");
  }

  syncFinish() {
    const show = this.canWatchLast();
    const bar = document.getElementById("finish");
    if (bar.hidden === show) bar.hidden = !show;
  }

  syncVod() {
    const replay = this.playing && this.session.in_replay();
    const practice = this.playing && this.session.in_practice();
    const bar = document.getElementById("vod");
    if (bar.hidden === (replay || practice)) bar.hidden = !(replay || practice);
    const p = document.getElementById("practice-button");
    if (p.hidden === replay) p.hidden = !replay;
    const b = document.getElementById("back-button");
    if (b.hidden === practice) b.hidden = !practice;
  }

  practice() {
    if (!this.session.practice()) return;
    this.input.releaseAll();
    document.activeElement?.blur();
    this.screen.dirty = true;
  }

  backToReplay() {
    if (!this.session.back_to_replay()) return;
    this.input.releaseAll();
    document.activeElement?.blur();
    this.screen.dirty = true;
  }

  watchLast() {
    if (this.canWatchLast()) this.watch(this.lastReplay);
  }

  retry() {
    this.input.push("restart", true, 0);
    this.input.push("restart", false, 0);
  }

  watch(text) {
    const err = this.session.start_replay(text);
    if (err) {
      alert(err);
      return;
    }
    this.show();
  }

  bindKeys() {
    addEventListener("keydown", (e) => {
      this.audio.unlock();
      if (this.input.capture) {
        this.input.keydown(e);
        return;
      }
      if (!this.playing) {
        if (["INPUT", "TEXTAREA"].includes(e.target.tagName)) return;
        if (e.code === "Escape") { this.pages.back(); e.preventDefault(); return; }
        const n = Number(e.key);
        if (this.pages.current === "play" && n >= 1 && n <= MODES.length) this.pages.selectMode?.(n - 1);
        else if (this.pages.current === "play" && this.pages.consoleKeys?.(e)) e.preventDefault();
        return;
      }
      if (this.drawerOpen) {
        if (e.code === "Escape" || (e.code === "Tab" && !["INPUT", "TEXTAREA"].includes(e.target.tagName))) { this.closeDrawer(); e.preventDefault(); }
        return;
      }
      if (e.code === "Tab" && !this.input.bound(e.code)) { this.openDrawer(); e.preventDefault(); return; }
      if (e.code === "KeyW" && !this.input.bound(e.code) && this.canWatchLast()) { this.watchLast(); e.preventDefault(); return; }
      const digit = /^Digit([0-8])$/.exec(e.code);
      if (digit && !this.input.bound(e.code) && this.canPaint()) { this.brush = Number(digit[1]); this.renderBrush(); e.preventDefault(); return; }
      if (e.code === "Escape" && this.session.in_practice()) { this.backToReplay(); e.preventDefault(); return; }
      if (e.code === "Escape") {
        const watching = this.session.in_replay();
        if (watching) this.session.stop_replay();
        this.openMenu(watching ? "replays" : this.net.room ? "lan" : undefined);
        e.preventDefault();
        return;
      }
      if (this.session.in_replay()) {
        if (e.code === "KeyZ") { this.practice(); e.preventDefault(); return; }
        const cmd = { Space: "pause", ArrowLeft: "back", ArrowRight: "forward", ArrowUp: "faster", ArrowDown: "slower", KeyR: "restart" }[e.code];
        if (cmd) { this.session.replay_control(cmd); this.screen.dirty = true; e.preventDefault(); }
        return;
      }
      if (this.net.room && this.net.chatKey(e)) return;
      if (this.input.keydown(e)) e.preventDefault();
    });
    addEventListener("keyup", (e) => {
      if (this.playing && !this.session.in_replay() && this.input.keyup(e)) e.preventDefault();
    });
    addEventListener("blur", () => this.input.releaseAll());
  }

  buildTouch() {
    const layer = document.getElementById("touch");
    for (const [action, glyph] of TOUCH_LAYOUT) {
      const b = document.createElement("button");
      b.textContent = glyph;
      b.style.color = ACTION_COLORS[action];
      layer.append(b);
      this.touchButtons.set(action, b);
    }
    const stage = this.stage;
    const hit = (x, y) => {
      for (const [action, b] of this.touchButtons) {
        const r = b.getBoundingClientRect();
        if (x >= r.left - 6 && x <= r.right + 6 && y >= r.top - 6 && y <= r.bottom + 6) return action;
      }
      return null;
    };
    const press = (id, action) => {
      this.fingers.set(id, action);
      if (action) {
        this.touchButtons.get(action).classList.add("held");
        if (this.session.in_replay()) {
          const cmd = { move_left: "back", move_right: "forward", hard_drop: "pause", soft_drop: "pause", rotate_cw: "faster", rotate_ccw: "slower" }[action];
          if (cmd) this.session.replay_control(cmd);
        } else this.input.touch(action, true, id);
      }
    };
    const release = (id) => {
      const action = this.fingers.get(id);
      this.fingers.delete(id);
      if (action) {
        this.touchButtons.get(action).classList.remove("held");
        if (!this.session.in_replay()) this.input.touch(action, false, id);
      }
    };
    stage.addEventListener("touchstart", (e) => {
      this.touchOn = true;
      document.getElementById("touch").hidden = false;
      this.audio.unlock();
      for (const t of e.changedTouches) {
        if (t.target.closest?.("#stage-bar, #drawer, #finish, #brush, #vod")) return;
        const action = hit(t.clientX, t.clientY);
        if (!action && ["finished", "top_out"].includes(this.screen.stats.state) && !this.session.in_replay()) {
          this.input.touch("restart", true, t.identifier);
          this.input.touch("restart", false, t.identifier);
        }
        press(t.identifier, action);
      }
      e.preventDefault();
    }, { passive: false });
    stage.addEventListener("touchmove", (e) => {
      if (e.target.closest?.("#drawer")) return;
      for (const t of e.changedTouches) {
        const action = hit(t.clientX, t.clientY);
        if (action !== this.fingers.get(t.identifier)) {
          release(t.identifier);
          press(t.identifier, action);
        }
      }
      e.preventDefault();
    }, { passive: false });
    const end = (e) => { for (const t of e.changedTouches) release(t.identifier); };
    stage.addEventListener("touchend", end);
    stage.addEventListener("touchcancel", end);
  }

  touchHeld() {
    return this.fingers.size > 0;
  }

  layoutTouch(L) {
    const size = Math.max(48, Math.min(92, Math.min(L.cssW, L.cssH) * 0.14));
    const gap = size * 0.14;
    const bottom = L.cssH - gap * 2;
    for (const [action, , cx, cy, side] of TOUCH_LAYOUT) {
      const b = this.touchButtons.get(action);
      const width = side === "left" ? 3 : 2;
      const x0 = side === "left" ? gap * 2 : L.cssW - gap * 2 - width * size - (width - 1) * gap;
      b.style.left = `${x0 + cx * (size + gap)}px`;
      b.style.top = `${bottom - (2 - cy) * size - (1 - cy) * gap}px`;
      b.style.width = b.style.height = `${size}px`;
    }
  }

  frame(t) {
    requestAnimationFrame((n) => this.frame(n));
    const dt = Math.min(0.25, (t - this.last) / 1000);
    this.last = t;
    if (document.hidden) return;
    this.input.pollPads(this.playing);
    if (this.net.room) this.net.tick(dt);
    else if (this.playing && !this.paused()) {
      this.session.tick(dt);
      for (const msg of JSON.parse(this.session.bot_take_messages())) this.worker.postMessage(msg);
    }
    if (this.playing) this.screen.update(t);
  }
}

await init();
const app = new App();
window.riceltris = app;
await app.boot();
export { ACTION_ORDER };
