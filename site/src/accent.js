// The one accent every theme is painted in: the player's pick (settings.accent). It is set on the root as
// --accent, with the ink that reads on it as --on-accent and the colour as "r,g,b" in --accent-rgb, and the
// canvases read it from `accent` here.
export const ACCENT = "#ffe100";
const INK = "#121316";
const WHITE = "#f7f6f2";

export const accent = { hex: ACCENT, rgb: "255,225,0", on: INK };

const lin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);

// How light a colour looks (OKLab's L, 0 to 1): above about two thirds dark ink reads better on it, below it white.
function lightness([r, g, b]) {
  const [R, G, B] = [r, g, b].map((v) => lin(v / 255));
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  return 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
}

export const validAccent = (hex) => (typeof hex === "string" && /^#[0-9a-f]{6}$/i.test(hex) ? hex.toLowerCase() : ACCENT);

export function setAccent(pick) {
  const hex = validAccent(pick);
  if (hex === accent.hex && document.documentElement.style.getPropertyValue("--accent")) return;
  const rgb = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  Object.assign(accent, { hex, rgb: rgb.join(","), on: lightness(rgb) > 0.68 ? INK : WHITE });
  const root = document.documentElement.style;
  root.setProperty("--accent", hex);
  root.setProperty("--on-accent", accent.on);
  root.setProperty("--accent-rgb", accent.rgb);
  document.dispatchEvent(new Event("accent-change"));
}
