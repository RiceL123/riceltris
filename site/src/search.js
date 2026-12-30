import { createMemo, flush } from "solid-js";
import { MENU_PAGES, MODES, SETTING_TABS } from "./modes.js";
import { resumable, settings } from "./state.js";
import { THEMES, pickTheme, themeNow } from "./themes.js";

// The pages whose items can be found one by one, and not only as a page.
const DEEP = ["handling", "controls", "skins", "sound", "scoring", "coldclear", "lan", "about"];

// What else someone might call a thing.
const WORDS = {
  handling: "das arr sdf speed", controls: "keys keyboard controller bindings rebind touch", skins: "theme colors colours blocks", sound: "audio volume mute",
  coldclear: "bot engine opponent ai", replays: "watch history recordings", scoring: "attack table damage", about: "credits license licence version source", lan: "multiplayer friend online host join",
  "handling/das": "delayed auto shift", "handling/arr": "auto repeat rate speed", "handling/sdf": "soft drop factor speed", "handling/order": "7-bag 14-bag random randomizer",
  "handling/share": "export copy settings code backup config transfer send friend", "handling/use-code": "import paste load settings config restore", "handling/undo-code": "import settings back restore",
  "controls/touch": "gestures swipe drag tap flick on-screen buttons mobile phone", "controls/hud": "show pressed keys buttons overlay hud", "controls/reset": "default bindings keys",
  "sound/volume": "audio mute loud quiet", "sound/voice": "audio synth", "sound/pack": "audio files tetr.io", "sound/import": "audio files import tetr.io",
  "skins/theme": "look style design appearance menu system dark light mode", "skins/accent": "colour color highlight tint yellow custom", "skins/shake": "screen effects motion", "skins/effects": "particles pixel bursts", "skins/parallax": "motion tilt 3d depth turn perspective animation", "skins/versus_intro": "vs announcement opponent name cold clear tuning countdown animation splash", "skins/scuffed": "low quality lq crunchy deep fried jpeg bitrate compressed explosions", "skins/import": "image file tetr.io jstris",
  "coldclear/pace": "turn-based real-time", "coldclear/speed": "pps pieces per second", "coldclear/think": "pause delay before move", "coldclear/reset": "default weights",
};

function wordsFor(key, it) {
  const own = WORDS[`${key}/${it.id}`] ?? "";
  if (it.action) return "key binding keyboard controller button rebind";
  if (it.id.startsWith("shortcut-")) return "shortcut key binding hotkey";
  return key === "coldclear" ? `${own} bot engine weight` : key === "skins" ? `${own} skin theme block` : own;
}

/**
 * Everything the search can find, as a function to read it with: pages fill in late, and a room has other items than
 * the way into one. `build(key)` makes a page of the menu, and `open(key, id)` opens one, on that item of it.
 */
export function searchIndex(app, build, open) {
  const tabs = new Set(SETTING_TABS.map((t) => t[1]));
  const menu = [["LAN Room", "lan", "lan", "Play a friend: one room code, no server."], ...MENU_PAGES];
  const pages = menu.map(([label, icon, key, hint]) => ({
    id: key, label, icon, hint, path: tabs.has(key) ? "Settings" : "Page", words: WORDS[key], front: true, verb: "Open", run: () => open(key),
  }));
  const games = MODES.map((m, i) => ({
    id: `play/${m.key}`, label: m.name, icon: m.icon, hint: m.sub, path: "Start a game", words: "play mode", front: true, verb: "Start", run: () => app.start(i),
  }));
  const rest = [
    { id: "settings", label: "Settings", icon: "settings", hint: "How pieces move, keys, skins, sound and Cold Clear.", path: "Page", words: "options preferences", verb: "Open", run: () => open("handling") },
    { id: "menu", label: "Main menu", icon: "zen", hint: "The five modes.", path: "Page", words: "home start title", verb: "Open", run: () => open("") },
    {
      id: "name", label: "Player name", icon: "versus", value: () => settings.name, hint: "What the others see in a room.", path: "Menu", words: "nickname username", verb: "Change",
      run: () => {
        open("");
        flush();
        document.querySelector(".badge input").focus();
      },
    },
  ];
  // Each theme as a result of its own, which switches to it at once.
  const THEME_HINTS = { system: "Dark or light, as the system prefers.", light: "Greyboard and paper.", dark: "The original: black and lines." };
  const themes = THEMES.map(([id, name, icon]) => ({
    id: `theme/${id}`, label: `Theme: ${name}`, icon, hint: THEME_HINTS[id], value: () => (themeNow() === id ? "Current" : ""), path: "Theme",
    words: `switch change look appearance mode ${id === "system" ? "auto automatic os device" : ""}`, verb: "Switch", run: () => pickTheme(app, id),
  }));
  const deep = DEEP.map((key) => [key, menu.find((p) => p[2] === key), build(key)]);
  const path = (key, page) => (tabs.has(key) ? `Settings › ${page}` : page);
  const waiting = createMemo(() => !!resumable());
  return () => {
    const game = waiting() ? [{ id: "resume", label: "Resume", icon: "replays", hint: resumable, path: "In progress", words: "continue back game", front: true, verb: "Resume", run: () => app.resume() }] : [];
    // An item set on more than one page is found once, on the page that is its home.
    const items = deep.flatMap(([key, [page, icon], scene]) => scene.items().filter((it) => !it.home || it.home === key).map((it) => ({
      id: `${key}/${it.id}`, label: it.label, icon: it.icon ?? icon, lead: it.lead, value: it.value, hint: it.hint ?? it.text, path: path(key, page), words: wordsFor(key, it),
      verb: "Open", run: () => open(key, it.id), page: key, item: it,
    })));
    // The switches to each theme come straight after the Theme setting itself.
    const at = items.findIndex((it) => it.id === "skins/theme") + 1;
    return [...game, ...pages, ...games, ...rest, ...items.slice(0, at), ...themes, ...items.slice(at)];
  };
}

// How far apart two words are: letters added, dropped, changed or swapped with the next (optimal string alignment).
function distance(a, b) {
  const rows = [];
  for (let i = 0; i <= a.length; i++) {
    rows.push([i]);
    for (let j = 1; j <= b.length; j++) {
      if (i === 0) { rows[0].push(j); continue; }
      let d = Math.min(rows[i - 1][j] + 1, rows[i][j - 1] + 1, rows[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d = Math.min(d, rows[i - 2][j - 2] + 1);
      rows[i].push(d);
    }
  }
  return rows[a.length][b.length];
}

const tokens = (text) => text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

// Whether `word` is a typo of one of `words`, or of the start of one: one slip in a word of four to seven letters, two
// in a longer one, none in a shorter one.
function typo(word, words) {
  const slips = word.length >= 8 ? 2 : word.length >= 4 ? 1 : 0;
  return slips > 0 && words.some((w) => Math.min(distance(word, w), distance(word, w.slice(0, word.length))) <= slips);
}

function rank(item, word) {
  const label = ` ${item.label.toLowerCase()}`;
  const rest = ` ${item.path} ${item.words}`.toLowerCase();
  if (label.startsWith(` ${word}`)) return 0;
  if (label.includes(` ${word}`)) return 1;
  if (label.includes(word)) return 2;
  if (rest.includes(` ${word}`)) return 3;
  if (rest.includes(word)) return 4;
  // A word spelt a little wrong still finds what it was meant to, after everything spelt right.
  item.tokens ??= [tokens(item.label), tokens(`${item.path} ${item.words}`)];
  if (typo(word, item.tokens[0])) return 5;
  return typo(word, item.tokens[1]) ? 6 : Infinity;
}

// Letters in order anywhere in the label, so "mvl" still finds Move left when nothing matches outright.
function spells(item, letters) {
  let i = 0;
  for (const c of item.label.toLowerCase()) if (c === letters[i]) i++;
  return i === letters.length;
}

/** What matches, best first. Without a query that is the pages and the games, to pick from. */
export function find(items, query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return items.filter((item) => item.front);
  const hits = items
    .map((item) => [words.reduce((n, w) => n + rank(item, w), 0), item])
    .filter(([n]) => n < Infinity)
    .sort((a, b) => a[0] - b[0])
    .map(([, item]) => item);
  return hits.length ? hits : items.filter((item) => spells(item, words.join("")));
}
