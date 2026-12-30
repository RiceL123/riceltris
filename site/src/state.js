import { createSignal, createStore } from "solid-js";
import { loadSettings } from "./store.js";

export const [settings, setSettings] = createStore(loadSettings());
export const [skin, setSkin] = createSignal({ style: "flat", colors: [] });
export const [playing, setPlaying] = createSignal(false);
// The settings were opened from a game, which waits behind them, still to be seen.
export const [overGame, setOverGame] = createSignal(false);
// The search was opened from a game, which waits behind it in the same way.
export const [searchOverGame, setSearchOverGame] = createSignal(false);
// Any game that can be gone back to waits behind the menu, dimmed: from Esc as from the settings and the search.
export const gameBehind = () => overGame() || searchOverGame() || !!resumable();
export const [touchOn, setTouchOn] = createSignal(matchMedia("(pointer: coarse)").matches);
export const [brush, setBrush] = createSignal(8);
// On a touch screen painting has to be turned on, as touching the board plays.
export const [painting, setPainting] = createSignal(false);
export const [touchHint, setTouchHint] = createSignal(false);
export const [capturing, setCapturing] = createSignal(null);
export const [hud, setHud] = createStore({ finish: false, replay: false, practice: false, paint: false, hold: true });
// The replay on screen, for its buttons.
export const [vod, setVod] = createStore({ paused: false, finished: false, speed: 1 });
export const [resumable, setResumable] = createSignal(null);
export const [replaysChanged, setReplaysChanged] = createSignal(0);
export const [held, setHeld] = createStore({});
export const [pads, setPads] = createSignal(false);

export function bumpReplays() {
  setReplaysChanged((n) => n + 1);
}
