import { ACTION_IDS, ACTION_ORDER } from "./store.js";
import { chordOf } from "./shortcuts.js";
import { setPads } from "./state.js";
import { Steer } from "./steer.js";

const PAD_SOURCE = 100;
const TOUCH_SOURCE = 200;
const AXIS_THRESHOLD = 0.5;
// What steers in a menu: see steer.js.
const STEERS = new Set(["b12", "b13", "b14", "b15", "a0-", "a0+", "a1-", "a1+"]);

export class Input {
  constructor(app) {
    this.app = app;
    this.sources = new Map();
    this.held = {};
    this.pressedAt = {};
    this.padState = new Map();
    this.steers = new Map();
    this.capture = null;
    this.byTouch = true;
    const look = () => setPads([...(navigator.getGamepads?.() ?? [])].some(Boolean));
    addEventListener("gamepadconnected", look);
    addEventListener("gamepaddisconnected", look);
  }

  source(key) {
    if (!this.sources.has(key)) this.sources.set(key, this.sources.size % PAD_SOURCE);
    return this.sources.get(key);
  }

  actionForKey(code) {
    return ACTION_ORDER.find((a) => (this.app.settings.keys[a] || []).includes(code));
  }

  bound(code) {
    return this.actionForKey(code) !== undefined;
  }

  actionsForPad(name) {
    return ACTION_ORDER.filter((a) => (this.app.settings.pad[a] || []).includes(name));
  }

  push(action, pressed, source) {
    this.app.feed.push(ACTION_IDS[action], pressed, source);
    this.held[action] = pressed;
    if (pressed) this.pressedAt[action] = performance.now();
    this.app.screen.dirty = true;
  }

  releaseAll() {
    this.held = {};
    this.app.feed.releaseAll();
  }

  keydown(e) {
    if (this.capture) {
      e.preventDefault();
      const { kind, done } = this.capture;
      if (e.code === "Escape" || kind === "pad") done(null);
      else if (kind === "key") done(e.code);
      else if (chordOf(e)) done(chordOf(e));
      return true;
    }
    if (e.repeat) return this.actionForKey(e.code) !== undefined;
    const action = this.actionForKey(e.code);
    if (action === undefined) return false;
    this.byTouch = false;
    this.push(action, true, this.source(`k${e.code}`));
    return true;
  }

  keyup(e) {
    const action = this.actionForKey(e.code);
    if (action === undefined) return false;
    this.push(action, false, this.source(`k${e.code}`));
    return true;
  }

  pollPads(playing) {
    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    for (const pad of pads) {
      if (!pad) continue;
      const names = [];
      pad.buttons.forEach((b, i) => b.pressed && names.push(`b${i}`));
      pad.axes.forEach((v, i) => {
        if (v <= -AXIS_THRESHOLD) names.push(`a${i}-`);
        if (v >= AXIS_THRESHOLD) names.push(`a${i}+`);
      });
      const prev = this.padState.get(pad.index) || new Set();
      const now = new Set(names);
      for (const n of now) if (!prev.has(n)) this.padEdge(pad.index, n, true, playing);
      for (const n of prev) if (!now.has(n)) this.padEdge(pad.index, n, false, playing);
      this.padState.set(pad.index, now);

      // Followed in a game too, so what is held as a menu opens does nothing there until it is pressed again.
      if (!this.steers.has(pad.index)) this.steers.set(pad.index, new Steer());
      const go = this.steers.get(pad.index).poll(now, pad.axes, performance.now());
      if (go && this.steering(playing)) this.navigate(go.way, go.again);
    }
  }

  /** Whether the controller moves about in a menu, and not a piece. */
  steering(playing) {
    return !this.capture && (!!this.app.searchApi || !playing || !!this.app.drawerOpen);
  }

  navigate(name, again = false) {
    if (this.app.searchApi) this.app.searchApi.pad(name);
    else this.app.padNav(name, again);
  }

  padEdge(index, name, pressed, playing) {
    if (this.capture && pressed) {
      if (this.capture.kind === "pad") this.capture.done(name);
      return;
    }
    if (name === "b9" && pressed && !this.app.searchApi) {
      this.app.toggleMenu();
      return;
    }
    if (this.steering(playing)) {
      if (pressed && !STEERS.has(name)) this.navigate(name);
      return;
    }
    for (const action of this.actionsForPad(name)) {
      this.byTouch = false;
      this.push(action, pressed, PAD_SOURCE + ((index * 16 + name.length + name.charCodeAt(1)) % 90));
    }
  }

  touch(action, pressed, finger) {
    this.byTouch = true;
    this.push(action, pressed, TOUCH_SOURCE + (finger % 50));
  }

  lit(action, now) {
    return this.held[action] || now - (this.pressedAt[action] ?? -1e9) < 120;
  }
}
