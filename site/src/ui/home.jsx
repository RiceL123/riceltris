import { createEffect, createMemo, createSignal, For, Match, onSettled, Show, Switch, untrack } from "solid-js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, files } from "../store.js";
import { drawBlock } from "../blocks.js";
import { Attract, Showcase, modeRecords } from "../console.js";
import { LiveBoard } from "../live.js";
import { MENU_PAGES as TILES, MODES, SETTING_TABS } from "../modes.js";
import { go, patchSoon, route } from "../router.js";
import { settings, resumable, skin, replaysChanged, touchOn } from "../state.js";
import { Rates } from "./rates.jsx";
import { MenuMotion } from "./motion.js";
import { followTilt } from "./tilt.js";
import { MenuFocus } from "./focus.js";
import { flipTheme, pickTheme, themeDrawn, themeIcon, themeName } from "../themes.js";
import { buildScene } from "./scenes.jsx";
import { Control } from "./under.jsx";
import { Icon, Seg, ago, keyLabel } from "./widgets.jsx";

const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const wide = () => innerWidth >= 900 && innerWidth / innerHeight >= 1.15;
const scale = () => Math.min(innerWidth / 1600, innerHeight / 900);

const PLUSES = [[3, 4], [60, 7], [93, 46], [28, 93], [78, 95], [36, 15]];
const WIDE = 740;
const NARROW = 380;

const SKIN_CYCLE_MS = 1500;
// The cards of a page fill the height of the five modes: up to five at their size, more as a list that scrolls.
const BIG = 5;
// The column of cards bends around the frame: how far in its middle and its ends stand.
const BEND = [38, 40];
// How quickly the column comes to the card that was selected.
const GLIDE_S = 0.08;
// How long the menu is marked data-intro as it comes: a theme's intro has to be over by then.
const INTRO_MS = 2600;

const PAGE_SCENES = ["replays", "scoring", "about", "lan", "search"];

/** Which page of the menu is open, or "" for the menu itself. */
export function sceneKey() {
  const { page, query } = route();
  if (page === "settings") return SETTING_TABS.some((t) => t[1] === query.tab) ? query.tab : SETTING_TABS[0][1];
  return PAGE_SCENES.includes(page) ? page : "";
}

// The item each page was left on.
const picks = {};

const read = (v) => (typeof v === "function" ? v() : v);

async function latestReplay(app) {
  const keys = (await files.keys("replays")).sort().reverse();
  for (const key of keys) {
    const text = await files.get("replays", key);
    const info = JSON.parse(app.wasm.replay_summary(text));
    if (!info.error) return { key, text, info, count: keys.length };
  }
  return null;
}

const clock = (ms) => {
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};

export function Home(props) {
  const app = props.app;
  const a = JSON.parse(app.wasm.about_info());
  const scoring = JSON.parse(app.wasm.scoring());
  const [selected, setSelected] = createSignal(() => {
    const k = MODES.findIndex((m) => m.key === route().query.select);
    return k >= 0 ? k : settings.mode;
  });
  const mode = () => MODES[selected()];
  const versus = createMemo(() => mode().key === "versus");
  const [trying, setTrying] = createSignal(false);
  const [stats, setStats] = createSignal(null);
  // Only another page builds anew, not a change of what else is in the address.
  const page = createMemo(sceneKey);
  const [picked, setPicked] = createSignal(() => picks[page()] ?? null);
  const [play, setPlay] = createSignal(null);
  const ui = { trying, setTrying, stats, setStats, setPlay: (fn) => setPlay(() => fn), sweep: () => sweep(), pick: (id) => pick(id), toList: () => focus?.toList(), toBar: () => focus?.go(under.querySelector("button")),
    open: (key, id) => open(key, id),
    // The selection back on the first item, and on to the next, with the focus left where it is.
    first: () => setPicked(null),
    step: (d) => { const n = items().length; if (n) pick(items()[(items().indexOf(item()) + d + n) % n].id); },
  };
  const scene = createMemo(() => {
    const key = page();
    return key ? untrack(() => buildScene(key, app, ui)) : null;
  });
  const items = createMemo(() => scene()?.items() ?? []);
  const item = createMemo(() => {
    const list = items();
    const id = picked() ?? scene()?.start?.();
    return list.find((i) => i.id === id) ?? list[0] ?? null;
  });
  const pick = (id) => {
    if (id === item()?.id) return;
    if (!scene().passing) picks[sceneKey()] = id;
    setPicked(id);
    if (scene().sweeps) sweep();
    else tick();
  };
  const [records, setRecords] = createSignal({});
  const [hinting, setViewing] = createSignal(null);
  const viewing = () => (scene() ? null : hinting());
  const [latest, setLatest] = createSignal(undefined);
  const [skinList, setSkinList] = createSignal([]);
  const [shownSkin, setShownSkin] = createSignal(0);
  const [fitted, setFitted] = createSignal(wide());
  const [zoom, setZoom] = createSignal(scale());

  let root, stage, frame, far, captions, ring, fx, left, right, pboard, column, under;
  let motion = null;
  let focus = null;
  let raf = 0;
  let follow = null;
  const wake = () => { if (follow) raf ||= requestAnimationFrame(follow); };
  const tiles = [];

  let swept = 0;
  const sweep = () => {
    if (reduced() || performance.now() - swept < 80) return;
    swept = performance.now();
    motion?.sweep();
    wake();
    tick();
  };
  const tick = () => {
    app.audio.unlock();
    app.audio.play("menu");
  };
  const select = (i) => {
    if (i === selected()) return;
    setSelected(i);
    patchSoon({ select: MODES[i].key });
    sweep();
  };

  // The two boards of a match, the one of a solo mode, or neither behind a page that has a view of its own.
  const duel = createMemo(() => (scene() ? !!scene().duel?.() : versus()));
  const boards = createMemo(() => duel() || !scene());
  let demos = [];
  createEffect(() => [boards(), duel(), scene() ? "" : mode().art, skin()], ([shown, two, art, sk]) => {
    demos = shown ? [new Attract(left, sk, art === "cheese" ? 7 : 0)] : [];
    if (two) demos.push(new Attract(right, sk, 0));
    return () => demos.forEach((d) => d.stop());
  });
  createEffect(() => [viewing() !== null, boards(), duel(), selected(), skin()], ([hidden]) => demos.forEach((d) => { d.paused = hidden; }));
  const width = createMemo(() => (scene() ? scene().width : versus() || viewing() !== null ? WIDE : NARROW));
  createEffect(() => [fitted(), zoom(), width()], ([fit, z, w]) => {
    motion?.layout(fit, z, w);
    wake();
  });

  // The menu comes in: as it opens (back from a game too) and on Esc there, but not back from a page, where it was all
  // along. Marked data-intro for a while, which starts the animations of a theme over.
  let introTimer = 0;
  const intro = (again = true) => {
    clearTimeout(introTimer);
    if (again) {
      delete root.dataset.intro;
      void root.offsetWidth;
      root.dataset.intro = "";
    }
    introTimer = setTimeout(() => delete root.dataset.intro, INTRO_MS);
  };

  // Which page is open decides what there is to aim at.
  let shownScene;
  createEffect(scene, (sc) => {
    if (shownScene !== undefined) {
      focus?.release();
      sweep();
    }
    shownScene = sc;
  });
  const long = () => !!scene()?.long || items().length > BIG;
  // Each card steps out of the column's bend by where it is in it, so the list turns like a wheel as it scrolls.
  const bend = () => {
    if (!scene()) return;
    const h = column.clientHeight;
    for (const el of column.children) {
      const t = ((el.offsetTop + el.offsetHeight / 2 - column.scrollTop) / h) * 2 - 1;
      el.style.translate = fitted() ? `${(BEND[0] + BEND[1] * Math.min(1.4, t * t)).toFixed(1)}px 0` : "";
    }
    column.classList.toggle("above", column.scrollTop > 2);
    column.classList.toggle("below", column.scrollTop + h < column.scrollHeight - 2);
  };
  // A list longer than its room shows one card cut through its middle at the bottom, so it reads as going on: the
  // room is cut down to whole rows and half of the next, by the rows' own height and spacing in the theme drawn.
  const fitRows = () => {
    const [a, b] = column.children;
    const tall = parseFloat(getComputedStyle(column).getPropertyValue("--room"));
    if (!fitted() || !long() || !b || !tall) {
      column.style.removeProperty("--rows");
      return;
    }
    const pitch = b.offsetTop - a.offsetTop;
    const rows = Math.floor((tall - a.offsetHeight / 2) / pitch);
    column.style.setProperty("--rows", `${rows * pitch + a.offsetHeight / 2}px`);
  };
  const selectedCard = () => column.querySelector(".card.on");
  // Where the list is on its way to. The browser's own smooth scroll starts over with each card, and falls behind
  // a key that is held.
  let glide = null;
  const bring = (smooth) => {
    const el = fitted() && scene() && selectedCard();
    if (!el) return;
    // In whole rows, so the card at the bottom stays cut through its middle (fitRows), until the list's end.
    const [a, b] = column.children;
    const pitch = b ? b.offsetTop - a.offsetTop : 1;
    const centred = el.offsetTop + el.offsetHeight / 2 - column.clientHeight / 2;
    const to = Math.max(0, Math.min(column.scrollHeight - column.clientHeight, Math.round(centred / pitch) * pitch));
    glide = smooth && !reduced() ? { to, at: column.scrollTop } : null;
    if (!glide) column.scrollTop = to;
  };
  const slide = (dt) => {
    glide.at += (glide.to - glide.at) * (1 - Math.exp(-dt / GLIDE_S));
    if (Math.abs(glide.to - glide.at) < 0.5) glide.at = glide.to;
    column.scrollTop = glide.at;
    if (glide.at === glide.to) glide = null;
  };
  let shownItems = null;
  createEffect(() => [items(), item()?.id, fitted()], ([list]) => {
    fitRows();
    bring(list === shownItems);
    shownItems = list;
    bend();
    motion?.aim();
    wake();
  });

  // What Enter does on the selected card: one of its acts, which the bar marks, or what `work` does with the rest.
  const enterAct = (it = item()) => {
    if (it?.control.type !== "acts" || it.careful || read(it.inside)) return null;
    const act = it.control.acts().find((a) => !a.quiet);
    return act && !act.off ? act : null;
  };
  // A second click on the selected card, or Enter. The arrows already change a value, so there the keys go on to
  // the centre if there is anything in it to use.
  const work = (byKey = false) => {
    const it = item();
    const type = it?.control.type;
    if (type === "acts") {
      if (read(it.inside)) focus.enter();
      else enterAct(it)?.run();
    } else if (byKey && type !== "text" && focus.enter()) return;
    else if (type === "pick") it.control.pick((it.control.current() + 1) % it.control.labels().length);
    else if (type === "step" || type === "text") under.querySelector("input[type=text]")?.focus();
  };
  const adjust = (d) => {
    const c = item()?.control;
    if (c?.type === "pick") {
      const i = Math.max(0, Math.min(c.labels().length - 1, c.current() + d));
      if (i !== c.current()) c.pick(i);
    } else if (c?.type === "step") under.querySelector(`.stepper > button:${d < 0 ? "first" : "last"}-child`).click();
    else return false;
    return true;
  };
  // The notice is swapped for another when there is a game to resume, which can take the target with it.
  createEffect(resumable, () => wake());
  // The parallax switched on or off: the menu is aimed again, turning or settling level.
  createEffect(() => settings.parallax, () => { motion?.aim(); wake(); });

  let shownView;
  createEffect(viewing, (v) => {
    if (shownView !== undefined && v !== shownView) sweep();
    shownView = v;
  });

  let latestFor = -1;
  createEffect(() => [viewing(), replaysChanged()], ([v, version]) => {
    if (v !== 4 || latestFor === version) return;
    latestFor = version;
    latestReplay(app).catch(() => null).then((r) => latestFor === version && setLatest(r));
  });

  // A page of the menu, or the menu itself for ""; with `id`, on that item of it.
  const open = (key, id) => {
    if (id !== undefined) picks[key] = id;
    if (!key || PAGE_SCENES.includes(key)) go(key);
    else go("settings", { tab: key });
  };
  const title = () => scene().title ?? TILES.find((t) => t[2] === scene().key)?.[0] ?? "LAN Room";
  const sdfText = () => (settings.sdf >= SDF_INSTANT ? "Instant" : `${settings.sdf}×`);
  const replayPreview = () => {
    const r = latest();
    if (r === undefined) return { board: "wait", rows: [] };
    if (!r) return { board: "demo", tag: "Demo", note: ["No replays saved yet", "Finish a round and it is saved here."], rows: [] };
    return {
      board: "replay", tag: "Latest replay", text: r.text,
      rows: [["Mode", r.info.mode], ["Result", r.info.result || "—"], ["Played", r.info.date ? ago(r.info.date) : "—"],
        ["Date", r.info.date ? new Date(r.info.date * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "—"],
        ["Length", clock(r.info.duration_ms)], ["Saved", String(r.count)]],
    };
  };
  const PREVIEWS = [
    () => ({ board: "demo", tag: "Demo", rows: [["DAS", `${settings.das} ms`], ["ARR", `${settings.arr} ms`], ["Soft drop", sdfText()]] }),
    () => ({ board: "demo", tag: "Demo", rows: ACTION_ORDER.map((x) => [ACTION_LABELS[x], (settings.keys[x] || []).map(keyLabel).join("  ") || "—"]) }),
    () => ({ board: "skins", tag: skinList()[shownSkin()]?.name ?? settings.skin, list: "skins" }),
    () => ({ board: "demo", tag: "Demo", rows: [["Volume", `${settings.volume}%`], ["Voice", settings.voice], ["Pack", settings.pack || "Built in"]] }),
    replayPreview,
    () => ({
      board: "demo", tag: "Demo", dense: true,
      rows: [...scoring.rows.map(([k, v]) => [k, String(v)]), ["Back-to-back", `+${scoring.b2b}`], ["All clear", `+${scoring.all_clear}`], ["Combo", `up to +${Math.max(...scoring.combo)}`]],
    }),
    () => ({ board: "demo", tag: "Cold Clear", cc: true, rows: [["Pace", settings.bot_turn_based ? "Turn-based" : "Real-time"], ["Speed", `${settings.bot_pps.toFixed(1)} pps`], ["Think", `${settings.bot_think} ms`]] }),
    () => ({ sub: `${a.name} v${a.version}`, board: null, list: "about" }),
  ];
  const preview = createMemo(() => (viewing() === null ? null : { sub: TILES[viewing()][3], ...PREVIEWS[viewing()]() }));
  const boardKind = createMemo(() => preview()?.board ?? null);
  const replayText = createMemo(() => preview()?.text ?? null);

  let showcase = null;
  let skinSet = null;
  const loadSkins = () => (skinSet ??= app.skinChoices().then(async (choices) => {
    const loaded = await Promise.all(choices.map((c) => c.load().catch(() => null)));
    return choices.map((c, i) => ({ id: c.id, name: c.name, skin: loaded[i] })).filter((c) => c.skin);
  }));
  createEffect(() => [boardKind(), replayText(), skin()], ([kind, text, sk]) => {
    if (!kind || kind === "wait") return;
    if (kind === "replay") {
      const lb = new LiveBoard(app, pboard, "replay", { text, queue: "right" });
      return () => lb.stop();
    }
    const demo = (showcase ??= new Showcase(pboard, sk));
    demo.skin = sk;
    demo.paused = false;
    demo.draw();
    if (kind !== "skins") return () => { demo.paused = true; };
    let live = true;
    let timer = 0;
    loadSkins().then((loaded) => {
      if (!live || !loaded.length) return;
      let i = Math.max(0, loaded.findIndex((c) => c.id === settings.skin));
      setSkinList(loaded);
      setShownSkin(i);
      demo.skin = loaded[i].skin;
      timer = setInterval(() => {
        i = (i + 1) % loaded.length;
        demo.skin = loaded[i].skin;
        demo.draw();
        setShownSkin(i);
      }, SKIN_CYCLE_MS);
    });
    return () => {
      live = false;
      clearInterval(timer);
      demo.paused = true;
    };
  });
  const record = () => records()[mode().key] ?? { runs: 0, last: "" };
  const runs = () => String(Object.values(records()).reduce((n, x) => n + x.runs, 0));
  const activate = () => {
    if (!scene()) return viewing() === null ? app.start(selected()) : tiles[viewing()].click();
    if (scene().panel?.()) return;
    if (play()) play()();
    else work();
  };
  const head = () => (scene() ? item()?.label ?? title() : viewing() === null ? mode().name : TILES[viewing()][0]);
  const sub = () => (scene() ? read(item()?.hint) ?? "" : preview() ? preview().sub : mode().sub);
  const retry = () => (settings.keys.restart || [])[0];
  const prompt = () => {
    if (!scene()) return viewing() === null ? "Click the board to play" : "Click to open";
    if (trying()) return `Esc to stop${retry() ? ` · ${keyLabel(retry())} to restart` : ""}`;
    return play() ? (touchOn() ? "Tap the board to try it" : "Enter or click to try it") : read(item()?.prompt) ?? "";
  };
  // The frame is a stop of its own where a click on it does something and there is nothing in it to stop at instead.
  const pressable = () => !scene() || (!!prompt() && !play() && !scene().panel?.());
  const tally = () => (scene() && stats() ? `${(stats().pps ?? 0).toFixed(2)} pps · ${stats().pieces === 1 ? "1 piece" : `${stats().pieces ?? 0} pieces`}` : "");

  let avatar;
  createEffect(() => skin(), (sk) => {
    const ctx = avatar.getContext("2d");
    const t = app.wasm.piece_cells(6);
    ctx.clearRect(0, 0, avatar.width, avatar.height);
    for (let i = 0; i < t.length; i += 2) drawBlock(ctx, 8 + t[i] * 12, 20 + t[i + 1] * 12, 12, 12, 6, sk);
  });

  // Where the frame's name tab ends, for a theme that cuts the well around it: the tab is as wide as its name.
  onSettled(() => {
    const tab = frame.querySelector(".corner.tl");
    const measure = () => {
      frame.style.setProperty("--tab-right", `${tab.offsetLeft + tab.offsetWidth}px`);
      frame.style.setProperty("--tab-bottom", `${tab.offsetTop + tab.offsetHeight}px`);
    };
    const ro = new ResizeObserver(measure);
    ro.observe(tab);
    return () => ro.disconnect();
  });

  onSettled(() => {
    modeRecords().then(setRecords);
    intro(false);
    // Another theme sizes things its own way: aim at the focused item again where it now stands.
    const relook = () => {
      fitRows();
      bend();
      motion?.aim();
      wake();
    };
    document.addEventListener("theme-change", relook);
    focus = new MenuFocus({
      stage, list: column, centre: frame, key: sceneKey, selected: selectedCard, adjust: (d) => !!scene() && adjust(d), busy: trying, changed: wake,
      step: (d, from) => {
        const cards = [...column.querySelectorAll(".card")];
        cards[(cards.indexOf(from) + d + cards.length) % cards.length].focus({ preventScroll: true });
      },
    });
    const scrolled = () => {
      bend();
      motion.aim();
    };
    column.addEventListener("scroll", scrolled, { passive: true });
    const taken = () => { glide = null; };
    for (const type of ["wheel", "pointerdown"]) column.addEventListener(type, taken, { passive: true });
    // A panel in the frame scrolls too, and scroll events don't bubble.
    const slid = () => motion.aim();
    frame.addEventListener("scroll", slid, { capture: true, passive: true });
    motion = new MenuMotion({ stage, frame, far, captions, fx, ring, still: () => reduced() || !settings.parallax });
    motion.layout(fitted(), zoom(), width());
    bring(false);
    bend();
    // Runs while something moves, and sleeps until the pointer, the focus or the layout gives it a new aim.
    let last = null;
    follow = (now) => {
      raf = 0;
      const t = focus.target();
      if (scene()) setViewing(null);
      else {
        if (t.classList.contains("tile")) setViewing(Number(t.dataset.tile));
        else if (t !== frame) setViewing(null);
        if (t.classList.contains("card") && t === focus.over) select(Number(t.dataset.mode));
      }
      const dt = last === null ? 1 / 60 : Math.min(0.05, Math.max(0, (now - last) / 1000));
      if (glide) slide(dt);
      const settled = motion.frameAt(dt, t, t === frame ? focus.lane : null) && !glide;
      last = settled ? null : now;
      if (settled) focus.settled();
      else wake();
    };
    wake();
    const stopTilt = followTilt((x, y) => motion.tilt(x, y) && wake(), fitted);
    const fit = () => {
      setFitted(wide());
      setZoom(scale());
      bend();
    };
    addEventListener("resize", fit);
    const fitRaf = requestAnimationFrame(fit);

    app.consoleApi = {
      select: (i) => !scene() && column.children[i].focus(),
      move: (dir) => focus.move(dir),
      press: () => focus.press(),
      leave: () => (scene()?.leave ? (scene().leave(), true) : focus.leave()),
      intro: () => intro(),
      keydown: (e) => {
        if (e.code === "Escape" && scene()?.leave) { scene().leave(); return true; }
        if (focus.keydown(e)) return true;
        if (["INPUT", "TEXTAREA"].includes(e.target.tagName)) return false;
        if (!scene() && e.code === "KeyL") { go("lan"); return true; }
        // What is typed on the search page is for its field, wherever the focus is: the key goes on to it.
        if (scene()?.key === "search" && (/^\S$/u.test(e.key) || e.key === "Backspace") && !e.ctrlKey && !e.metaKey && !e.altKey) under.querySelector("input").focus();
        // Digits type a setting's exact value: the key goes on to the field.
        if (/^[\d.]$/.test(e.key) && item()?.control.type === "step" && !frame.contains(document.activeElement)) under.querySelector("input[type=text]").focus();
        return false;
      },
    };
    return () => {
      follow = null;
      stopTilt();
      cancelAnimationFrame(raf);
      cancelAnimationFrame(fitRaf);
      focus.stop();
      column.removeEventListener("scroll", scrolled);
      for (const type of ["wheel", "pointerdown"]) column.removeEventListener(type, taken);
      frame.removeEventListener("scroll", slid, { capture: true });
      removeEventListener("resize", fit);
      showcase?.stop();
      app.consoleApi = null;
      clearTimeout(introTimer);
      document.removeEventListener("theme-change", relook);
    };
  });

  return (
    <section
      ref={root}
      data-intro=""
      class={{
        console: true, solo: !scene() && !versus() && viewing() === null, viewing: viewing() !== null, fitted: fitted(),
        scene: !!scene(), searching: scene()?.key === "search", mid: !!scene() && width() < WIDE, panelled: !!scene()?.panel?.(), plain: !!scene()?.plain, duel: duel(), silent: !prompt(),
      }}
    >
      <div class="stage" ref={stage} style={{ "--fw": `${width()}px`, transform: fitted() ? `scale(${zoom()})` : undefined }}>
        <div class="fring" aria-hidden="true" ref={ring}><i class="tl" /><i class="tr" /><i class="bl" /><i class="br" /></div>
        <div class="deco" aria-hidden="true" data-z="-1.2">
          <For each={PLUSES}>{([x, y]) => <i class="plus" style={`left:${x}%;top:${y}%`} />}</For>
          <i class="sweep s1" /><i class="sweep s2" />
        </div>
        <header class="topl" data-zone="top" data-z="0.6">
          {/* Back to the menu. On the menu itself it leaves it as it is: the address there holds the selected mode. */}
          <button class="brand" title="Menu" onClick={() => scene() && go("")}>
            <span class="logo"><i /><i /><i /><i /></span>
            <b>RICELTRIS</b>
            <span>{`v${a.version}`}</span>
          </button>
          <nav class="quick">
            <button title="Settings" onClick={() => open("handling")}><Icon name="settings" /></button>
            <button title={`Switch to ${themeName(flipTheme())}`} onClick={() => pickTheme(app, flipTheme())}><Icon name={themeIcon(themeDrawn())} /></button>
            <button title="About" onClick={() => open("about")}><Icon name="about" /></button>
            <button title="Search" class={{ on: scene()?.key === "search" }} onClick={() => app.openSearch()}><Icon name="search" /></button>
          </nav>
        </header>
        <div class="pills" data-zone="top" data-z="0.6">
          <Show when={scene()} fallback={
            <>
              <span class="pill"><small>Last</small><b>{record().last || "—"}</b></span>
              <span class="pill"><small>Runs</small><b>{runs()}</b></span>
              <span class="pill bag"><small>Bag</small><Seg labels={["7", "14", "Rnd"]} current={settings.randomizer} onPick={(i) => app.set("randomizer", i)} /></span>
            </>
          }>
            <button class="pill back" onClick={() => app.back()}><i aria-hidden="true" /><b>{scene().leave ? "Back" : app.settingsFromGame && route().page === "settings" ? "Game" : "Menu"}</b><kbd>Esc</kbd></button>
            <span class="pill"><b>{title()}</b><Show when={long()}><small>{`${items().indexOf(item()) + 1} / ${items().length}`}</small></Show></span>
          </Show>
        </div>
        <Show when={resumable()} fallback={
          <button class="notice" data-zone="top" data-z="0.6" onClick={() => open("lan")}><span class="ntag">LAN</span><b>Play a friend</b><span>One room code, no server</span></button>
        }>
          <button class="notice live" data-zone="top" data-z="0.6" onClick={() => app.resume()}><span class="ntag">In progress</span><b>Resume</b><span>{resumable()}</span></button>
        </Show>
        <div class="cables" aria-hidden="true" data-z="1" data-hug="left">
          <Show when={!scene()}>
            <For each={MODES}>{(m, i) => <i class={{ cable: true, on: selected() === i() }} style={{ "--i": i() }} />}</For>
          </Show>
        </div>
        <nav data-zone="list" class={{ cards: true, reel: !!scene(), long: long(), tall: items().some((it) => it.stats || it.path) }} data-z="1" data-hug="left" ref={column}>
          <Show when={scene()} keyed fallback={
            <For each={MODES}>
              {(m, i) => (
                <button
                  class={{ card: true, on: selected() === i() }} style={{ "--i": i() }} data-mode={i()} tabindex={selected() === i() ? 0 : -1}
                  onClick={() => (selected() === i() ? app.start(i()) : select(i()))}
                  onFocus={() => select(i())}
                >
                  <Icon name={m.icon} />
                  <span class="cname">{m.short ?? m.name}</span>
                  <kbd>{String(i() + 1)}</kbd>
                </button>
              )}
            </For>
          }>
            {(_) => (
              <For each={items()} keyed={(it) => it.id}>
                {(it, i) => {
                  // A press gives it the focus, which selects it, before the click comes: only a second one works it.
                  let was = false;
                  return (
                    <button
                      class={{ card: true, item: true, on: item()?.id === it().id }} style={{ "--i": Math.min(i(), 9) }} tabindex={item()?.id === it().id ? 0 : -1}
                      onPointerDown={() => { was = item()?.id === it().id; }}
                      onClick={(e) => {
                        const again = was || e.detail === 0;
                        was = false;
                        if (item()?.id === it().id && again) work(e.detail === 0);
                        else pick(it().id);
                      }}
                      onFocus={() => pick(it().id)}
                    >
                      {it().lead ? it().lead() : it().icon ? <Icon name={it().icon} /> : <i class="pip" />}
                      <span class="cname">{it().label}</span>
                      <span class="cval">{it().value?.() ?? ""}</span>
                      <Show when={it().path}><span class="cstats">{it().path}</span></Show>
                      <Show when={it().stats}>
                        <Rates of={it().stats()} />
                      </Show>
                    </button>
                  );
                }}
              </For>
            )}
          </Show>
        </nav>
        <div class="frame" data-zone="centre" data-z="0.3" data-hug="frame" role={pressable() ? "button" : "group"} tabindex={pressable() ? 0 : -1} aria-label={!scene() ? "start the selected mode" : pressable() ? `${head()}: ${prompt()}` : title()} ref={frame}
          onClick={activate}>
          <i class="corner tl" /><i class="corner tr" /><i class="corner bl" /><i class="corner br" />
          <i class="mark ml" /><i class="mark mr" />
          <div class="well">
            <div class="far" ref={far}>
              <div class={{ boards: true, solo: !duel() }}>
                <div class="bslot"><canvas class="attract" width="400" height="800" ref={left} /><span class="btag">{settings.name || "YOU"}</span></div>
                <span class="vs">VS</span>
                <div class="bslot two"><canvas class="attract" width="400" height="800" ref={right} /><span class="btag cc">{scene() ? "FRIEND" : "COLD CLEAR"}</span></div>
              </div>
              <div class={{ pview: true, bare: !boardKind() }}>
                <div class="bslot rich">
                  <canvas class="attract" width="864" height="1200" ref={pboard} />
                  <Show when={preview()?.tag}><span class={{ btag: true, cc: !!preview().cc }}>{preview().tag}</span></Show>
                </div>
                <div class="tview">
                  <Show when={preview()}>
                    <Show when={preview().note}>
                      <div class="pnote"><b>{preview().note[0]}</b><span>{preview().note[1]}</span></div>
                    </Show>
                    <Show when={preview().rows?.length}>
                      <dl class={{ dense: !!preview().dense }}>
                        <For each={preview().rows}>{([k, v]) => <><dt>{k}</dt><dd>{v}</dd></>}</For>
                      </dl>
                    </Show>
                    <Switch>
                      <Match when={preview().list === "skins"}>
                        <ul class="plist">
                          <For each={skinList()}>
                            {(c, i) => (
                              <li class={{ on: shownSkin() === i(), saved: settings.skin === c.id }}>
                                <span>{c.name}</span>
                                <Show when={settings.skin === c.id}><small>In use</small></Show>
                              </li>
                            )}
                          </For>
                        </ul>
                      </Match>
                      <Match when={preview().list === "about"}>
                        <div class="pabout">
                          <p>A falling-block puzzle game for the browser, the desktop and the terminal. Rules, replays and netcode live in one Rust core compiled to WebAssembly, with no server behind it.</p>
                          <dl>
                            <dt>Opponent</dt><dd>{`${a.bot.name} · ${a.bot.author}`}</dd>
                            <dt>Built with</dt><dd>{a.libraries.map((l) => l.name).join(", ")}</dd>
                            <dt>Languages</dt><dd>{(a.languages || []).join(", ")}</dd>
                            <dt>License</dt><dd>{a.license}</dd>
                            <dt>Source</dt><dd>{a.repository.replace(/^https?:\/\//, "")}</dd>
                          </dl>
                        </div>
                      </Match>
                    </Switch>
                  </Show>
                </div>
              </div>
              <Show when={scene() && !scene().panel?.() ? scene() : null} keyed>
                {(sc) => <div class="sview"><sc.View item={item()} /></div>}
              </Show>
            </div>
            <div class="captions" ref={captions}>
              <div class="fhead">
                <b class="fname">{head()}</b>
                <span class="fsub">{sub()}</span>
              </div>
              <div class="fstat"><Show when={scene()?.error?.()} fallback={tally()}><b>{scene().error()}</b></Show></div>
              <div class="fplay" hidden={!prompt()}><i />{prompt()}</div>
            </div>
            <Show when={scene()?.panel?.() ? scene() : null} keyed>
              {(sc) => <div class="panel" data-scrolls=""><sc.View item={item()} /></div>}
            </Show>
            <canvas class="fx" aria-hidden="true" ref={fx} />
          </div>
        </div>
        <div class={["under", item()?.control.type]} data-zone="bar" data-z="-0.5" data-hug="under" ref={under}>
          <Show when={scene()} fallback={
            <>
              <button class="go" onClick={() => app.start(selected())}><Icon name={mode().icon} /><span>Start</span><kbd>Enter</kbd></button>
              <button class="go" onClick={() => open("lan")}><Icon name="lan" /><span>LAN Room</span><kbd>L</kbd></button>
            </>
          }>
            <Show when={scene().Bar ? scene() : null} keyed>{(sc) => <sc.Bar item={item()} />}</Show>
            <Show when={item() && !scene().Bar && `${scene().key} ${item().id} ${item().control.type}`} keyed>{(_) => <Control item={untrack(item)} enter={enterAct} done={ui.toList} />}</Show>
          </Show>
        </div>
        <div class="tiles" data-zone="tiles" data-z="1" data-hug="right">
          <For each={TILES}>
            {([label, ic, key], i) => (
              <button ref={(el) => (tiles[i()] = el)} class={{ tile: true, on: scene()?.key === key }} style={{ "--r": i() >> 1, "--c": i() & 1 }} data-tile={i()} onClick={() => open(key)}>
                <Icon name={ic} />
                <span>{label}</span>
              </button>
            )}
          </For>
        </div>
        <footer class="badge" data-zone="player" data-z="0.6">
          <div class="avatar"><canvas width="64" height="64" ref={avatar} /></div>
          <div class="who">
            <label>Player</label>
            <input type="text" value={settings.name} maxlength="16" aria-label="player name"
              onChange={(e) => {
                app.set("name", e.target.value.trim() || settings.name);
                e.target.value = settings.name;
              }} />
            <i class="bar" />
          </div>
        </footer>
        <div class="foot" data-z="0.6"><span><i class="dot" />P2P · no server</span><span>Rust core · WASM</span></div>
      </div>
    </section>
  );
}
