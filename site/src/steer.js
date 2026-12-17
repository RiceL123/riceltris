// The controller's D-pad and left stick in a menu. They give one direction at a time, and held they repeat like a held
// key, which the browser does for keys alone.

const DPAD = ["b12", "b13", "b14", "b15"];
const OPPOSITE = { "a0-": "a0+", "a0+": "a0-", "a1-": "a1+", "a1+": "a1-" };
const DELAY_MS = 350;
const EVERY_MS = 60;
// The stick counts from here out, and goes on counting until it is nearly back.
const ENGAGE = 0.5;
const RELEASE = 0.3;
// It has to be this much further over to the side to turn the corner.
const TURN = 1.3;
// Let go, a stick springs back past the middle. The other way counts if it is still held after that.
const SPRING_MS = 90;

export class Steer {
  constructor() {
    this.way = null;
    this.at = 0;
    this.ours = false;
    this.pressed = [];
    this.last = null;
    this.lastAt = 0;
  }

  /**
   * The direction to go in now, if any: { way, again }, `again` where it is one that is being held. `open` is whether
   * there is a menu to steer in. What was pressed without one, for a piece, does nothing in a menu that opens under it.
   */
  poll(names, axes, now, open) {
    const way = this.dpad(names) ?? this.stick(axes[0] ?? 0, axes[1] ?? 0, now);
    if (way !== this.way) {
      if (this.way) {
        this.last = this.way;
        this.lastAt = now;
      }
      this.way = way;
      this.at = now + DELAY_MS;
      this.ours = open;
      return way && open ? { way, again: false } : null;
    }
    this.ours &&= open;
    if (!way || !this.ours || now < this.at) return null;
    this.at = now + EVERY_MS;
    return { way, again: true };
  }

  // Of two that are held, the one that was pressed last.
  dpad(names) {
    const pressed = DPAD.filter((n) => names.has(n));
    const fresh = pressed.find((n) => !this.pressed.includes(n));
    this.pressed = pressed;
    return fresh ?? (pressed.includes(this.way) ? this.way : pressed[0]) ?? null;
  }

  stick(x, y, now) {
    const across = Math.abs(x);
    const along = Math.abs(y);
    const pull = { "a0-": [-x, along], "a0+": [x, along], "a1-": [-y, across], "a1+": [y, across] };
    const [on, aside] = pull[this.way] ?? [0, 0];
    if (on > RELEASE && !(aside >= ENGAGE && aside > on * TURN)) return this.way;
    if (Math.max(across, along) < ENGAGE) return null;
    const way = across > along ? (x < 0 ? "a0-" : "a0+") : y < 0 ? "a1-" : "a1+";
    const last = this.way ?? (now - this.lastAt < SPRING_MS ? this.last : null);
    return way === OPPOSITE[last] ? null : way;
  }
}
