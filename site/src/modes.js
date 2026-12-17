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
// The tiles of the menu: name, icon, page, and what it is for.
export const MENU_PAGES = [
  ["Handling", "settings", "handling", "How pieces move when you hold a direction."],
  ["Controls", "controls", "controls", "Keyboard and controller bindings."],
  ["Skins", "skins", "skins", "Block style for every board."],
  ["Sound", "sound", "sound", "Sound pack, voice and volume."],
  ["Replays", "replays", "replays", "Watch, export or delete your recent rounds."],
  ["Scoring", "scoring", "scoring", "How lines turn into attack."],
  ["Cold Clear", "bot", "coldclear", "How the versus bot plays."],
  ["About", "about", "about", "Who made it, and what it is made with."],
];
export const SETTING_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "coldclear"], ["Sound", "sound"], ["Skin", "skins"]];
export const DRAWER_TABS = [["Handling", "handling"], ["Controls", "controls"], ["Sound", "sound"], ["Skin", "skins"]];

// What the weights of Cold Clear's search are called, and how far they go: key, name, low, high, step, what it is.
export const NODE_LADDER = [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 300000, 500000, 1000000];
export const BOT_PARAMS = [
  ["node_limit", "Search limit", 0, 1000000, 1000, "nodes per move"],
  ["exploration", "Exploration", 0, 5, 0.05, "search breadth"],
  ["holes", "Holes", -20, 20, 0.1, "penalty"],
  ["height", "Height", -20, 20, 0.1, "penalty"],
  ["well_depth", "Well depth", -20, 20, 0.1, "reward"],
  ["quad", "Quad", -20, 20, 0.1, "reward"],
  ["tspin_double", "T-spin double", -20, 20, 0.1, "reward"],
  ["combo", "Combo", -20, 20, 0.1, "reward"],
  ["back_to_back", "Back-to-back", -20, 20, 0.1, "reward"],
  ["all_clear", "All clear", -50, 50, 0.5, "reward"],
];
