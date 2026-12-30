import { createSignal, deep, snapshot } from "solid-js";
import { settings } from "./state.js";
import { files } from "./store.js";
import { pickTheme } from "./themes.js";

// Settings as one short code to share, made and read by the core (riceltris-net's settings_code.rs), so that a code from
// the website works in the desktop app and the other way round.

/** The code of the settings as they are, followed as they change. */
export const ownCode = (app) => app.wasm.settings_code(JSON.stringify(deep(settings)));

/** What a code holds: { settings, skipped, about }, or { error }. */
export const readCode = (app, text) => JSON.parse(app.wasm.read_settings_code(text));

// The settings the last code took the place of, to put back.
const [replaced, setReplaced] = createSignal(null);
export { replaced };

const NAMES = { theme: "theme", skin: "skin", voice: "voice", pack: "sound pack", randomizer: "piece order", touch: "touch controls" };

/** Plays with the settings `read` from a code. Resolves to the ones that could not be had here, which stay as they were. */
export async function useCode(app, read) {
  const next = { ...read.settings };
  const kept = read.skipped.map((k) => `${NAMES[k] ?? k}, as this version doesn't know the one in the code`);
  const [skins, packs] = await Promise.all([files.keys("skins"), files.keys("sounds")]);
  if (next.skin?.startsWith("file:") && !skins.includes(next.skin.slice(5))) {
    kept.push(`skin, as “${next.skin.slice(5)}” isn't added here`);
    delete next.skin;
  }
  if (next.pack && !packs.includes(next.pack)) {
    kept.push(`sounds, as the pack “${next.pack}” isn't added here`);
    delete next.pack;
  }
  const now = snapshot(settings);
  setReplaced(structuredClone(Object.fromEntries(Object.keys(next).map((k) => [k, now[k]]))));
  await put(app, next);
  return kept;
}

/** Puts back what the last code replaced. */
export async function undoCode(app) {
  const before = replaced();
  setReplaced(null);
  await put(app, before);
}

async function put(app, next) {
  app.update((s) => { Object.assign(s, structuredClone(next)); });
  if (next.theme) pickTheme(app, next.theme);
  app.session.reset_bot_params();
  for (const [k, v] of Object.entries(settings.bot_params)) app.session.set_bot_param(k, v);
  await app.loadSkin();
  await app.audio.loadPack(settings.pack);
  app.audio.setVoice();
  app.audio.setVolume(settings.volume);
}

/** Copies `text`, and resolves to whether it could. Without HTTPS a browser has only the old way to. */
export async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const field = Object.assign(document.createElement("textarea"), { value: text });
    const had = document.activeElement;
    document.body.append(field);
    field.select();
    const done = document.execCommand("copy");
    field.remove();
    had?.focus({ preventScroll: true });
    return done;
  }
}
