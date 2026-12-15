export const MODES = [
  { name: "40L Sprint", short: "Sprint", sub: "Clear 40 lines as fast as you can.", mode: 1, goal: 40, tint: 1, art: "sprint", icon: "sprint", key: "sprint" },
  { name: "Blitz", sub: "Two minutes. Score as much as you can; it speeds up every 10 lines.", mode: 4, goal: 120, tint: 3, art: "blitz", icon: "blitz", key: "blitz" },
  { name: "Cheese 100", short: "Cheese", sub: "A hundred rows of garbage to dig through.", mode: 2, goal: 100, tint: 2, art: "cheese", icon: "cheese", key: "cheese100" },
  { name: "Zen", sub: "No goal, no clock pressure. Just stack.", mode: 0, goal: 0, tint: 6, art: "zen", icon: "zen", key: "zen" },
  { name: "Versus", sub: "Battle Cold Clear 2 head to head: garbage, spins, combos and all.", mode: 3, goal: 0, tint: 7, art: "versus", icon: "versus", key: "versus" },
];
export const URL_MODES = MODES.map((m) => m.key);
export const RANDOMIZERS = ["7-bag", "14-bag", "Random"];
export const TABS = [["", "play", "Play"], ["lan", "lan", "LAN"], ["replays", "replays", "Replays"], ["scoring", "scoring", "Scoring"], ["settings", "settings", "Settings"], ["about", "about", "About"]];
export const SETTING_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "coldclear"], ["Sound", "sound"], ["Skin", "skins"]];
export const DRAWER_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Sound", "sound"], ["Skin", "skins"]];
