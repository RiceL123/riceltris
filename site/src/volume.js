import { createSignal, flush } from "solid-js";
import { DEFAULT_VOLUME } from "./store.js";
import { setSettings, settings } from "./state.js";

// The volume, for everything that changes it: the Sound page, the button on the menu, and the wheel. Turned over the
// button or its slider, or anywhere with Alt held, the wheel moves it a step at a time.

export const VOLUME_STEP = 5;
// How far a trackpad scrolls for one step. A wheel does one for each notch, however far the browser says that is.
const STEP_PX = 60;
const NOTCH = 120;
// It is kept once it has been left alone for this long, and what it was then is what mute goes back to.
const KEEP_MS = 400;
const NOTE_MS = 1200;
// The sound it is tried with, no more often than this.
const CUE_MS = 70;

// Whether the slider is open, and whether the note is up that shows the volume where it isn't.
export const [sliding, setSliding] = createSignal(false);
export const [noted, setNoted] = createSignal(false);

export const volumeIcon = () => (settings.volume <= 0 ? "muted" : settings.volume < 50 ? "quiet" : "sound");
export const volumeText = () => (settings.volume > 0 ? `${settings.volume}%` : "Muted");

// Steps in a turn of the wheel, up for louder. Shift turns it sideways in some browsers.
function turned(e) {
  const d = e.deltaY || e.deltaX;
  if (e.deltaMode !== 0) return -Math.sign(d);
  const notches = (e.wheelDeltaY || e.wheelDeltaX || 0) / NOTCH;
  if (notches && Number.isInteger(notches)) return Math.sign(notches);
  return Math.max(-1, Math.min(1, -d / STEP_PX));
}

export class Volume {
  constructor(app) {
    this.app = app;
    this.turn = 0;
    this.cued = 0;
    this.keepTimer = 0;
    this.noteTimer = 0;
    // Whether Alt has been held for the wheel, and not for what the browser does when it is let go of.
    this.alted = false;
    // Capturing, so what is under the pointer doesn't scroll, and not passive, so the browser doesn't either.
    addEventListener("wheel", (e) => this.wheel(e), { capture: true, passive: false });
    addEventListener("keyup", (e) => {
      if (e.key !== "Alt" || !this.alted) return;
      this.alted = false;
      e.preventDefault();
    }, true);
    addEventListener("pagehide", () => this.keep());
  }

  set(v) {
    const { audio, playing } = this.app;
    if (v === settings.volume) return;
    setSettings((s) => { s.volume = v; });
    flush();
    audio.unlock();
    audio.setVolume(v);
    clearTimeout(this.keepTimer);
    this.keepTimer = setTimeout(() => this.keep(), KEEP_MS);
    // A game makes sounds of its own. Before the page may make any they would pile up, to be heard all at once.
    const now = performance.now();
    if (playing || now - this.cued < CUE_MS || !(audio.ctx.state === "running" || navigator.userActivation?.isActive)) return;
    this.cued = now;
    audio.play("rotate");
  }

  keep() {
    if (!this.keepTimer) return;
    clearTimeout(this.keepTimer);
    this.keepTimer = 0;
    if (settings.volume > 0) setSettings((s) => { s.volume_unmuted = s.volume; });
    flush();
    this.app.save();
  }

  step(d) {
    const v = Math.round((settings.volume + d * VOLUME_STEP) / VOLUME_STEP) * VOLUME_STEP;
    this.set(Math.max(0, Math.min(100, v)));
  }

  toggle() {
    if (settings.volume > 0) {
      setSettings((s) => { s.volume_unmuted = s.volume; });
      this.set(0);
    } else this.set(settings.volume_unmuted || DEFAULT_VOLUME);
  }

  wheel(e) {
    // With Ctrl the browser zooms.
    if (e.ctrlKey || !(e.altKey || e.target.closest?.("[data-volume]"))) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    this.alted = e.altKey;
    const d = turned(e);
    if (!d) return;
    if (d * this.turn < 0) this.turn = 0;
    this.turn += d;
    // Thirds and tenths of a step add up to a little less than one.
    const steps = Math.trunc(this.turn + Math.sign(d) * 1e-6);
    this.turn -= steps;
    if (steps) this.step(steps);
    if (!sliding()) this.note();
  }

  note() {
    setNoted(true);
    clearTimeout(this.noteTimer);
    this.noteTimer = setTimeout(() => setNoted(false), NOTE_MS);
  }
}
