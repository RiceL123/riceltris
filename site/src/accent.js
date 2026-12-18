// The one accent every theme is painted in: the player's pick (settings.accent). It is set on the root as
// --accent, with the ink that reads on it as --on-accent and the colour as "r,g,b" in --accent-rgb, and the
// canvases read it from `accent` here.
export const ACCENT = "#ffe100";
const INK = "#121316";
const WHITE = "#f7f6f2";
// The menu's darkest ground, what the accent is drawn on as a line or as type.
const STAGE = "#0c0d0f";

// The ones offered, round the colour wheel from the first. Each has an ink that reads on it at APCA Lc 60 or more,
// and itself reads on the stage at 35 or more.
export const ACCENTS = [
  ["#ffe100", "Yellow"],
  ["#ff9a2e", "Orange"],
  ["#ff4b4b", "Red"],
  ["#ff85bd", "Pink"],
  ["#9b6bff", "Violet"],
  ["#4f78ff", "Blue"],
  ["#22d0ee", "Cyan"],
  ["#b4f000", "Lime"],
];
export const accentName = (hex) => ACCENTS.find(([h]) => h === hex)?.[1] ?? hex.toUpperCase();

export const accent = { hex: ACCENT, rgb: "255,225,0", on: INK };

const rgbOf = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hexOf = (rgb) => `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;

// How far apart two colours read, one as type on the other: APCA's Lc (0 to about 106), either way round.
function luminance(hex) {
  const [r, g, b] = rgbOf(hex).map((v) => (v / 255) ** 2.4);
  const y = 0.2126729 * r + 0.7151522 * g + 0.072175 * b;
  return y > 0.022 ? y : y + (0.022 - y) ** 1.414;
}
function contrast(text, ground) {
  const t = luminance(text), g = luminance(ground);
  const c = (g > t ? g ** 0.56 - t ** 0.57 : g ** 0.65 - t ** 0.62) * 1.14;
  return Math.abs(c) < 0.1 ? 0 : Math.abs(c) * 100;
}

export const validAccent = (hex) => (typeof hex === "string" && /^#[0-9a-f]{6}$/i.test(hex) ? hex.toLowerCase() : ACCENT);

// sRGB (0 to 255) to OKLab and back, so a colour can be made lighter without changing its hue.
const lin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const gamma = (c) => 255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
function toLab(rgb) {
  const [r, g, b] = rgb.map((v) => lin(v / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}
function toRgb([L, a, b]) {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const rgb = [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
  return rgb.every((c) => c >= -0.001 && c <= 1.001) ? rgb.map((c) => gamma(Math.min(1, Math.max(0, c)))) : null;
}

/** `hex`, or if it is too dark to make out on the menu, the same hue lightened until it can be. */
export function visible(hex) {
  hex = validAccent(hex);
  if (contrast(hex, STAGE) >= 35) return hex;
  const [L, a, b] = toLab(rgbOf(hex));
  for (let up = L; up <= 1; up += 0.01) {
    // As light as it needs to be, as strong as it can be there.
    for (let k = 1; k > 0; k -= 0.05) {
      const rgb = toRgb([up, a * k, b * k]);
      if (!rgb) continue;
      const lifted = hexOf(rgb);
      if (contrast(lifted, STAGE) >= 35) return lifted;
      break;
    }
  }
  return ACCENT;
}

export function setAccent(pick) {
  const hex = visible(pick);
  if (hex === accent.hex && document.documentElement.style.getPropertyValue("--accent")) return;
  const rgb = rgbOf(hex);
  Object.assign(accent, { hex, rgb: rgb.join(","), on: contrast(INK, hex) >= contrast(WHITE, hex) ? INK : WHITE });
  const root = document.documentElement.style;
  root.setProperty("--accent", hex);
  root.setProperty("--on-accent", accent.on);
  root.setProperty("--accent-rgb", accent.rgb);
  // For what a stylesheet can only pick, not mix: a drawn arrow, say, dark or light to suit.
  document.documentElement.dataset.onAccent = accent.on === INK ? "dark" : "light";
  document.dispatchEvent(new Event("accent-change"));
}
