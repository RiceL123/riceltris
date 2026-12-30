import { touchOn } from "./state.js";
import { SDF_INSTANT } from "./store.js";

// A tap ends sooner than this and stays this close to where it began, in pixels.
const TAP_MS = 300;
const TAP_SLOP = 10;
// Two fingers landing this close together are one two-finger tap.
const PAIR_MS = 160;
// Travel before a drag starts, so a wobbly tap doesn't move the piece.
const DRAG_START = 12;
// A flick is made within this time and is still going this fast, in pixels per millisecond, when the finger lifts.
const FLICK_MS = 220;
const FLICK_SPEED = 0.5;
const FLICK_PX = 28;
// How much of the way down has to have been part of the flick. Less is a soft drop that ended fast.
const FLICK_SHARE = 0.8;
const SPEED_WINDOW_MS = 100;
const SPEED_LEAST_MS = 30;
// A finger that lifts within this of its last move never stopped: the screen had just not reported it again yet.
const SAMPLE_MS = 35;
// After a round ends, so the last moves of it don't start the next.
const RETRY_WAIT_MS = 500;
const SEEK_PX = 44;
const ACTIVE_CELL = 0x80;
const GHOST_CELL = 0x40;
// From this soft drop on, a piece falls a row or more in a frame.
const FAST_SDF = 60;

export const GESTURES = [
  ["↔", "Drag sideways", "move"],
  ["↻", "Tap the right side", "rotate right"],
  ["↺", "Tap the left side", "rotate left"],
  ["⟲", "Tap with two fingers", "rotate 180"],
  ["↓", "Drag down", "soft drop"],
  ["⤓", "Flick down", "hard drop"],
  ["↑", "Flick up, or tap HOLD", "hold"],
];

/**
 * Playing by touching the board. Each finger is followed on its own, so one can steer while another taps. A finger
 * steers the piece a column per cell it travels, drops it when it goes down, and counts as a tap only if it did nothing else.
 */
export class Gestures {
  constructor(app) {
    this.app = app;
    this.fingers = new Map();
  }

  get on() {
    return touchOn() && this.app.settings.touch !== "buttons";
  }

  /** Whether the game is being played with them, rather than with keys or a controller on a touch screen. */
  get playing() {
    return this.on && this.app.input.byTouch;
  }

  get cell() {
    return this.app.screen.mine?.cell ?? 24;
  }

  start(t, now) {
    const f = {
      id: t.identifier, x: t.clientX, y: t.clientY, startX: t.clientX, startY: t.clientY, at: now,
      // Where the next column and the next drop are measured from.
      fromX: t.clientX, fromY: t.clientY, cols: 0,
      trail: [[now, t.clientX, t.clientY]], far: 0, acted: false, dragging: false, dropping: false, dropped: false, spentDrop: false, lowest: 0, pair: null,
      replay: this.app.session.in_replay(), over: this.over(),
    };
    for (const other of this.fingers.values()) {
      if (other.pair || other.acted || other.far > TAP_SLOP || now - other.at > PAIR_MS) continue;
      other.pair = f;
      f.pair = other;
      break;
    }
    this.fingers.set(f.id, f);
  }

  move(t, now) {
    const f = this.fingers.get(t.identifier);
    if (!f) return;
    f.x = t.clientX;
    f.y = t.clientY;
    f.far = Math.max(f.far, Math.hypot(f.x - f.startX, f.y - f.startY));
    f.trail.push([now, f.x, f.y]);
    while (f.trail.length > 2 && now - f.trail[1][0] >= FLICK_MS) f.trail.shift();
    if (f.pair && f.far > TAP_SLOP) this.unpair(f);
    if (f.over !== null || f.spent) return;
    if (f.replay) this.seek(f);
    else this.steer(f, now);
  }

  end(t, now, cancelled = false) {
    const f = this.fingers.get(t.identifier);
    if (!f) return;
    this.fingers.delete(f.id);
    const { input } = this.app;
    this.letGo(f);
    if (cancelled) { this.unpair(f); return; }
    if (f.over === null && !f.replay && !f.spent && this.flicked(f, now)) {
      this.press("hard_drop", f);
      this.app.hintDone();
      return;
    }
    if (f.acted || f.far > Math.max(TAP_SLOP, this.cell * 0.4) || now - f.at > TAP_MS) { this.unpair(f); return; }
    if (f.pair) {
      // The first of the two to lift waits for the other.
      if (!f.pair.lifted) { f.lifted = true; return; }
      if (f.over === null && !f.replay) this.press("rotate_180", f);
      return;
    }
    this.tap(f, now);
  }

  reset() {
    for (const f of this.fingers.values()) this.letGo(f);
    this.fingers.clear();
  }

  /**
   * A piece has locked: fingers still down start afresh. One that was dropping it has to move sideways or lift before
   * it drops again, so going on down never drops the next piece too.
   */
  locked() {
    if (--this.app.hintPieces === 0) this.app.hintDone();
    for (const f of this.fingers.values()) {
      if (f.dropping) {
        this.letGo(f);
        f.spentDrop = true;
      }
      f.fromY = f.y;
      f.trail = [f.trail[f.trail.length - 1]];
    }
  }

  drop(f) {
    this.app.input.touch("soft_drop", true, f.id);
    f.holding = true;
  }

  /** The game has moved on a frame. An instant soft drop is done by then, and a fast one once the piece is down: held any longer it would drop the next piece too. */
  ticked() {
    const { sdf } = this.app.settings;
    if (sdf < FAST_SDF || ![...this.fingers.values()].some((f) => f.holding)) return;
    // A piece that is down covers its ghost.
    if (sdf < SDF_INSTANT && this.app.feed.board().some((c) => c & GHOST_CELL)) return;
    for (const f of this.fingers.values()) {
      if (!f.holding) continue;
      this.app.input.touch("soft_drop", false, f.id);
      f.holding = false;
    }
  }

  letGo(f) {
    if (f.holding) this.app.input.touch("soft_drop", false, f.id);
    f.holding = false;
    f.dropped ||= f.dropping;
    f.dropping = false;
  }

  unpair(f) {
    const other = f.pair;
    if (!other) return;
    f.pair = other.pair = null;
    // Its partner turned out to be steering, so a tap that was waiting for it is a tap of its own.
    if (other.lifted) this.tap(other, performance.now());
  }

  press(action, f) {
    this.app.input.touch(action, true, f.id);
    this.app.input.touch(action, false, f.id);
    f.acted = true;
  }

  tap(f, now) {
    const { session, screen, input } = this.app;
    if (f.over !== null) {
      if (f.at - f.over < RETRY_WAIT_MS) return;
      input.touch("restart", true, f.id);
      input.touch("restart", false, f.id);
      return;
    }
    if (f.replay) {
      session.replay_control("pause");
      screen.dirty = true;
      return;
    }
    if (screen.onHold(f.startX, f.startY)) this.press("hold", f);
    else this.press(f.startX < screen.middle() ? "rotate_ccw" : "rotate_cw", f);
  }

  /** When the round on screen ended, or null while it runs. */
  over() {
    const { stats, overAt } = this.app.screen;
    const ended = (stats.state === "finished" || stats.state === "top_out") && !this.app.session.in_replay();
    return ended ? overAt : null;
  }

  /** Where the finger was `ms` ago, or the first that is known of it. */
  before(f, now, ms) {
    let from = f.trail[0];
    for (const p of f.trail) if (now - p[0] >= ms) from = p;
    return from;
  }

  /** Pixels per millisecond downwards: the fastest it comes to from any moment just before now, so a rest counts against it. */
  speed(f, lifted) {
    const now = Math.max(f.trail[f.trail.length - 1][0], lifted - SAMPLE_MS);
    const over = ([at, , y]) => (f.y - y) / Math.max(SPEED_LEAST_MS, now - at);
    let best = over(this.before(f, now, SPEED_WINDOW_MS));
    for (const p of f.trail) {
      if (now - p[0] < SPEED_LEAST_MS || now - p[0] > SPEED_WINDOW_MS) continue;
      const v = over(p);
      if (Math.abs(v) > Math.abs(best)) best = v;
    }
    return best;
  }

  steer(f, now) {
    const cell = this.cell;
    const dy = f.y - f.fromY;
    const across = Math.abs(f.x - f.fromX - f.cols * cell);
    if (f.dropping) {
      f.lowest = Math.max(f.lowest, f.y);
      // Coming back up lets go of the drop.
      if (f.lowest - f.y > cell * 0.8) {
        this.letGo(f);
        f.fromX = f.x - f.cols * cell;
        f.fromY = f.y;
      }
    } else if (!f.spentDrop && dy >= Math.max(cell, 22) && dy > across * 1.5) {
      f.dropping = true;
      f.lowest = f.y;
      f.acted = true;
      this.drop(f);
      f.fromX = f.x - f.cols * cell;
    } else if (!f.dropped && -dy >= Math.max(cell * 1.2, 30) && -dy > across * 1.5 && this.speed(f, now) < -FLICK_SPEED) {
      this.press("hold", f);
      f.spent = true;
      return;
    }
    // A finger on its way down fast is dropping the piece, whichever way it drifts.
    if (f.dropping && this.speed(f, now) > FLICK_SPEED) {
      f.fromX = f.x - f.cols * cell;
      return;
    }
    const dx = f.x - f.fromX;
    if (!f.dragging && (Math.abs(dx) < Math.max(DRAG_START, cell * 0.6) || Math.abs(dx) < Math.abs(dy))) return;
    f.dragging = true;
    while (Math.abs(dx / cell - f.cols) > 0.6) {
      const dir = dx / cell > f.cols ? 1 : -1;
      const before = this.left();
      this.press(dir > 0 ? "move_right" : "move_left", f);
      f.cols += dir;
      f.spentDrop = false;
      if (!f.dropping) f.fromY = f.y;
      if (this.left() !== before) {
        // Over an edge, the piece goes on down.
        if (f.dropping && !f.holding) this.drop(f);
        continue;
      }
      // Against a wall: count from here, so turning back answers at once.
      f.fromX = f.x - f.cols * cell;
      break;
    }
  }

  flicked(f, now) {
    if (f.spentDrop) return false;
    const all = f.y - f.fromY;
    const recent = f.y - this.before(f, now, FLICK_MS)[2];
    return recent >= Math.max(FLICK_PX, this.cell) && recent >= all * FLICK_SHARE && this.speed(f, now) >= FLICK_SPEED;
  }

  /** The column of the falling piece's left edge. */
  left() {
    const board = this.app.feed.board();
    const { W } = this.app.screen;
    let min = W;
    for (let i = 0; i < board.length; i++) if (board[i] & ACTIVE_CELL) min = Math.min(min, i % W);
    return min;
  }

  seek(f) {
    const dx = f.x - f.fromX;
    const dy = f.y - f.startY;
    const run = (cmd) => { this.app.session.replay_control(cmd); this.app.screen.dirty = true; f.acted = true; };
    if (!f.dragging && Math.abs(dy) > SEEK_PX && Math.abs(dy) > Math.abs(dx) * 1.5) {
      run(dy < 0 ? "faster" : "slower");
      f.spent = true;
      return;
    }
    if (Math.abs(dx) < SEEK_PX || (!f.dragging && Math.abs(dx) < Math.abs(dy))) return;
    f.dragging = true;
    run(dx > 0 ? "forward" : "back");
    f.fromX = f.x;
  }
}
