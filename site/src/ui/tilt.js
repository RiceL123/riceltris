// The device's turn, from its gyroscope, as a little more tilt for the menu on phones and tablets. The menu turns
// against the device, as a scene behind glass would, and eases back to level while the device is held still at
// any angle, so only movement shows. iOS sends nothing until the player allows it: if nothing has come by their
// first tap on the menu, they are asked then, and not again once they have said no.

// The most it adds to the aim, in the stage widths and heights the aim is measured in (its whole swing is about 1).
const REACH = 0.12;
// Degrees of turn that take it most of the way there.
const RANGE = 14;
// How fast an angle the device is held at is let go of, in seconds.
const SETTLE_S = 1.6;
// Smaller changes are dropped, so a device at rest lets the menu sleep.
const STEP = 0.0015;
const REFUSED = "riceltris.tilt";

// The device's turn rates about the screen's own up and right axes, in degrees a second, however it is held.
function screenRates(r) {
  const angle = screen.orientation?.angle ?? window.orientation ?? 0;
  switch ((angle + 360) % 360) {
    case 90: return [r.beta, -r.gamma];
    case 180: return [-r.gamma, -r.beta];
    case 270: return [-r.beta, r.gamma];
    default: return [r.gamma, r.beta];
  }
}

/**
 * Calls `onTilt(x, y)` with the offset to add to the menu's aim as the device turns, while `active()` says the
 * menu can show it. Returns what stops it.
 */
export function followTilt(onTilt, active) {
  if (typeof DeviceMotionEvent === "undefined") return () => {};
  let h = 0;
  let v = 0;
  let last = null;
  let sent = [0, 0];
  let heard = false;
  const moved = (e) => {
    const r = e.rotationRate;
    if (r?.beta == null || r?.gamma == null) return;
    heard = true;
    const now = e.timeStamp / 1000;
    const dt = last === null ? 0 : Math.min(0.1, Math.max(0, now - last));
    last = now;
    const [up, right] = screenRates(r);
    const keep = Math.exp(-dt / SETTLE_S);
    h = (h + up * dt) * keep;
    v = (v + right * dt) * keep;
    if (!active()) return;
    // Turned right edge away (h > 0) or top edge nearer (v > 0), the menu turns the other way to stay put.
    let x = -REACH * Math.tanh(h / RANGE);
    let y = -REACH * Math.tanh(v / RANGE);
    if (Math.abs(x) < STEP && Math.abs(y) < STEP) x = y = 0;
    if (Math.abs(x - sent[0]) < STEP && Math.abs(y - sent[1]) < STEP && (x || y || !(sent[0] || sent[1]))) return;
    sent = [x, y];
    onTilt(x, y);
  };
  addEventListener("devicemotion", moved);
  let tap = null;
  // Other browsers have requestPermission too, but send without it: only a device that has sent nothing is asked,
  // in a tap, as iOS wants, and only where the menu tilts.
  if (typeof DeviceMotionEvent.requestPermission === "function" && localStorage.getItem(REFUSED) !== "no") {
    tap = () => {
      if (!heard && !active()) return;
      removeEventListener("touchend", tap, true);
      tap = null;
      if (heard) return;
      DeviceMotionEvent.requestPermission().then((answer) => {
        if (answer !== "granted") localStorage.setItem(REFUSED, "no");
      }, () => {});
    };
    addEventListener("touchend", tap, true);
  }
  return () => {
    removeEventListener("devicemotion", moved);
    if (tap) removeEventListener("touchend", tap, true);
  };
}
