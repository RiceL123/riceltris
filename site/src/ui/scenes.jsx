import { createEffect, createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { capture } from "../bindings.js";
import { drawBlock } from "../blocks.js";
import { ACTION_GLYPHS } from "../devices.js";
import { ACTION_COLORS } from "../game.js";
import { GESTURES } from "../gestures.js";
import { BOT_PARAMS, MODES, NODE_LADDER, RANDOMIZERS } from "../modes.js";
import { copyText, ownCode, readCode, replaced, undoCode, useCode } from "../share.js";
import { chordParts } from "../shortcuts.js";
import { bumpReplays, capturing, replaysChanged, settings, skin, touchOn } from "../state.js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SDF_STEPS, SHORTCUT_LABELS, SHORTCUT_ORDER, files, resetKeys } from "../store.js";
import { DemoBoard, Devices, LessonBoards, ReplayBoard, TryBoard } from "./boards.jsx";
import { lanScene } from "./lan.jsx";
import { searchScene } from "./search.jsx";
import { isScuffed, scuff } from "../scuffed.js";
import { ACCENTS, accentName, setAccent, visible } from "../accent.js";
import { THEMES, pickTheme, themeName, themeNow } from "../themes.js";
import { PAD_LABEL, ago, download, keyLabel } from "./widgets.jsx";

// A page of the menu. Its items take the place of the mode cards, its view the place of the boards in the
// frame, and the buttons under the frame work the selected item:
//   width    the frame's width
//   items()  [{ id, label, value?(), lead?(), hint, title?, prompt?(), careful?, inside?, control }]
//            `inside`, true where its controls are in the frame: Enter goes there
//            `careful` ones take more than Enter
//   start?() the item selected at first, when it isn't the first one
//   View     what the frame shows; gets the selected item as props.item
//   panel?() true while the view is a page of its own to read and use, not a picture
//   title?   its name, where it has no tile
//   Bar?     what is under the frame, in place of the selected item's control; gets it as props.item
//   leave?() what Esc does, from anywhere on it
//   long?    true for its cards as a list however few they are
//   passing? true where the item it was left on isn't the one to come back to
// A control is one of:
//   { type: "step", ...the props of a Stepper }
//   { type: "pick", labels(), current(), pick(i) }
//   { type: "swatch", colors: [[hex, name]], current(), pick(hex), try?(hex) }: those, or any from a picker
//   { type: "acts", acts() } of { label, run, quiet?, off? }: Enter does the first that isn't quiet
//   { type: "text", value(), set(v), placeholder, act? }
//   { type: "none", text }
const BOARD = 520;
const WIDE = 740;

const onOff = (get, set) => ({ type: "pick", labels: () => ["Off", "On"], current: () => (get() ? 1 : 0), pick: (i) => set(i === 1) });

function chooser(accept, multiple, then) {
  const input = document.createElement("input");
  Object.assign(input, { type: "file", accept, multiple });
  input.addEventListener("change", () => input.files.length && then([...input.files]));
  input.click();
}

const orderItem = (app) => ({
  id: "order", label: "Piece order", value: () => RANDOMIZERS[settings.randomizer], hint: "How pieces are dealt, from the next game.",
  control: { type: "pick", labels: () => RANDOMIZERS, current: () => settings.randomizer, pick: (i) => app.set("randomizer", i) },
});

// Boards take keys, so on a touch screen they play themselves.
const tryView = (app, ui) => () => <Show when={!touchOn()} fallback={<DemoBoard />}><TryBoard app={app} ui={ui} kind="zen" /></Show>;

// The input display is set on the Controls page and on the Appearance page both; Controls is its home, where the search leads.
const hudItem = (app) => ({
  id: "hud", label: "Input display", value: () => (settings.input_hud ? "On" : "Off"), hint: "The buttons you press, beside the board in solo play and replays.",
  control: onOff(() => settings.input_hud, (on) => app.set("input_hud", on)), home: "controls",
});

// A board to try, with the keys you press beside it while the display is on.
const HudBoard = (props) => <TryBoard app={props.app} ui={props.ui} kind="zen" hud />;

function handling(app, ui) {
  const step = (id, label, hint, fmt, props) => ({
    id, label, hint, value: () => fmt(settings[id]),
    control: { type: "step", label, value: () => settings[id], fmt, onChange: (v) => app.set(id, v), ...props },
  });
  const items = [
    step("das", "DAS", "How long you hold a direction before the piece slides.", (v) => `${v} ms`, { lo: 0, hi: 500, max: 5000 }),
    step("arr", "ARR", "The time per column while it slides.", (v) => (v ? `${v} ms` : "instant"), { lo: 0, hi: 100, max: 5000, words: { instant: 0, inf: 0 } }),
    step("sdf", "SDF", "How fast soft drop falls.", (v) => (v >= SDF_INSTANT ? "instant" : `${v}×`), { ladder: SDF_STEPS, min: 1, max: SDF_INSTANT, words: { instant: SDF_INSTANT, inf: SDF_INSTANT, "∞": SDF_INSTANT } }),
    orderItem(app),
  ];
  const share = sharing(app);
  const Board = tryView(app, ui);
  return {
    width: BOARD, items: () => [...items, ...share.items()],
    View: (props) => <Show when={share.items().includes(props.item)} fallback={<Board />}><share.View item={props.item} /></Show>,
  };
}

// The settings as a code to copy, a code to paste, and once one is in use, the way back.
function sharing(app) {
  const [copied, setCopied] = createSignal(null);
  const [draft, setDraft] = createSignal("");
  const [used, setUsed] = createSignal(null);
  const code = createMemo(() => ownCode(app));
  const read = createMemo(() => (draft().trim() ? readCode(app, draft()) : null));
  const own = {
    id: "share", label: "Share a code", hint: "Everything you have set, in one short code.", prompt: () => "Click to copy it",
    control: { type: "acts", acts: () => [{ label: copied() === code() ? "Copied" : "Copy code", run: async () => { const text = code(); if (await copyText(text)) setCopied(text); } }] },
  };
  const other = {
    id: "use-code", label: "Use a code", hint: "Paste a code to see what is in it, then use it.",
    control: {
      type: "text", placeholder: "RTS1-…", value: draft, set: (v) => { setDraft(v); setUsed(null); },
      act: { label: "Use it", run: () => use() },
    },
  };
  const undo = {
    id: "undo-code", label: "Undo the code", hint: "Puts your settings back as they were before it.",
    control: { type: "acts", acts: () => [{ label: "Undo the code", run: async () => { await undoCode(app); setDraft(""); setUsed(null); } }] },
  };
  // Marked as used before it is, so that a second Enter doesn't make it the settings to go back to.
  const use = async () => {
    if (!read()?.settings || used()) return;
    const taking = read();
    setUsed({ kept: [] });
    const kept = await useCode(app, taking);
    if (used()) setUsed({ kept });
  };
  const items = createMemo(() => (replaced() ? [own, other, undo] : [own, other]));
  const View = (props) => (
    <div class="credit coded">
      <Switch>
        <Match when={props.item === own}>
          <small>Your settings</small>
          <code class="code">{code()}</code>
          <p>Your name and address are not in it. A skin or sound pack of your own goes by its name.</p>
        </Match>
        <Match when={props.item === undo}>
          <small>In use</small>
          <p>You play with the settings from a code. Undo puts yours back, until the page is closed.</p>
        </Match>
        <Match when={!read()}>
          <small>A code</small>
          <p>Paste it in the field below. It takes the place of your settings, and can be undone.</p>
        </Match>
        <Match when={read().error}>
          <small>Can't be used</small>
          <p role="alert">{read().error}</p>
        </Match>
        <Match when={true}>
          <small role="status">{used() ? "In use" : "In this code"}</small>
          <p>{used() ? ["The code took the place of your settings. “Undo the code” puts them back, until the page is closed.", ...used().kept.map((k) => `Kept your ${k}.`)].join(" ") : "It takes the place of your settings, and can be undone."}</p>
          <Show when={!used()}><dl><For each={read().about}>{([k, v]) => <><dt>{k}</dt><dd>{v}</dd></>}</For></dl></Show>
        </Match>
      </Switch>
    </div>
  );
  return { items, View };
}

function controls(app, ui) {
  const keys = (a) => (settings.keys[a] ?? []).map(keyLabel);
  const pads = (a) => (settings.pad[a] ?? []).map((p) => PAD_LABEL[p] || p);
  const listening = (kind, id) => capturing()?.kind === kind && capturing()?.action === id;
  const actions = ACTION_ORDER.map((a) => ({
    id: a, label: ACTION_LABELS[a], action: a,
    lead: () => <i class="glyph" style={{ background: ACTION_COLORS[a] }}>{ACTION_GLYPHS[a]}</i>,
    value: () => keys(a).join(" ") || "—",
    hint: () => `${keys(a).join("  ") || "No key"} · ${pads(a).join("  ") || "no button"}. Up to four of each.`,
    control: {
      type: "acts",
      acts: () => [
        { label: listening("key", a) ? "Press a key…" : "Add key", on: listening("key", a), run: () => capture(app, "key", a) },
        { label: listening("pad", a) ? "Press it…" : "Add button", quiet: !listening("pad", a), run: () => capture(app, "pad", a) },
        { label: "Clear", quiet: true, run: () => app.update((s) => { s.keys[a] = []; s.pad[a] = []; }) },
      ],
    },
  }));
  const touchKinds = ["gestures", "buttons"];
  const touch = {
    id: "touch", label: "Touch", value: () => (settings.touch === "buttons" ? "Buttons" : "Gestures"),
    hint: "On a touch screen: fingers on the board, or buttons under it.",
    control: { type: "pick", labels: () => ["Gestures", "Buttons"], current: () => Math.max(0, touchKinds.indexOf(settings.touch)), pick: (i) => app.set("touch", touchKinds[i]) },
  };
  const hud = hudItem(app);
  const chords = SHORTCUT_ORDER.map((id) => ({
    id: `shortcut-${id}`, label: SHORTCUT_LABELS[id], value: () => chordParts(settings.shortcuts[id], keyLabel).join(" ") || "—",
    hint: { search: "Jump to a page or a setting, from anywhere.", settings: "Open the settings from a game, and go back to it." }[id],
    control: {
      type: "acts",
      acts: () => [
        { label: listening("chord", id) ? "Press keys…" : "Set shortcut", on: listening("chord", id), run: () => capture(app, "chord", id) },
        { label: "Clear", quiet: true, run: () => app.update((s) => { s.shortcuts[id] = ""; }) },
      ],
    },
  }));
  const reset = {
    id: "reset", label: "Reset controls", hint: "Puts every key, button and shortcut back to its default.", careful: true,
    control: { type: "acts", acts: () => [{ label: "Reset controls", run: () => app.update((s) => resetKeys(s)) }] },
  };
  // The page's settings come first, where they are seen; the keys for each move, of which there are many, after them.
  const items = touchOn() ? [touch, hud, ...chords, ...actions, reset] : [hud, touch, ...chords, ...actions, reset];
  const aim = (item) => (capturing() ? capturing().action : item?.action);
  return {
    width: WIDE, items: () => items,
    View: (props) => (
      <Switch fallback={<Devices action={aim(props.item)} />}>
        <Match when={props.item?.id === "touch"}>
          <div class="gestures">
            <For each={GESTURES}>{([glyph, how, what]) => <p><i aria-hidden="true">{glyph}</i><span>{how}</span><b>{what}</b></p>}</For>
          </div>
        </Match>
        <Match when={props.item?.id === "hud" && !touchOn()}><HudBoard app={app} ui={ui} /></Match>
      </Switch>
    ),
  };
}

function coldclear(app, ui) {
  const [params, setParams] = createSignal(JSON.parse(app.session.bot_params()));
  const weight = ([key, label, lo, hi, step, hint]) => {
    const nodes = key === "node_limit";
    const fmt = nodes ? (v) => (v <= 0 ? "1M (max)" : `${+(v / 1000).toFixed(1)}k`) : (v) => v.toFixed(step < 0.1 ? 2 : 1);
    return {
      id: key, label, value: () => fmt(params()[key]),
      hint: nodes ? "Positions it looks at for each move. More is stronger, and uses more of your processor." : key === "exploration" ? "How widely it searches." : `A ${hint}: how much it counts in choosing a move.`,
      control: {
        type: "step", label, lo, hi, step, fmt, value: () => params()[key], min: lo < 0 ? -1000 : 0, max: nodes ? 1000000 : 1000,
        words: nodes ? { max: 0, "1m (max)": 0 } : undefined, ladder: nodes ? NODE_LADDER : null,
        onChange: (v) => {
          app.session.set_bot_param(key, v);
          app.update((s) => { s.bot_params[key] = v; });
          setParams((p) => ({ ...p, [key]: v }));
        },
      },
    };
  };
  const items = [
    {
      id: "pace", label: "Pace", value: () => (settings.bot_turn_based ? "Turn-based" : "Real-time"), hint: "Turn-based: it plays one piece for each of yours.",
      control: { type: "pick", labels: () => ["Turn-based", "Real-time"], current: () => (settings.bot_turn_based ? 0 : 1), pick: (i) => app.set("bot_turn_based", i === 0) },
    },
    {
      id: "speed", label: "Speed", value: () => `${settings.bot_pps.toFixed(1)} pps`, hint: "Pieces per second, when it plays in real time.",
      control: { type: "step", label: "Speed", value: () => settings.bot_pps, lo: 0.2, hi: 10, max: 100, step: 0.1, fmt: (v) => `${v.toFixed(1)} pps`, onChange: (v) => app.set("bot_pps", v) },
    },
    {
      id: "think", label: "Think", value: () => `${settings.bot_think} ms`, hint: "A pause before each move.",
      control: { type: "step", label: "Think", value: () => settings.bot_think, lo: 0, hi: 5000, max: 60000, step: 50, fmt: (v) => `${v} ms`, onChange: (v) => app.set("bot_think", v) },
    },
    ...BOT_PARAMS.map(weight),
    {
      id: "reset", label: "Reset engine", hint: "Puts the search limit and every weight back to its default.", careful: true,
      control: {
        type: "acts",
        acts: () => [{
          label: "Reset engine",
          run: () => {
            app.session.reset_bot_params();
            app.update((s) => { s.bot_params = {}; });
            setParams(JSON.parse(app.session.bot_params()));
          },
        }],
      },
    },
  ];
  return { width: BOARD, items: () => items, View: () => <TryBoard app={app} ui={ui} kind="bot" /> };
}

function sound(app, ui) {
  const voices = JSON.parse(app.wasm.sound_voices());
  const [packs, setPacks] = createSignal([]);
  const load = () => files.keys("sounds").then(setPacks);
  load();
  const clear = () => { app.audio.unlock(); app.audio.play("line_clear", 4); };
  const use = async (name) => {
    app.set("pack", name);
    await app.audio.loadPack(name);
    clear();
  };
  const bring = () => chooser("audio/*,.ogg,.wav,.mp3", true, async (list) => {
    const out = {};
    for (const f of list) out[f.name] = await f.arrayBuffer();
    const name = prompt("Name this sound pack", "my pack") || "pack";
    await files.put("sounds", name, out);
    await use(name);
    load();
  });
  const items = [
    {
      id: "volume", label: "Volume", value: () => (settings.volume ? `${settings.volume}%` : "muted"), hint: "How loud every sound is. Alt+scroll changes it from anywhere.",
      control: {
        type: "step", label: "Volume", value: () => settings.volume, lo: 0, hi: 100, max: 100, step: 5, words: { muted: 0, mute: 0 }, fmt: (v) => (v ? `${v}%` : "muted"),
        onChange: (v) => app.volume.set(v),
      },
    },
    {
      id: "voice", label: "Voice", value: () => settings.voice, hint: "The built-in sounds, made as they play.",
      control: { type: "pick", labels: () => voices, current: () => voices.indexOf(settings.voice), pick: (i) => { app.set("voice", voices[i]); app.audio.setVoice(); clear(); } },
    },
    {
      id: "pack", label: "Sound pack", value: () => settings.pack || "Built in", hint: "Sounds of your own, in place of the built-in ones.",
      control: { type: "pick", labels: () => ["Built in", ...packs()], current: () => packs().indexOf(settings.pack) + 1, pick: (i) => use(i ? packs()[i - 1] : "") },
    },
    {
      id: "import", label: "Add a pack", hint: "Files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…",
      control: { type: "acts", acts: () => [{ label: "Choose sound files", run: bring }] },
    },
  ];
  return { width: BOARD, items: () => items, View: tryView(app, ui) };
}

function Swatch(props) {
  let canvas;
  createEffect(() => props.skin, (sk) => {
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    [[1, 0, 6], [0, 1, 6], [1, 1, 6], [2, 1, 6], [0, 0, 1], [2, 0, 4]].forEach(([x, y, k]) => drawBlock(ctx, x * 32, y * 32, 32, 32, k, sk));
  });
  return <canvas class="swatch" width="96" height="64" ref={canvas} />;
}

function skins(app, ui) {
  const [choices, setChoices] = createSignal([]);
  const load = () => app.skinChoices().then(async (list) => {
    const loaded = await Promise.all(list.map((c) => c.load().catch(() => null)));
    setChoices(list.map((c, i) => ({ ...c, skin: loaded[i] })).filter((c) => c.skin));
  });
  load();
  const used = (c) => settings.skin === c.id;
  const use = async (id) => {
    app.set("skin", id);
    await app.loadSkin();
    ui.sweep();
  };
  const bring = () => chooser("image/*", false, async ([f]) => {
    await files.put("skins", f.name, await f.arrayBuffer());
    await use(`file:${f.name}`);
    await load();
    ui.pick(`file:${f.name}`);
  });
  const add = { label: "Add your own", quiet: true, run: bring };
  // The page's settings come first, where they are seen; the skins, of which there are many, after them.
  const looks = [
    {
      id: "theme", label: "Theme", value: () => themeName(themeNow()), hint: "How the menu is drawn, in your accent.",
      control: { type: "pick", labels: () => THEMES.map(([, name]) => name), current: () => THEMES.findIndex(([id]) => id === themeNow()), pick: (i) => pickTheme(app, THEMES[i][0]) },
    },
    {
      id: "accent", label: "Accent", lead: () => <i class="chip" style={{ background: settings.accent }} />, value: () => accentName(settings.accent),
      hint: "The colour of what is selected, everywhere.",
      control: { type: "swatch", colors: ACCENTS, current: () => settings.accent, pick: (hex) => app.set("accent", visible(hex)), try: setAccent },
    },
    { id: "scuffed", label: "Scuffed", value: () => (isScuffed() ? "On" : "Off"), hint: "A bad upload: crunchy sound, a blocky picture, explosions and far more shake.", control: onOff(isScuffed, (on) => scuff(app, on)) },
    { id: "shake", label: "Board shake", value: () => (settings.shake ? "On" : "Off"), hint: "On clears, spins and incoming garbage.", control: onOff(() => settings.shake, (on) => app.set("shake", on)) },
    { id: "parallax", label: "Menu parallax", value: () => (settings.parallax ? "On" : "Off"), hint: "The menu turns toward what is selected, in depth.", control: onOff(() => settings.parallax, (on) => app.set("parallax", on)) },
    { id: "versus_intro", label: "Versus intro", value: () => (settings.versus_intro ? "On" : "Off"), hint: "Before a versus round, the count shows who plays whom, and how Cold Clear is tuned.", control: onOff(() => settings.versus_intro, (on) => app.set("versus_intro", on)) },
    { id: "effects", label: "Clear effects", value: () => (settings.effects ? "On" : "Off"), hint: "Pixel bursts on clears and spins.", control: onOff(() => settings.effects, (on) => app.set("effects", on)) },
    hudItem(app),
  ];
  const importer = [
    { id: "import", label: "Add a skin", hint: "An image strip: Jstris (9:1) or TETR.IO legacy (372×30).", control: { type: "acts", acts: () => [{ label: "Choose an image", run: bring }] } },
  ];
  const items = createMemo(() => (choices().length ? [
    ...looks,
    ...choices().map((c) => ({
      id: c.id, label: c.name, skin: c.skin,
      lead: () => <Swatch skin={c.skin} />,
      value: () => (used(c) ? "In use" : ""),
      hint: () => (used(c) ? "On every board now." : "Shown on the board. Select it to use it everywhere."),
      prompt: () => (used(c) ? "" : "Click the board to use it"),
      control: { type: "acts", acts: () => [used(c) ? { label: "In use", off: true } : { label: "Select skin", icon: "skins", run: () => use(c.id) }, add] },
    })),
    ...importer,
  ] : []));
  const View = (props) => (
    <Show when={props.item?.id === "hud" && !touchOn()} fallback={<DemoBoard skin={props.item?.skin} />}><HudBoard app={app} ui={ui} /></Show>
  );
  return { width: BOARD, items, sweeps: true, start: () => "theme", View };
}

// What each saved round came to. A round never changes, so it is only worked out once.
const totals = new Map();
const SLICE_MS = 8;

const span = (ms) => {
  const tenths = Math.round(ms / 100);
  return `${Math.floor(tenths / 600)}:${(tenths % 600 / 10).toFixed(1).padStart(4, "0")}`;
};

function outcome(info) {
  const said = info.result.split(" · ")[0];
  return /^\d+:/.test(said) ? "cleared" : said;
}

function replays(app) {
  const [entries, setEntries] = createSignal(null);
  const [known, setKnown] = createSignal(0);
  createEffect(replaysChanged, () => { app.replayEntries().then(setEntries); });
  createEffect(entries, (list) => {
    let timer;
    const left = (list ?? []).filter((e) => !totals.has(e.key));
    const some = () => {
      const until = performance.now() + SLICE_MS;
      while (left.length && performance.now() < until) {
        const { key, text } = left.shift();
        totals.set(key, app.replayTotals(text));
      }
      setKnown(totals.size);
      if (left.length) timer = setTimeout(some);
    };
    if (left.length) timer = setTimeout(some);
    return () => clearTimeout(timer);
  });
  const rates = (key, info) => {
    known();
    const t = totals.get(key);
    const ms = t?.time_ms ?? info.duration_ms;
    return [
      { text: span(ms), name: "time", as: "clock", css: { "--exact": ms / 1000 } },
      { text: t ? t.apm.toFixed(1) : "–", name: "APM", as: "whole", css: t && { "--exact": t.apm } },
      { text: t ? t.pps.toFixed(2) : "–", name: "PPS" },
    ];
  };
  const mode = (name) => MODES.find((m) => name.startsWith(m.name));
  const open = {
    id: "open", label: "Open a file", icon: "replays",
    hint: () => (entries()?.length ? "Your latest 100 rounds. Add others from a file." : "Nothing saved yet. Finish a round, or open a file."),
    control: {
      type: "acts",
      acts: () => [{
        label: "Choose a replay",
        run: () => chooser(".rrp,text/plain", true, async (list) => {
          for (const f of list) await files.put("replays", `${Math.floor(Date.now() / 1000)}-${f.name.replace(/\.rrp$/, "")}`, await f.text());
          bumpReplays();
        }),
      }],
    },
  };
  const items = createMemo(() => (entries() ? [
    ...entries().map(({ key, text, info }) => ({
      id: key, label: mode(info.mode)?.short ?? mode(info.mode)?.name ?? info.mode, icon: mode(info.mode)?.icon ?? "replays", value: () => outcome(info), stats: () => rates(key, info), text,
      hint: `${info.result || "No result"} · ${ago(info.date)}`,
      prompt: () => "Click the board to watch",
      control: {
        type: "acts",
        acts: () => [
          { label: "Watch", icon: "replays", run: () => app.watch(text, key) },
          { label: "Save", quiet: true, run: () => download(`${key}.rrp`, text) },
          { label: "Delete", quiet: true, run: async () => { await files.delete("replays", key); bumpReplays(); } },
        ],
      },
    })),
    open,
  ] : []));
  return {
    width: BOARD, items, sweeps: true,
    View: (props) => <Show when={props.item?.text} fallback={<DemoBoard />}><ReplayBoard app={app} text={props.item?.text} /></Show>,
  };
}

function scoring(app) {
  const sc = JSON.parse(app.wasm.scoring());
  const top = Math.max(...sc.combo, 1);
  const tint = (name) => (name.startsWith("T-Spin") ? 6 : name === "Quad" ? 1 : name.startsWith("Other") ? 5 : name === "All clear" ? 4 : 0);
  const chip = (name) => () => <i class="chip" style={{ background: tint(name) ? skin().colors[tint(name)] : "#8a8d94" }} />;
  const clear = (name, sent, hint, worth = sent) => ({
    id: name, label: name, sent, hint, lead: chip(name), value: () => (worth ? `+${worth}` : "0"),
    control: { type: "none", text: "Attacks cancel the garbage waiting on your own board first. Whatever is left is sent." },
  });
  const lines = (n) => (n === 1 ? "1 line" : `${n} lines`);
  const items = [
    ...sc.rows.map(([name, n]) => clear(name, n, n ? `Sends ${lines(n)} to your opponent.` : "Sends nothing on its own, but keeps a combo going.")),
    clear("Back-to-back", sc.b2b + (sc.rows.find(([n]) => n === "Quad")?.[1] ?? 0), `Quads or spins in a row each send ${sc.b2b} more. This is the second of two quads.`, sc.b2b),
    clear("All clear", sc.all_clear + (sc.rows.find(([n]) => n === "Double")?.[1] ?? 0), `Emptying the board sends ${sc.all_clear} more. Here a double does it.`, sc.all_clear),
    {
      ...clear("Combo", top, "Pieces in a row that each clear a line send more and more."), id: "combo", lead: chip("Combo"), value: () => `to +${top}`,
      control: { type: "none", text: "Count the pieces in a row that each cleared at least one line." },
    },
  ];
  return {
    width: WIDE, items: () => items, sweeps: true,
    View: (props) => (
      <Show when={props.item?.id === "combo"} fallback={<LessonBoards name={props.item?.id} sent={props.item?.sent} />}>
        <div class="combo">
          <For each={sc.combo}>
            {(v, i) => (
              <div class={{ hot: v >= top }}>
                <em>{v ? `+${v}` : "0"}</em>
                <b style={{ height: `${(v / top) * 78}%` }} />
                <span>{i() === sc.combo.length - 1 ? `${i()}+` : String(i())}</span>
              </div>
            )}
          </For>
        </div>
      </Show>
    ),
  };
}

function about(app) {
  const a = JSON.parse(app.wasm.about_info());
  const visit = (label, url, quiet) => ({ label, quiet, run: () => window.open(url, "_blank", "noopener") });
  const credit = (c, kicker) => ({
    id: c.name, label: c.name, kicker, text: c.role, facts: [["By", c.author], ...(c.version ? [["Version", c.version]] : []), ["Licence", c.license]],
    prompt: () => "Click to open its website",
    control: { type: "acts", acts: () => [visit("Open website", c.url)] },
  });
  const items = [
    {
      id: "riceltris", label: a.name, kicker: `Version ${a.version}`,
      text: "A falling-block puzzle game for the browser, the desktop and the terminal. Rules, replays and netcode live in one Rust core; the browser runs it as WebAssembly, with no server behind it.",
      facts: [["Created by", a.author], ["Written in", (a.languages || []).join(", ")], ["Licence", a.license]],
      prompt: () => "Click to see the source",
      control: { type: "acts", acts: () => [visit("Source code", a.repository), visit("Desktop app", `${a.repository}/releases/latest`, true)] },
    },
    credit(a.bot, "The opponent"),
    ...a.libraries.map((l) => credit(l, "Built with")),
    // The rest of the project, which this version does not use: the desktop and terminal apps'.
    ...(a.others ?? []).map((l) => credit(l, l.kicker)),
  ];
  return {
    width: BOARD, items: () => items, sweeps: true, plain: true,
    View: (props) => (
      <>
        <div class="dimmed"><DemoBoard /></div>
        <div class="credit">
          <small>{props.item?.kicker}</small>
          <b>{props.item?.label}</b>
          <p>{props.item?.text}</p>
          <dl><For each={props.item?.facts}>{([k, v]) => <><dt>{k}</dt><dd>{v}</dd></>}</For></dl>
        </div>
      </>
    ),
  };
}

const SCENES = { handling, controls, coldclear, sound, skins, replays, scoring, about, lan: lanScene, search: (app, ui) => searchScene(app, ui, (key) => SCENES[key](app, ui)) };

export function buildScene(key, app, ui) {
  return { key, ...SCENES[key](app, ui) };
}
