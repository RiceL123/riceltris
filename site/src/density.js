import { scuffed } from "./scuffed.js";

// How finely the game is drawn. Painting a phone's screen at its full three pixels to a point is most of the work of a
// frame, and a third pixel can hardly be seen at arm's length: two is enough there. A device that still can't keep up
// is taken down further, once at a time and for the rest of the visit.
const STEPS = [2, 1.5, 1];
const SAMPLE = 60;
// A frame this late is one the eye catches. A steady 30 a second, which a phone saving its battery is held to, is not.
const LATE_MS = 40;
const TOO_MANY = SAMPLE / 4;
// Longer than this is a pause (another tab, a menu), not a frame.
const PAUSE_MS = 1000;

export class Density {
  constructor(touch) {
    this.max = touch ? STEPS[0] : Infinity;
    this.last = 0;
    this.frames = 0;
    this.late = 0;
  }

  limit(dpr) {
    // Scuffed, a game is shown at a few hundred lines (codec.js), so more than one pixel to a point is never seen.
    this.shown = Math.min(dpr, this.max, scuffed.on ? 1 : Infinity);
    return this.shown;
  }

  /** Takes note of a frame. Returns whether the game should now be drawn more coarsely. */
  slow(now) {
    const gap = now - this.last;
    this.last = now;
    if (gap > PAUSE_MS) return false;
    this.frames++;
    if (gap > LATE_MS) this.late++;
    if (this.frames < SAMPLE) return false;
    const next = this.late > TOO_MANY && STEPS.find((s) => s < this.shown);
    this.frames = this.late = 0;
    if (!next) return false;
    this.max = next;
    return true;
  }
}
