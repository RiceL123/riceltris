import { flush, snapshot } from "solid-js";
import { setAccent } from "./accent.js";
import { isScuffed, setScuffed } from "./scuffed.js";
import { showTheme, themeFor } from "./themes.js";
import { saveSettings, files, REPLAY_KEEP, SDF_INSTANT, SHORTCUT_ORDER } from "./store.js";
import { chordOf, chordParts } from "./shortcuts.js";
import { keyLabel } from "./ui/widgets.jsx";
import { Audio } from "./audio.js";
import { Volume } from "./volume.js";
import { Input } from "./input.js";
import { Gestures } from "./gestures.js";
import { GameScreen } from "./game.js";
import { Net } from "./net.js";
import { whenIdle } from "./idle.js";
import { SessionFeed } from "./feeds.js";
import { MODES, URL_MODES, TABS } from "./modes.js";
import { go, current, onPop } from "./router.js";
import {
  settings, setSettings, skin, setSkin, setPlaying, overGame, setOverGame, setSearchOverGame, touchOn, setTouchOn,
  brush, setBrush, painting, setPainting, touchHint, setTouchHint, capturing, hud, setHud, vod, setVod, setResumable, bumpReplays, setHeld,
} from "./state.js";

export const TOUCH_LAYOUT = [
  ["hard_drop", "⤓", 1, 0, "left"], ["move_left", "←", 0, 1, "left"], ["soft_drop", "↓", 1, 1, "left"], ["move_right", "→", 2, 1, "left"],
  ["hold", "H", 0, 0, "right"], ["rotate_180", "⟲", 1, 0, "right"], ["rotate_ccw", "↺", 0, 1, "right"], ["rotate_cw", "↻", 1, 1, "right"],
];

// What the "forward" replay control skips.
const REPLAY_SKIP_MS = 5000;
const TEXT = ["INPUT", "TEXTAREA"];
// Time for the menu to finish arriving.
const WARM_AFTER_MS = 1000;
const HINT_MS = 15000;
const HINT_PIECES = 3;

export class App {
  constructor(wasm) {
    this.wasm = wasm;
    this.settings = settings;
    this.session = new wasm.Session();
    this.solo = new SessionFeed(this);
    this.feed = this.solo;
    this.playing = false;
    this.played = false;
    this.audio = new Audio(wasm, settings);
    this.volume = new Volume(this);
    this.input = new Input(this);
    this.gestures = new Gestures(this);
    this.net = new Net(this);
    this.touchButtons = new Map();
    this.fingers = new Map();
    this.botRan = false;
    this.consoleApi = null;
    // Where the search was opened from: a page of the menu, or with `game` the stage.
    this.searchFrom = null;
    // Whether the settings were opened from a game, which leaving them goes back to.
    this.settingsFromGame = false;
    this.lastMenu = { page: "", query: {} };
    this.gameRoute = null;
    this.watching = null;
    this.last = performance.now();
  }

  get skin() {
    return skin();
  }

  get touchOn() {
    return touchOn();
  }

  attach(stage, canvas) {
    this.stage = stage;
    this.screen = new GameScreen(this, canvas);
    this.bindPaint(canvas);
    this.bindTouch(stage);
  }

  async boot() {
    for (const [k, v] of Object.entries(settings.bot_params)) this.session.set_bot_param(k, v);
    this.apply();
    this.audio.loadPack(settings.pack).catch((e) => console.warn(e)).then(() => setTimeout(() => {
      whenIdle(this.screen.warmUp());
      this.audio.warm();
    }, WARM_AFTER_MS));
    this.startWorker();
    this.bindKeys();
    addEventListener("paste", (e) => this.pastedCode(e));
    onPop((r) => this.applyRoute(r));
    const invite = location.hash.match(/^#join=(RT1-[A-Za-z0-9_-]+)/);
    const r = current();
    if (invite) {
      go("lan", {}, true);
      this.net.join(invite[1]);
    } else if (r.page === "" && URL_MODES.includes(r.query.mode)) {
      this.start(URL_MODES.indexOf(r.query.mode), "replace");
    } else if (!r.known) go("", {}, true);
    else this.applyRoute(r);
  }

  // Runs the frame loop until the returned function is called. The stage holds it open while anything needs it.
  run() {
    let raf = 0;
    const next = (t) => {
      raf = requestAnimationFrame(next);
      this.frame(t);
    };
    this.last = performance.now();
    raf = requestAnimationFrame(next);
    return () => {
      cancelAnimationFrame(raf);
      this.syncResume();
    };
  }

  applyRoute(r) {
    const q = r.query;
    if (r.page === "play") {
      if (q.mode === "lan") {
        if (this.net.room && this.net.playing()) this.net.enterGame(false);
        else {
          go("lan", {}, true);
          this.toMenu();
        }
        return;
      }
      const i = URL_MODES.indexOf(q.mode);
      if (i < 0) {
        go("", {}, true);
        this.toMenu();
        return;
      }
      if (this.canResume() && !this.session.in_replay() && !this.net.room && settings.mode === i) {
        this.gameRoute = { page: "play", query: { mode: q.mode } };
        this.show();
      } else this.start(i, false);
      return;
    }
    if (r.page === "replays" && q.watch) {
      if (this.session.in_replay() && this.watching === q.watch) {
        this.gameRoute = { page: "replays", query: { watch: q.watch } };
        this.show();
        return;
      }
      this.toMenu();
      files.get("replays", q.watch).then((text) => {
        if (current().query.watch !== q.watch) return;
        if (text) this.watch(text, q.watch, false);
        else go("replays", {}, true);
      });
      return;
    }
    this.toMenu();
  }

  nav(page, query = {}) {
    go(page, query);
  }

  pastedCode(e) {
    if (this.playing || TEXT.includes(e.target.tagName)) return;
    const text = e.clipboardData?.getData("text") || "";
    const m = text.match(/RT1-[A-Za-z0-9_-]+/);
    if (!m) return;
    e.preventDefault();
    const waiting = this.net.room?.is_host() && this.net.ui.invites.find((i) => !i.connected && !i.waiting && i.code);
    if (waiting) this.net.accept(waiting.link, m[0]);
    else if (!this.net.room) this.net.join(m[0]);
    go("lan");
  }

  startWorker() {
    this.worker = new Worker("cc-worker.js");
    this.worker.onmessage = (e) => this.session.bot_deliver(e.data);
    this.worker.onerror = () => this.replaceWorker();
  }

  replaceWorker() {
    this.worker.terminate();
    this.startWorker();
    this.session.bot_engine_restarted();
    this.botRan = false;
  }

  /** Gives the bot's memory back once it isn't playing: a search takes hundreds of megabytes, and a worker's memory only grows. A game that is resumed has it search again. */
  restBot() {
    if (this.botRan) this.replaceWorker();
  }

  apply() {
    const s = settings;
    setAccent(s.accent);
    setScuffed(isScuffed());
    showTheme(themeFor(s.theme));
    this.session.set_handling(s.das, s.arr, s.sdf, SDF_INSTANT);
    this.session.set_bot(s.bot_turn_based, s.bot_pps, s.bot_think);
    this.net?.room?.set_handling(s.das, s.arr, s.sdf, SDF_INSTANT);
  }

  update(fn) {
    setSettings(fn);
    flush();
    this.apply();
    this.save();
  }

  set(key, value) {
    this.update((s) => { s[key] = value; });
  }

  save() {
    saveSettings(snapshot(settings));
  }

  async skinChoices() {
    const builtins = JSON.parse(this.wasm.builtin_skins()).map((b) => ({ id: b.name, name: b.name, load: async () => ({ style: b.style, colors: b.colors }) }));
    const stored = await files.keys("skins");
    return [...builtins, ...stored.map((name) => ({ id: `file:${name}`, name: name.replace(/\.[^.]+$/, ""), load: () => this.imageSkin(name) }))];
  }

  async imageSkin(name) {
    const bytes = await files.get("skins", name);
    if (!bytes) return null;
    const image = await createImageBitmap(new Blob([bytes]));
    const rects = JSON.parse(this.wasm.skin_rects(image.width, image.height, "", ""));
    if (!rects) return null;
    const b = JSON.parse(this.wasm.builtin_skins())[0];
    return { style: b.style, colors: b.colors, image, rects };
  }

  async loadSkin() {
    const choices = await this.skinChoices();
    const pick = choices.find((c) => c.id === settings.skin) || choices[0];
    setSkin((await pick.load()) || (await choices[0].load()));
    flush();
    if (this.screen) this.screen.dirty = true;
  }

  async replayEntries() {
    const keys = (await files.keys("replays")).sort().reverse();
    const out = [];
    for (const k of keys) {
      const text = await files.get("replays", k);
      const info = JSON.parse(this.wasm.replay_summary(text));
      if (!info.error) out.push({ key: k, text, info });
    }
    return out;
  }

  /** How a saved round ended, played through to its last move: files don't hold the rates. */
  replayTotals(text) {
    const s = new this.session.constructor();
    try {
      if (s.start_replay(text)) return null;
      for (let left = JSON.parse(s.replay_info()).duration_ms; left > 0; left -= REPLAY_SKIP_MS) s.replay_control("forward");
      return JSON.parse(s.stats());
    } finally {
      s.free();
    }
  }

  bindPaint(canvas) {
    let color = null;
    const paintAt = (e) => {
      const r = canvas.getBoundingClientRect();
      const cell = this.screen.cellAt(e.clientX - r.left, e.clientY - r.top);
      if (cell && this.session.paint(cell.x, cell.y, color)) this.screen.dirty = true;
      return cell;
    };
    canvas.addEventListener("pointerdown", (e) => {
      if (!this.canPaint() || (e.button !== 0 && e.button !== 2) || (e.pointerType === "touch" && !painting())) return;
      color = e.button === 2 ? 0 : brush();
      if (!paintAt(e)) { color = null; return; }
      canvas.setPointerCapture(e.pointerId);
      e.preventDefault();
    });
    canvas.addEventListener("pointermove", (e) => { if (color !== null) paintAt(e); });
    const stop = () => { color = null; };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
    canvas.addEventListener("contextmenu", (e) => { if (this.canPaint()) e.preventDefault(); });
  }

  canPaint() {
    return this.playing && !this.net.room && !this.session.in_replay() && !!this.screen.stats.paint;
  }

  syncBrush() {
    const v = this.canPaint();
    if (hud.paint !== v) setHud((h) => { h.paint = v; });
    if (!v && painting()) setPainting(false);
  }

  start(i, nav = "push") {
    this.net.leave();
    const m = MODES[i];
    this.set("mode", i);
    this.session.reset(Math.random() * 2 ** 52, m.mode, m.goal, settings.randomizer);
    if (!this.session.versus()) this.restBot();
    this.played = true;
    this.watching = null;
    this.enterStage({ page: "play", query: { mode: m.key } }, nav);
  }

  enterStage(r, nav) {
    if (nav === "push") {
      // A game started from the search came from where that was opened.
      const now = current().page === "search" ? this.searchFrom ?? { page: "", query: {} } : current();
      if (!this.playing && !now.game && !this.settingsFromGame && now.page !== "play" && !now.query.watch) this.lastMenu = { page: now.page, query: now.query };
      go(r.page, r.query);
    } else if (nav === "replace") go(r.page, r.query, true);
    this.gameRoute = r;
    this.show();
  }

  enterRoomGame(push) {
    this.watching = null;
    this.enterStage({ page: "play", query: { mode: "lan" } }, push ? "push" : false);
  }

  show() {
    document.activeElement?.blur();
    this.audio.unlock();
    this.playing = true;
    setPlaying(true);
    this.gestures.reset();
    this.showHint();
    flush();
    this.screen.resize();
    this.screen.dirty = true;
    this.last = performance.now();
  }


  get settingsFromGame() {
    return overGame();
  }

  set settingsFromGame(on) {
    setOverGame(on);
  }

  /** The settings pages of the menu. From a game, which waits behind them as it does behind the menu, until they are left. */
  openSettings() {
    if (this.playing) {
      this.settingsFromGame = true;
      this.toMenu(true);
    }
    if (current().page !== "settings") go("settings");
  }

  /** Leaves the settings for the game they were opened from. */
  closeSettings() {
    // Still marked as from the game while it goes back, so the menu Esc leads to is still the one it was started from.
    this.backToGame(this.gameRoute);
    this.settingsFromGame = false;
  }

  /** The settings were left for another page of the menu: leaving that one goes on to the menu, not the game. */
  leftSettings() {
    this.settingsFromGame = false;
  }

  /** Back on the stage from the menu, to game route `r`: a game or replay that was left, or the room's. */
  backToGame(r) {
    if (this.canResume()) this.resume();
    else if (r?.query.mode === "lan") go("lan");
    else if (r) this.enterStage(r, "push");
    else go("");
  }

  /** The search page of the menu, from any other page or from a game, which waits there as it does behind the menu. */
  openSearch() {
    const { page, query } = current();
    if (page !== "search") {
      this.searchFrom = { page, query, game: this.playing };
      if (this.playing) {
        setSearchOverGame(true);
        this.toMenu(true);
      }
      go("search");
    }
    // At once, in the tap that asked for it: later, a phone would not bring up its keyboard.
    flush();
    document.querySelector("#page [data-first]")?.focus({ preventScroll: true });
  }

  closeSearch() {
    const { page, query, game } = this.searchFrom ?? { page: "", query: {} };
    if (!game) {
      go(page, query);
      return;
    }
    this.backToGame(this.gameRoute);
    setSearchOverGame(false);
  }

  /**
   * The search went on to `page`. From a game, the settings keep it waiting behind them, as when opened from it; any
   * other page leaves it. A replay it was opened from is over then, as it is in the menu.
   */
  leftSearch(page) {
    if (this.searchFrom?.game) {
      setSearchOverGame(false);
      if (page === "settings") {
        this.settingsFromGame = true;
        return;
      }
    }
    if (this.playing || !this.session.in_replay()) return;
    this.session.stop_replay();
    this.syncResume();
  }

  settingsKey() {
    return chordParts(settings.shortcuts.settings, keyLabel).join("+");
  }

  /** With `keep`, a replay can be gone back to. */
  toMenu(keep = false) {
    this.input.releaseAll();
    if (!keep && this.playing && this.session.in_replay()) this.session.stop_replay();
    this.playing = false;
    this.restBot();
    setPlaying(false);
    clearTimeout(this.hintTimer);
    setTouchHint(false);
    this.syncResume();
  }

  openMenu(page, query = {}) {
    const target = page === undefined ? this.lastMenu : { page, query };
    this.toMenu();
    go(target.page, target.query);
  }

  toggleMenu() {
    if (this.playing) this.openMenu();
    else if (this.canResume()) this.resume();
  }

  canResume() {
    if (this.net.room) return this.net.playing();
    if (this.session.in_replay()) return true;
    const st = this.screen?.stats.state;
    return this.played && (st === "countdown" || st === "playing");
  }

  resumeSummary() {
    const s = this.screen.stats;
    return `${this.feed.title(s)} · ${Math.floor(s.time_ms / 1000)}s in`;
  }

  /**
   * Whether the game goes on while the menu is open: a solo round against the clock (sprint, blitz, cheese) is not
   * paused by leaving it for the menu, the settings or the search, so its time is honest. Zen and versus wait.
   */
  runsBehind() {
    if (this.playing || this.net.room || this.session.in_replay() || this.session.in_practice()) return false;
    const s = this.screen?.stats ?? {};
    return !!(s.sprint || s.blitz || s.cheese) && this.canResume();
  }

  syncResume() {
    setResumable(this.canResume() ? this.resumeSummary() : null);
  }

  resume() {
    if (this.net.room && this.net.playing()) {
      this.net.enterGame();
      return;
    }
    const r = this.gameRoute;
    if (!r || !this.canResume()) return;
    this.enterStage(r, "push");
  }

  async roundOver() {
    if (this.feed.inReplay() || this.session.in_practice()) return;
    if (this.net.room) return;
    const now = Math.floor(Date.now() / 1000);
    const key = `${now}-${URL_MODES[settings.mode] || "lan"}`;
    try {
      this.lastReplay = this.session.replay_text(now);
      this.lastReplayKey = key;
      await files.put("replays", key, this.lastReplay);
      const keys = (await files.keys("replays")).sort();
      for (const k of keys.slice(0, Math.max(0, keys.length - REPLAY_KEEP))) await files.delete("replays", k);
      bumpReplays();
    } catch (e) {
      console.warn("could not save replay", e);
    }
  }

  canWatchLast() {
    const st = this.screen.stats.state;
    return this.playing && !!this.lastReplay && !this.net.room && !this.session.in_replay() && (st === "finished" || st === "top_out");
  }

  /** Whether this game has a hold at all; a room can be played without. */
  syncHold() {
    const v = !this.playing || this.screen.stats.can_hold !== false;
    if (hud.hold !== v) setHud((h) => { h.hold = v; });
  }

  syncFinish() {
    const v = this.canWatchLast();
    if (hud.finish !== v) setHud((h) => { h.finish = v; });
  }

  syncVod() {
    const replay = this.playing && this.session.in_replay();
    const practice = this.playing && this.session.in_practice();
    if (hud.replay !== replay || hud.practice !== practice) setHud((h) => { h.replay = replay; h.practice = practice; });
    if (!replay) return;
    const { paused, finished, speed } = JSON.parse(this.session.replay_info());
    if (vod.paused !== paused || vod.finished !== finished || vod.speed !== speed) setVod((v) => { Object.assign(v, { paused, finished, speed }); });
  }

  /** What the keys and the buttons of a replay do: "pause", "back", "forward", "slower", "faster" or "restart". */
  replayControl(cmd) {
    this.session.replay_control(cmd);
    this.screen.dirty = true;
  }

  exitReplay() {
    this.openMenu("replays");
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
    if (this.canWatchLast()) this.watch(this.lastReplay, this.lastReplayKey);
  }

  retry() {
    this.input.push("restart", true, 0);
    this.input.push("restart", false, 0);
  }

  watch(text, key, nav = "push") {
    const err = this.session.start_replay(text);
    if (err) {
      alert(err);
      return;
    }
    this.restBot();
    this.watching = key ?? null;
    this.enterStage({ page: "replays", query: key ? { watch: key } : {} }, nav);
  }

  focusables() {
    const scope = document.getElementById("page");
    return [...scope.querySelectorAll("button, [tabindex='0'], input, textarea")].filter((e) => e.offsetParent && e.tabIndex !== -1);
  }

  /** A button of the controller in a menu; `again` while a direction is held. */
  padNav(name, again = false) {
    // What the keys work by themselves, the controller does too.
    const key = { b14: "ArrowLeft", "a0-": "ArrowLeft", b15: "ArrowRight", "a0+": "ArrowRight", b12: "ArrowUp", "a1-": "ArrowUp", b13: "ArrowDown", "a1+": "ArrowDown", b0: "Space", b2: "Backspace", b1: "Escape" }[name];
    if (key && document.activeElement?.hasAttribute("data-keys")) {
      if (document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { code: key, repeat: again, bubbles: true, cancelable: true })) && key === "Escape") this.back();
      return;
    }
    if (this.consoleApi) {
      const dir = { b14: [-1, 0], "a0-": [-1, 0], b15: [1, 0], "a0+": [1, 0], b12: [0, -1], "a1-": [0, -1], b13: [0, 1], "a1+": [0, 1] }[name];
      if (dir) { this.consoleApi.move(dir); return; }
      if (name === "b0") { this.consoleApi.press(); return; }
    }
    const items = this.focusables();
    const i = items.indexOf(document.activeElement);
    if (name === "b12" || name === "a1-") items[Math.max(0, i - 1)]?.focus();
    if (name === "b13" || name === "a1+") items[Math.min(items.length - 1, i + 1)]?.focus();
    if (name === "b0") document.activeElement?.click();
    if (name === "b1") this.back();
    if (name === "b4" || name === "b5") {
      const ids = TABS.map((t) => t[0]);
      go(ids[(ids.indexOf(current().page) + (name === "b5" ? 1 : ids.length - 1)) % ids.length]);
    }
    if (document.activeElement?.classList.contains("stepper")) {
      const key = name === "b14" || name === "a0-" ? "ArrowLeft" : name === "b15" || name === "a0+" ? "ArrowRight" : null;
      if (key) document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    }
  }

  back() {
    if (capturing()) return;
    if (this.consoleApi?.leave()) return;
    else if (this.settingsFromGame && current().page === "settings") this.closeSettings();
    else if (current().page !== "") go("");
    else if (this.canResume()) this.resume();
    else this.consoleApi?.intro();
  }

  shortcutFor(e) {
    const chord = chordOf(e);
    const id = chord && SHORTCUT_ORDER.find((k) => settings.shortcuts[k] === chord);
    if (!id) return null;
    const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
    if (plain && TEXT.includes(e.target.tagName)) return null;
    // While playing, keys that are all game keys belong to the game.
    if (this.playing && this.input.bound(e.code)) {
      const held = [[e.ctrlKey, "Control"], [e.metaKey, "Meta"], [e.altKey, "Alt"]].filter(([on]) => on);
      if (held.every(([, key]) => this.input.bound(`${key}Left`) || this.input.bound(`${key}Right`))) return null;
    }
    return id;
  }

  runShortcut(id) {
    if (id === "search") {
      if (current().page === "search") this.closeSearch();
      else this.openSearch();
      return;
    }
    if (this.settingsFromGame && current().page === "settings") this.closeSettings();
    else this.openSettings();
  }

  bindKeys() {
    // Capturing, so a shortcut works from inside text fields and the chat, which keep their keys to themselves.
    addEventListener("keydown", (e) => {
      const id = this.input.capture ? null : this.shortcutFor(e);
      if (!id) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!e.repeat) this.runShortcut(id);
    }, true);
    addEventListener("keydown", (e) => {
      this.audio.unlock();
      if (this.input.capture) {
        this.input.keydown(e);
        return;
      }
      if (!this.playing) {
        if (this.consoleApi?.keydown(e)) { e.preventDefault(); return; }
        const typing = TEXT.includes(e.target.tagName);
        if (e.code === "Escape") {
          if (typing) e.target.blur();
          else this.back();
          e.preventDefault();
        }
        const n = Number(e.key);
        if (!typing && current().page === "" && n >= 1 && n <= MODES.length) this.consoleApi?.select(n - 1);
        return;
      }
      if (e.code === "KeyW" && !this.input.bound(e.code) && this.canWatchLast()) { this.watchLast(); e.preventDefault(); return; }
      const digit = /^Digit([0-8])$/.exec(e.code);
      if (digit && !this.input.bound(e.code) && this.canPaint()) { setBrush(Number(digit[1])); e.preventDefault(); return; }
      if (e.code === "Escape" && this.session.in_practice()) { this.backToReplay(); e.preventDefault(); return; }
      if (e.code === "Escape") {
        if (this.session.in_replay()) this.exitReplay();
        else this.openMenu(this.net.room ? "lan" : undefined);
        e.preventDefault();
        return;
      }
      if (this.session.in_replay()) {
        if (e.code === "KeyZ") { this.practice(); e.preventDefault(); return; }
        const cmd = { Space: "pause", ArrowLeft: "back", ArrowRight: "forward", ArrowUp: "faster", ArrowDown: "slower", KeyR: "restart" }[e.code];
        if (cmd) { this.replayControl(cmd); e.preventDefault(); }
        return;
      }
      if (this.net.room && this.net.chatKey(e)) return;
      if (this.input.keydown(e)) e.preventDefault();
    });
    addEventListener("keyup", (e) => {
      if (this.playing && !this.session.in_replay() && this.input.keyup(e)) e.preventDefault();
    });
    addEventListener("blur", () => { this.gestures.reset(); this.input.releaseAll(); });
  }

  bindTouch(stage) {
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
        setHeld((h) => { h[action] = true; });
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
        setHeld((h) => { h[action] = [...this.fingers.values()].includes(action); });
        if (!this.session.in_replay()) this.input.touch(action, false, id);
      }
    };
    stage.addEventListener("touchstart", (e) => {
      setTouchOn(true);
      this.audio.unlock();
      for (const t of e.changedTouches) {
        if (t.target.closest?.("#stage-bar, #finish, #brush, #vod, #replay-bar")) return;
        if (this.gestures.on) {
          if (!painting()) this.gestures.start(t, e.timeStamp);
          continue;
        }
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
      for (const t of e.changedTouches) {
        if (this.gestures.on) {
          this.gestures.move(t, e.timeStamp);
          continue;
        }
        const action = hit(t.clientX, t.clientY);
        if (action !== this.fingers.get(t.identifier)) {
          release(t.identifier);
          press(t.identifier, action);
        }
      }
      e.preventDefault();
    }, { passive: false });
    const end = (e) => {
      for (const t of e.changedTouches) {
        this.gestures.end(t, e.timeStamp, e.type === "touchcancel");
        release(t.identifier);
      }
    };
    stage.addEventListener("touchend", end);
    stage.addEventListener("touchcancel", end);
  }

  touchHeld() {
    return this.fingers.size > 0;
  }

  /** Says how to play by touch until the first hard drop, a few pieces, or a while. After that it never comes back. */
  showHint() {
    clearTimeout(this.hintTimer);
    const show = this.gestures.on && !settings.touch_learnt && !this.session.in_replay();
    setTouchHint(show);
    this.hintPieces = HINT_PIECES;
    if (show) this.hintTimer = setTimeout(() => this.hintDone(), HINT_MS);
  }

  hintDone() {
    if (settings.touch_learnt || !touchHint()) return;
    clearTimeout(this.hintTimer);
    setTouchHint(false);
    this.set("touch_learnt", true);
  }

  layoutTouch(L) {
    const { size, gap } = L.buttons;
    const { insets } = this.screen;
    const key = `${L.cssW}x${L.cssH}/${size}/${Object.values(insets)}`;
    if (this.touchLaid === key) return;
    this.touchLaid = key;
    this.stage.style.setProperty("--buttons-h", `${L.buttons.height - insets.bottom}px`);
    const bottom = L.cssH - insets.bottom - gap * 2;
    for (const [action, , cx, cy, side] of TOUCH_LAYOUT) {
      const b = this.touchButtons.get(action);
      if (!b) continue;
      const width = side === "left" ? 3 : 2;
      const x0 = side === "left" ? insets.left + gap * 2 : L.cssW - insets.right - gap * 2 - width * size - (width - 1) * gap;
      b.style.left = `${x0 + cx * (size + gap)}px`;
      b.style.top = `${bottom - (2 - cy) * size - (1 - cy) * gap}px`;
      b.style.width = b.style.height = `${size}px`;
    }
  }

  frame(t) {
    const dt = Math.min(0.25, Math.max(0, (t - this.last) / 1000));
    this.last = t;
    if (document.hidden) return;
    this.input.pollPads(this.playing);
    const behind = this.runsBehind();
    if (this.net.room) this.net.tick(dt);
    else if (this.playing || behind) {
      this.session.tick(dt);
      for (const msg of JSON.parse(this.session.bot_take_messages())) {
        this.worker.postMessage(msg);
        this.botRan = true;
      }
    }
    this.gestures.ticked();
    if (this.playing || behind) this.screen.update(t);
    if (!this.playing) this.syncResume();
  }
}

