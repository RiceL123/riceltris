import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SHORTCUT_LABELS, SHORTCUT_ORDER } from "./store.js";
import { MODES, RANDOMIZERS, SETTING_TABS, TABS } from "./modes.js";
import { resumable, settings } from "./state.js";
import { BOT_PARAMS } from "./ui/panes.jsx";
import { keyLabel } from "./ui/widgets.jsx";
import { chordParts } from "./shortcuts.js";

const onOff = (v) => (v ? "On" : "Off");

// Everything the search can jump to. `spot` names the data-find element to scroll to and focus.
export function searchItems(app) {
  const s = settings;
  const tabLabel = Object.fromEntries(SETTING_TABS.map(([label, tab]) => [tab, label]));
  const page = (id, label, words = "") => ({ label, path: "Page", words, run: () => app.jump(id) });
  const setting = (tab, spot, label, words, value = "") => ({
    label, path: `Settings › ${tabLabel[tab]}`, words, value, run: () => app.jump("settings", { tab }, spot),
  });
  const keys = (list) => list.map(keyLabel).join("  ");
  const items = [
    ...TABS.map(([id, , label]) => page(id, label, { "": "home menu main", lan: "multiplayer friend room online host join", replays: "watch history", scoring: "attack table damage", about: "credits license version" }[id])),
    ...SETTING_TABS.map(([label, tab]) => ({ label, path: "Settings", words: "settings tab", run: () => app.jump("settings", { tab }) })),
    ...MODES.map((m, i) => ({ label: m.name, path: "Start a game", words: `play mode ${m.key}`, run: () => { app.closeDrawer(); app.start(i); } })),
    setting("handling", "das", "DAS", "delayed auto shift delay before auto-shift", `${s.das} ms`),
    setting("handling", "arr", "ARR", "auto repeat rate speed", s.arr ? `${s.arr} ms` : "instant"),
    setting("handling", "sdf", "SDF", "soft drop factor speed", s.sdf >= SDF_INSTANT ? "instant" : `${s.sdf}×`),
    setting("handling", "order", "Piece order", "7-bag 14-bag random randomizer", RANDOMIZERS[s.randomizer]),
    setting("controls", "touch", "Touch controls", "gestures swipe drag tap flick on-screen buttons mobile phone", s.touch === "buttons" ? "Buttons" : "Gestures"),
    setting("controls", "hud", "Input display", "show pressed keys buttons overlay hud", onOff(s.input_hud)),
    ...SHORTCUT_ORDER.map((id) => setting("controls", `shortcut-${id}`, `${SHORTCUT_LABELS[id]} shortcut`, "key binding hotkey", chordParts(s.shortcuts[id], keyLabel).join(" "))),
    ...ACTION_ORDER.map((a) => setting("controls", `bind-${a}`, ACTION_LABELS[a], "key binding keyboard controller button rebind", keys(s.keys[a] ?? []))),
    setting("controls", "reset", "Reset controls", "default bindings keys"),
    setting("coldclear", "pace", "Pace", "bot turn-based real-time", s.bot_turn_based ? "Turn-based" : "Real-time"),
    setting("coldclear", "speed", "Bot speed", "pps pieces per second", `${s.bot_pps.toFixed(1)} pps`),
    setting("coldclear", "think", "Think", "bot pause delay before move", `${s.bot_think} ms`),
    ...BOT_PARAMS.map(([key, label, , , , hint]) => setting("coldclear", `bot-${key}`, label, `bot engine weight ${hint}`)),
    setting("sound", "volume", "Volume", "audio mute loud quiet", s.volume ? `${s.volume}%` : "muted"),
    setting("sound", "voice", "Voice", "audio synth sounds", s.voice),
    setting("sound", "pack", "Sound pack", "audio import files tetr.io", s.pack || "None"),
    setting("skins", "shake", "Board shake", "screen effects motion", onOff(s.shake)),
    setting("skins", "effects", "Clear effects", "particles pixel bursts", onOff(s.effects)),
    setting("skins", "skin", "Block skin", "theme colors colours import image tetr.io jstris", s.skin.replace(/^file:/, "")),
    { label: "Player name", path: "Play", words: "nickname username", value: s.name, run: () => app.jump("", {}, "name") },
  ];
  if (resumable() && !app.playing) items.unshift({ label: "Resume", path: "Game in progress", words: "continue back", value: "", run: () => app.resume() });
  return items;
}

function rank(item, word) {
  const label = ` ${item.label.toLowerCase()}`;
  const rest = ` ${item.path} ${item.words}`.toLowerCase();
  if (label.startsWith(` ${word}`)) return 0;
  if (label.includes(` ${word}`)) return 1;
  if (label.includes(word)) return 2;
  if (rest.includes(` ${word}`)) return 3;
  return rest.includes(word) ? 4 : Infinity;
}

// Letters in order anywhere in the label, so "mvl" still finds Move left when nothing matches outright.
function spells(item, letters) {
  let i = 0;
  for (const c of item.label.toLowerCase()) if (c === letters[i]) i++;
  return i === letters.length;
}

export function find(items, query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return items;
  const hits = items
    .map((item) => [words.reduce((n, w) => n + rank(item, w), 0), item])
    .filter(([n]) => n < Infinity)
    .sort((a, b) => a[0] - b[0])
    .map(([, item]) => item);
  return hits.length ? hits : items.filter((item) => spells(item, words.join("")));
}
