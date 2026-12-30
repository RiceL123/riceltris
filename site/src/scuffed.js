import { createSignal } from "solid-js";
import { settings } from "./state.js";

// Scuffed: the game as a bad upload. A game is shown through a starved video codec (codec.js) and the menu through
// a filter that fakes one, every sound is crushed like a low-bitrate rip (audio.js), hard drops and clears go off
// like explosions, and the boards shake far harder. On from the Appearance page, or for one visit with ?lq in the address.
export const [lq, setLq] = createSignal(new URLSearchParams(location.search).has("lq"));
export const scuffed = { on: false };
export const isScuffed = () => settings.scuffed || lq();

// From the Appearance page: kept in the settings, and the visit's ?lq let go. Turned on, it says so with a bang.
export function scuff(app, on) {
  setLq(false);
  app.set("scuffed", on);
  if (!on) return;
  app.audio.unlock();
  app.audio.play("line_clear", 4);
  app.audio.warm();
}

// The menu's picture. The page is not a canvas a codec can take (a game's is: codec.js), so a filter fakes one: one
// pixel of every 8×8 block spread over it and laid over what is left of the detail, then oversaturated, and cut to a few
// shades a channel. It is run again over the whole page whenever anything on it moves, so it only has steps that read a
// pixel or two for each they write: no blurs. BLOCK is how far each pixel of a block is from the one that fills it, as
// red (across) and green (down); that one is a little off the middle, so no pixel is torn between two.
const SHADES = "0 0.12 0.3 0.5 0.7 0.88 1";
const ramp = (id, down, color) => `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${down ? 0 : 0.25}" y1="${down ? 0.25 : 0}" x2="${down ? 0 : 8.25}" y2="${down ? 8.25 : 0}"><stop stop-color="${color}"/><stop offset="1"/></linearGradient>`;
const BLOCK = `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">${ramp("x", false, "#f00")}${ramp("y", true, "#0f0")}<path d="M0 0h8v8H0z" fill="url(#x)"/><path d="M0 0h8v8H0z" fill="url(#y)" style="mix-blend-mode:screen"/></svg>`;
const FILTER = `<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" style="position:absolute" aria-hidden="true">
<filter id="scuffed" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
  <feImage href="data:image/svg+xml,${encodeURIComponent(BLOCK)}" x="0" y="0" width="8" height="8"/>
  <feTile result="grid"/>
  <feDisplacementMap in="SourceGraphic" in2="grid" scale="8" xChannelSelector="R" yChannelSelector="G"/>
  <feComposite in2="SourceGraphic" operator="arithmetic" k2="0.6" k3="0.4"/>
  <feColorMatrix type="saturate" values="1.9"/>
  <feComponentTransfer>
    <feFuncR type="discrete" tableValues="${SHADES}"/><feFuncG type="discrete" tableValues="${SHADES}"/><feFuncB type="discrete" tableValues="${SHADES}"/>
  </feComponentTransfer>
</filter></svg>`;

export function setScuffed(on) {
  if (on && !document.getElementById("scuffed")) document.body.insertAdjacentHTML("beforeend", FILTER);
  scuffed.on = on;
  document.documentElement.classList.toggle("scuffed", on);
}

// The shake. The core's own (on clears, spins and garbage) is made bigger, and a hard drop or a clear adds a kick
// of its own: a jolt that rattles and dies away. In cells, like the core's.
const SHAKE = 3;
const KICK_MS = 90;
const KICKED_MS = KICK_MS * 4; // by then it is well under a pixel, and the game need not be drawn for it
const kicks = new WeakMap();
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function kick(fx, now, power) {
  if (!scuffed.on || still()) return;
  const k = kicks.get(fx);
  const left = k ? k.power * Math.exp(-(now - k.at) / KICK_MS) : 0;
  kicks.set(fx, { at: now, power: Math.max(power, left), phase: Math.random() * 6.28 });
}

export const kicking = (fx, now) => scuffed.on && now - (kicks.get(fx)?.at ?? -Infinity) < KICKED_MS;

export function shake(fx, now) {
  const x = fx.shake_x(now);
  const y = fx.shake_y(now);
  if (!scuffed.on) return [x, y];
  const k = kicks.get(fx);
  const t = k ? now - k.at : Infinity;
  if (t > KICKED_MS) {
    if (k) kicks.delete(fx);
    return [x * SHAKE, y * SHAKE];
  }
  const a = k.power * Math.exp(-t / KICK_MS);
  return [x * SHAKE + a * Math.sin(t * 0.083 + k.phase) * Math.cos(t * 0.031), y * SHAKE + a * Math.cos(t * 0.071 + k.phase * 1.7)];
}

// How hard each sound kicks the board.
export const KICKS = { hard_drop: () => 0.3, line_clear: (lines) => 0.25 + lines * 0.18 };
