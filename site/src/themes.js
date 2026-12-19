import { createSignal } from "solid-js";
import { accent } from "./accent.js";

// The menu's themes, all in the one accent (accent.js). Dark is the base stylesheet itself (style.css); any
// other is a stylesheet laid over it, public/themes/<id>/theme.css. A theme repaints what it likes but places
// nothing the menu's motion measures: where those parts stand is the base's, and a theme moves them only through
// the variables the base places them with (scripts/check-themes.mjs holds them to it). When each part comes in
// is the base's too (--at), so a theme only decides how.
// Picked on the Appearance page and kept in the settings; ?theme=<id> picks one for the visit. A theme picked once the
// page is drawn wipes in over the old one along a slanted edge, the old held as a picture until the edge has passed.
// The choices: the system's (dark or light, as it prefers), the light one, the dark one. The button on the menu only
// switches between light and dark; the system's is picked on the Appearance page or from the search.
export const THEMES = [
  ["system", "System", "system"],
  ["light", "Light", "sun"],
  ["dark", "Dark", "moon"],
];

const known = (id) => THEMES.some(([k]) => k === id);
const entry = (id) => THEMES.find(([k]) => k === id) ?? THEMES[0];
export const themeName = (id) => entry(id)[1];
export const themeIcon = (id) => entry(id)[2];
const prefersDark = matchMedia("(prefers-color-scheme: dark)");
/** The theme drawn for choice `id`. */
const resolve = (id) => (id === "system" ? (prefersDark.matches ? "dark" : "light") : id);
let link = null;
// Counts the picks, so a theme that finishes loading after a later pick is dropped.
let picks = 0;
// The theme last asked for, on the page or on its way.
let wanted = null;
// The choice on show, which may be the system's.
const [shown, setShown] = createSignal(THEMES[0][0]);
export const themeNow = shown;
// The theme drawn, light or dark, the system's looked up when that is the choice.
const [drawn, setDrawn] = createSignal(resolve(THEMES[0][0]));
export const themeDrawn = drawn;
/** The theme the button on the menu switches to: the other of light and dark from the one drawn. */
export const flipTheme = () => (drawn() === "light" ? "dark" : "light");

// For the visit, from the address, until one is picked.
const asked = new URLSearchParams(location.search).get("theme");
let visit = known(asked) ? asked : null;
/** The theme to show while `kept` is the one in the settings. */
export const themeFor = (kept) => visit ?? kept;

/** Picks theme `id` in the settings, which shows it (app.apply). */
export function pickTheme(app, id) {
  visit = null;
  app.set("theme", id);
}

// A theme's stylesheet, fetched but not yet in force (media print), so the switch to it can happen in one frame.
function fetchTheme(id) {
  if (id === "dark") return Promise.resolve(null);
  const next = Object.assign(document.createElement("link"), { rel: "stylesheet", href: `themes/${id}/theme.css`, media: "print" });
  document.head.append(next);
  return new Promise((resolve) => {
    next.addEventListener("load", () => resolve(next), { once: true });
    next.addEventListener("error", () => resolve(next), { once: true });
  });
}

/** Puts choice `id` on the page: straight away before the page is drawn, and wiped in over the old one after. */
export function showTheme(id, wipe = true) {
  if (!known(id)) id = "system";
  setShown(id);
  setDrawn(resolve(id));
  return drawTheme(resolve(id), wipe);
}

// The system's choice follows it when it turns light or dark.
prefersDark.addEventListener("change", () => {
  if (shown() !== "system") return;
  setDrawn(resolve("system"));
  drawTheme(resolve("system"));
});

async function drawTheme(id, wipe = true) {
  if (id === wanted) return;
  wanted = id;
  const pick = ++picks;
  const next = await fetchTheme(id);
  if (pick !== picks) {
    next?.remove();
    return;
  }
  const swap = () => {
    link?.remove();
    link = next;
    if (link) link.media = "all";
    document.documentElement.dataset.theme = id;
    document.dispatchEvent(new Event("theme-change"));
  };
  if (!wipe || !document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches) swap();
  else wipeTo(swap);
}

// The new theme is drawn live under a picture of the old, which is cut back along a slanted edge sweeping left to
// right; a bar in the accent rides the edge. The bar is an element of its own for the length of the wipe, at rest
// past the right of the screen, where the sweep leaves it.
function wipeTo(swap) {
  const edge = document.createElement("div");
  edge.className = "theme-edge";
  edge.style.setProperty("--edge-rgb", accent.rgb);
  const t = document.startViewTransition(() => {
    swap();
    document.body.append(edge);
  });
  t.finished.finally(() => edge.remove());
}

/** The theme to draw the page in from the start: the visit's, or the one kept. */
export const initTheme = (kept) => showTheme(themeFor(kept), false);
