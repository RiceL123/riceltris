// The keys, the controller and the pointer on a page of the menu.
//
// A page is zones, marked data-zone in its markup, and a zone has stops: the controls in it that can take the focus.
//   list    the cards. It is one stop, the selected card, however many there are; up and down select another.
//   centre  the frame. Its stops are whatever the page has put in it, or the frame itself where that has none.
//   others  every control in them.
// One thing is current: what the pointer is on or what has the focus, whichever moved last. Scrolling with the pointer
// moves it too, over what is scrolled under it. The selector is drawn around it, and Enter and the arrows start from it. Tab follows the markup, which is in the order
// top, list, centre, bar, tiles. Esc goes back to the list before it leaves the page.
// What a mouse pressed can slide out from under it, as a card does when the list brings it to the middle. Until the
// mouse moves, a press there is for what it pressed before, while the selector is still on that.
//
// A control made of several parts is marked data-group, and the selector takes it as one. In a group of "centre",
// such as a board to play, that one is the frame.

const STOP = "button, a[href], input, textarea, [tabindex='0']";
// What the pointer can be on.
const HIT = `${STOP}, [data-group], [data-zone="centre"]`;
const DIRS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
// A mouse has to move this far to take over from the keys, or to press somewhere new, so a knock doesn't.
const TAKEOVER_PX = 8;
// How far a panel scrolls for one press, and what it shows past a control it has brought into view.
const SCROLL_STEP = 80;
const REVEAL_PAD = 14;
// Straight ahead counts for this much more than off to the side.
const ASIDE = 2.5;

const middle = (r) => [r.left + r.width / 2, r.top + r.height / 2];
const gap = (lo, hi, v) => (v < lo ? lo - v : v > hi ? v - hi : 0);

// Where the mouse last was, on any page: a menu that opens under a mouse at rest keeps the focus it was given.
let mouse = [NaN, NaN];
// The same place in the page, to look up what is there now after a scroll.
let spot = [0, 0];
addEventListener("pointermove", (e) => {
  mouse = [e.screenX, e.screenY];
  spot = [e.clientX, e.clientY];
});

/** The nearest of `places` ({ rect }) from `rect` in `dir`; with `row`, only those level with it. */
function nearest(places, rect, dir, row = false) {
  const [axis, side] = dir[0] ? [0, 1] : [1, 0];
  const from = middle(rect);
  const edge = dir[0] > 0 ? rect.right : dir[0] < 0 ? rect.left : dir[1] > 0 ? rect.bottom : rect.top;
  const spans = (r) => [[r.left, r.right], [r.top, r.bottom]];
  let best = null;
  let least = Infinity;
  for (const p of places) {
    if ((middle(p.rect)[axis] - edge) * dir[axis] <= 0) continue;
    const span = spans(p.rect);
    const aside = gap(...span[side], from[side]);
    if (row && aside > 0) continue;
    const score = gap(...span[axis], from[axis]) + ASIDE * aside;
    if (score < least) {
      least = score;
      best = p;
    }
  }
  return best;
}

export class MenuFocus {
  /**
   * `page` is what it needs to know of the page:
   *   stage, list, centre   elements
   *   key()                 which page is open, "" for the menu itself
   *   selected()            the selected card
   *   step(d, card)         up and down on the list, from a card
   *   adjust(d)             left and right on the selected card, true if that changed something
   *   busy()                whether the centre has the keys to itself
   *   changed()             called when something else may be current
   */
  constructor(page) {
    Object.assign(this, page);
    // What the pointer is on, while it is what moved last, and where it was when the focus moved.
    this.over = null;
    this.rest = null;
    // The focus, where it was given by keys, to notice when what has it goes.
    this.held = null;
    // The height the frame was entered at from the side, to leave it at on the other.
    this.lane = null;
    // Something has scrolled since the view last came to rest.
    this.drifted = false;
    // What a mouse pressed last, and where; and what a press was sent on to, for the click that follows it.
    this.pressed = null;
    this.sent = null;

    const off = new AbortController();
    const on = (el, type, fn, opts) => el.addEventListener(type, fn, { signal: off.signal, ...opts });
    on(this.stage, "pointermove", (e) => this.pointed(e));
    on(this.stage, "wheel", (e) => this.point(e.target, e.clientY), { passive: true });
    // Before anything in the page sees the press.
    on(this.stage, "pointerdown", (e) => this.pressing(e), { capture: true });
    on(this.stage, "click", (e) => this.clicking(e), { capture: true });
    // Scroll events don't bubble, and the list and the panels in the frame both scroll.
    on(this.stage, "scroll", () => this.scrolled(), { capture: true, passive: true });
    on(document, "focusin", (e) => this.focused(e.target));
    on(document, "focusout", () => this.changed());
    this.gone = new MutationObserver(() => this.recover());
    this.gone.observe(this.stage, { childList: true, subtree: true });
    this.stop = () => {
      off.abort();
      this.gone.disconnect();
    };
  }

  zone(el) {
    return el.closest("[data-zone]");
  }

  /** With `every`, also what only the arrows and the pointer reach, as all cards but the selected one are. */
  stops(zone, every = false) {
    return [...zone.querySelectorAll(STOP)].filter((el) => (every || el.tabIndex >= 0) && !el.disabled && el.getClientRects().length);
  }

  pointed(e) {
    if (e.pointerType === "touch") return;
    if (Math.hypot(e.screenX - (this.rest ?? mouse)[0], e.screenY - (this.rest ?? mouse)[1]) < (this.rest ? TAKEOVER_PX : 1)) return;
    this.point(e.target, e.clientY);
  }

  /** The pointer is what moved last, and is on `el`, at `y`. */
  point(el, y) {
    this.rest = null;
    this.lane = null;
    this.over = this.hit(el, y) ?? this.over;
    this.changed();
  }

  // Between two cards it is on the nearer one.
  hit(el, y) {
    return el.closest(HIT) ?? (this.list.contains(el) ? this.card((r) => Math.abs((r.top + r.bottom) / 2 - y)) : null);
  }

  /** A press of the mouse where it pressed before, for what it pressed then, if that is still what is current. */
  pressing(e) {
    if (!e.isTrusted) return;
    this.sent = null;
    const last = this.pressed;
    this.pressed = null;
    if (e.pointerType !== "mouse" || e.button !== 0) return;
    const still = last && Math.hypot(e.screenX - last.at[0], e.screenY - last.at[1]) < TAKEOVER_PX;
    if (still && last.el.isConnected && !last.el.contains(e.target) && this.current() === last.el) {
      this.pressed = last;
      this.sent = last.el;
      this.pass(e, last.el);
      // Kept from the browser too, which would give the focus to what is there now.
      last.el.focus({ preventScroll: true });
      return;
    }
    const el = e.target.closest(HIT);
    if (el) this.pressed = { el, at: [e.screenX, e.screenY] };
  }

  clicking(e) {
    if (!this.sent || !e.isTrusted || !e.detail) return;
    const el = this.sent;
    this.sent = null;
    this.pass(e, el);
  }

  /** `e` goes to `el` in its place. */
  pass(e, el) {
    e.stopPropagation();
    e.preventDefault();
    el.dispatchEvent(new e.constructor(e.type, e));
  }

  card(far) {
    let best = null;
    let least = Infinity;
    for (const el of this.stops(this.list, true)) {
      const d = far(el.getBoundingClientRect());
      if (d < least) {
        least = d;
        best = el;
      }
    }
    return best;
  }

  // What was under the pointer has moved on, and something else is there now. The keys' place is their own.
  scrolled() {
    this.drifted = true;
    const el = this.beneath();
    if (el) this.over = this.hit(el, spot[1]) ?? this.over;
    this.changed();
  }

  /**
   * The view has come to rest. It turns to what is current, so after a scroll the pointer may be on something else by
   * now; between two cards it stays with the one it had.
   */
  settled() {
    if (!this.drifted) return;
    this.drifted = false;
    const el = this.beneath()?.closest(HIT);
    if (!el || el === this.over) return;
    this.over = el;
    this.changed();
  }

  beneath() {
    const el = this.over && document.elementFromPoint(...spot);
    return el && this.stage.contains(el) ? el : null;
  }

  focused(el) {
    this.over = null;
    this.rest = mouse;
    this.held = this.stage.contains(el) && el.matches(":focus-visible") ? { el, zone: this.zone(el), page: this.key() } : null;
    this.changed();
  }

  /** Forgets what the pointer is on, as when the page under it has gone. */
  release() {
    this.over = null;
    this.changed();
  }

  current() {
    if (this.over?.isConnected) return this.shown(this.over);
    const el = document.activeElement;
    return this.stage.contains(el) ? this.shown(el) : null;
  }

  // For a card that has been scrolled out of the list, the last one on that side still in it.
  shown(el) {
    const { list } = this;
    if (el.parentElement !== list || list.scrollHeight <= list.clientHeight) return el;
    const y = (card) => card.offsetTop + card.offsetHeight / 2 - list.scrollTop;
    const at = y(el);
    if (at > 0 && at < list.clientHeight) return el;
    const inside = this.stops(list, true).filter((card) => y(card) > 0 && y(card) < list.clientHeight);
    return inside.at(at <= 0 ? 0 : -1) ?? el;
  }

  /** What the selector goes around. */
  target() {
    const el = this.busy() ? null : this.current();
    const group = el?.closest("[data-group]");
    return (group && group.dataset.group !== "centre" ? group : !group && el) || this.centre;
  }

  go(el) {
    if (!el) return false;
    this.over = null;
    this.lane = null;
    el.focus({ preventScroll: true });
    if (el !== this.centre && this.centre.contains(el)) this.reveal(el);
    this.changed();
    return true;
  }

  toList() {
    return this.go(this.selected());
  }

  /** Into the centre, to the first thing there is to use; false where there is none. */
  enter() {
    return this.go(this.stops(this.centre)[0]);
  }

  // Out of the centre, or of a field in the bar, which keeps its keys to itself while it has the focus.
  leave() {
    const el = document.activeElement;
    const inside = this.centre.contains(el) || (el?.tagName === "INPUT" && this.stage.contains(el));
    return !!this.key() && inside && this.toList();
  }

  reveal(el) {
    const box = el.closest("[data-scrolls]");
    if (!box || box.scrollHeight <= box.clientHeight) {
      el.scrollIntoView({ block: "nearest" });
      return;
    }
    const r = el.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    const k = b.height / box.clientHeight;
    if (r.top < b.top) box.scrollTop -= (b.top - r.top) / k + REVEAL_PAD;
    else if (r.bottom > b.bottom) box.scrollTop += (r.bottom - b.bottom) / k + REVEAL_PAD;
  }

  // What had the focus has gone, as an invite does when it is dropped. What is left beside it has the focus next.
  recover() {
    const { held } = this;
    if (!held || held.el.isConnected) return;
    this.held = null;
    if (document.activeElement !== document.body) return;
    if (held.zone !== this.centre || held.page !== this.key() || !this.enter()) this.toList();
  }

  move(dir) {
    const from = this.current() ?? this.selected() ?? this.centre;
    const zone = this.zone(from);
    const across = dir[0] !== 0;
    if (zone === this.list) {
      // The card that is pointed at may not be the one that is selected, and the keys go on from there.
      const card = this.over ? from : this.selected();
      if (!across) {
        this.over = null;
        this.step(dir[1], card);
        return;
      }
      if (card !== this.selected()) {
        this.go(card);
        return;
      }
      if (this.adjust(dir[0])) return;
    }
    const at = from.getBoundingClientRect();
    const rect = from === this.centre && across && this.lane !== null ? new DOMRect(at.left, this.lane, at.width, 0) : at;
    const place = (el) => ({ rect: el.getBoundingClientRect(), go: () => this.go(el) });

    // Over what is in the zone first, sideways along a row, then to what is left to read of it.
    const here = nearest(this.stops(zone).filter((el) => el !== from).map(place), rect, dir, across);
    if (here) {
      here.go();
      return;
    }
    if (!across && this.scroll(zone, dir[1])) return;

    // The list and the centre are entered as a whole, wherever in them is nearest.
    const places = [];
    for (const z of this.stage.querySelectorAll("[data-zone]")) {
      if (z === zone) continue;
      if (z === this.list) places.push({ rect: z.getBoundingClientRect(), go: () => this.toList() });
      else if (z === this.centre) places.push({ rect: z.getBoundingClientRect(), go: () => this.enter() || this.frame(across ? middle(rect)[1] : null) });
      else places.push(...this.stops(z).map(place));
    }
    nearest(places, rect, dir)?.go();
  }

  frame(lane) {
    this.go(this.centre);
    this.lane = lane;
  }

  scroll(zone, d) {
    const box = zone.querySelector("[data-scrolls]");
    if (!box) return false;
    const from = box.scrollTop;
    box.scrollTop += d * SCROLL_STEP;
    return box.scrollTop !== from;
  }

  press() {
    (this.current() ?? this.selected())?.click();
  }

  /** True if the key was for the menu. */
  keydown(e) {
    const el = document.activeElement;
    const dir = DIRS[e.code];
    if (e.code === "Escape") return this.leave();
    if (e.code === "Tab") this.release();
    if (el.tagName === "INPUT" || el.tagName === "TEXTAREA") {
      // One line of text has no up or down of its own.
      if (el.type !== "text" || !dir?.[1]) return false;
      this.move(dir);
      return true;
    }
    if (dir) {
      this.move(dir);
      return true;
    }
    if (!["Enter", "NumpadEnter", "Space"].includes(e.code)) return false;
    // Held down, a button would be pressed over and over.
    if (e.repeat) return true;
    // A focused button is the browser's to press.
    if (this.current() === el && el.tagName === "BUTTON") return false;
    this.press();
    return true;
  }
}
