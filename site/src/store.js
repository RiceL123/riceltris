import { ACCENT } from "./accent.js";

const SETTINGS_KEY = "riceltris.settings";
const SETTINGS_VERSION = 2;

export const ACTIONS = ["move_left", "move_right", "soft_drop", "hard_drop", "rotate_cw", "rotate_ccw", "rotate_180", "hold", "restart"];
export const ACTION_IDS = Object.fromEntries(ACTIONS.map((a, i) => [a, i]));
export const ACTION_LABELS = {
  move_left: "Move left", move_right: "Move right", soft_drop: "Soft drop", hard_drop: "Hard drop",
  rotate_ccw: "Rotate CCW", rotate_cw: "Rotate CW", rotate_180: "Rotate 180", hold: "Hold", restart: "Retry",
};
export const ACTION_ORDER = ["move_left", "move_right", "soft_drop", "hard_drop", "rotate_ccw", "rotate_cw", "rotate_180", "hold", "restart"];

export const SDF_INSTANT = 10000;
export const SDF_STEPS = [1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 60, 80, 100, 150, 200, 300, 500, SDF_INSTANT];

export const DEFAULT_KEYS = {
  move_left: ["ArrowLeft"], move_right: ["ArrowRight"], soft_drop: ["ArrowDown"], hard_drop: ["Space"],
  rotate_ccw: ["KeyZ"], rotate_cw: ["KeyX", "ArrowUp"], rotate_180: ["KeyA"],
  hold: ["KeyC", "ShiftLeft", "ShiftRight"], restart: ["KeyR"],
};

// Work anywhere, in or out of a game; see shortcuts.js for the format.
export const DEFAULT_SHORTCUTS = { search: "Mod+KeyK", settings: "Mod+KeyO" };
export const SHORTCUT_ORDER = ["search", "settings"];
export const SHORTCUT_LABELS = { search: "Search", settings: "In-game settings" };

export const DEFAULT_PAD = {
  move_left: ["b14", "a0-"], move_right: ["b15", "a0+"], soft_drop: ["b13", "a1+"], hard_drop: ["b12"],
  rotate_ccw: ["b0"], rotate_cw: ["b1"], rotate_180: ["b3"], hold: ["b4", "b5"], restart: ["b8"],
};

const DEFAULTS = {
  mode: 4, randomizer: 0, das: 120, arr: 5, sdf: 300, volume: 40, voice: "Classic", pack: "",
  skin: "Classic", name: "", passthrough: 0, address: "", bot_turn_based: true, bot_pps: 1.5, bot_think: 0,
  bot_params: {}, keys: DEFAULT_KEYS, pad: DEFAULT_PAD, shortcuts: DEFAULT_SHORTCUTS, input_hud: true, shake: true, effects: true, parallax: true, versus_intro: true,
  touch: "gestures", touch_learnt: false, accent: ACCENT, theme: "system", scuffed: false,
  // What the volume goes back to from mute; 0 while that isn't known.
  volume_unmuted: 0,
};
export const DEFAULT_VOLUME = DEFAULTS.volume;

// What a save that lacks one of these means by it: the defaults from before they were made easier for new players, so
// that nobody's handling or volume changes under them.
const BEFORE = { das: 100, arr: 0, sdf: SDF_INSTANT, volume: 60 };
const RANGES = { das: [0, 5000], arr: [0, 5000], sdf: [1, SDF_INSTANT], volume: [0, 100], randomizer: [0, 2], passthrough: [0, 1], bot_pps: [0.2, 100], bot_think: [0, 60000] };

const isMap = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

/** The entries of `saved` that `good` takes, over those of `defaults`. */
const over = (defaults, saved, good) => ({ ...structuredClone(defaults), ...Object.fromEntries(Object.entries(isMap(saved) ? saved : {}).filter(([, v]) => good(v))) });

/** The settings in a save, whatever version it is from. A value that can't be used gets its default, and the rest are kept. */
function readSave(saved) {
  const s = { ...structuredClone(DEFAULTS), ...BEFORE, ...saved };
  for (const [key, usual] of Object.entries({ ...DEFAULTS, ...BEFORE })) {
    if (usual === null) continue;
    if (typeof s[key] !== typeof usual || isMap(s[key]) !== isMap(usual)) s[key] = structuredClone(usual);
    const range = RANGES[key];
    if (range) s[key] = Number.isFinite(s[key]) ? Math.min(range[1], Math.max(range[0], s[key])) : usual;
  }
  s.randomizer = Math.round(s.randomizer);
  const names = (v) => Array.isArray(v) && v.every((k) => typeof k === "string");
  s.keys = over(DEFAULT_KEYS, saved.keys, names);
  s.pad = over(DEFAULT_PAD, saved.pad, names);
  s.shortcuts = over(DEFAULT_SHORTCUTS, saved.shortcuts, (v) => typeof v === "string");
  s.bot_params = over({}, saved.bot_params, Number.isFinite);
  return s;
}

export function loadSettings() {
  let saved = null;
  try {
    saved = JSON.parse(localStorage.getItem(SETTINGS_KEY));
  } catch (e) {
    console.warn("settings unreadable, using defaults", e);
  }
  if (!isMap(saved)) saved = null;
  const s = saved ? readSave(saved) : structuredClone(DEFAULTS);
  if (!s.name) {
    s.name = `player${Math.floor(100 + Math.random() * 900)}`;
    saveSettings(s);
  }
  if (!(Number.isInteger(s.mode) && s.mode >= 0 && s.mode <= 4) || saved?.version !== SETTINGS_VERSION) s.mode = DEFAULTS.mode;
  s.version = SETTINGS_VERSION;
  return s;
}

export function saveSettings(s) {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(s));
  } catch (e) {
    console.warn("could not save settings", e);
  }
}

export function resetKeys(s) {
  s.keys = structuredClone(DEFAULT_KEYS);
  s.pad = structuredClone(DEFAULT_PAD);
  s.shortcuts = { ...DEFAULT_SHORTCUTS };
}

let dbPromise;
function db() {
  dbPromise ??= new Promise((resolve, reject) => {
    const req = indexedDB.open("riceltris", 1);
    req.onupgradeneeded = () => {
      for (const name of ["replays", "skins", "sounds"]) req.result.createObjectStore(name);
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  return dbPromise;
}

async function tx(store, mode, fn) {
  const d = await db();
  return new Promise((resolve, reject) => {
    const t = d.transaction(store, mode);
    const result = fn(t.objectStore(store));
    t.oncomplete = () => resolve(result.result ?? result);
    t.onerror = () => reject(t.error);
  });
}

export const files = {
  put: (store, key, value) => tx(store, "readwrite", (s) => s.put(value, key)),
  get: (store, key) => tx(store, "readonly", (s) => s.get(key)),
  delete: (store, key) => tx(store, "readwrite", (s) => s.delete(key)),
  keys: (store) => tx(store, "readonly", (s) => s.getAllKeys()),
};

export const REPLAY_KEEP = 100;
