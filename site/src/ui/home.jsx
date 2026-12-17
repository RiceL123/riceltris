import { createEffect, createMemo, createSignal, For, Match, onSettled, Show, Switch, untrack } from "solid-js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, files } from "../store.js";
import { drawBlock } from "../blocks.js";
import { Attract, Showcase, modeRecords } from "../console.js";
import { LiveBoard } from "../live.js";
import { MODES, SETTING_TABS } from "../modes.js";
import { go, patchSoon, route } from "../router.js";
import { settings, resumable, skin, replaysChanged, touchOn } from "../state.js";
import { MenuMotion } from "./motion.js";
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

const PAGE_SCENES = ["replays", "scoring", "about", "lan"];

/** Which page of the menu is open, or "" for the menu itself. */
export function sceneKey() {
  const { page, query } = route();
  if (page === "settings") return SETTING_TABS.some((t) => t[1] === query.tab) ? query.tab : SETTING_TABS[0][1];
  return PAGE_SCENES.includes(page) ? page : "";
}

// The item each page was left on.
const picks = {};

const read = (v) => (typeof v === "function" ? v() : v);

// Where the mouse last was, on any page: a menu that opens under a mouse at rest keeps the focus it was given.
let pointerAt = "";
addEventListener("pointermove", (e) => { pointerAt = `${e.screenX},${e.screenY}`; });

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
  const [picked, setPicked] = createSignal(() => picks[sceneKey()] ?? null);
  const [play, setPlay] = createSignal(null);
  const ui = { trying, setTrying, stats, setStats, setPlay: (fn) => setPlay(() => fn), sweep: () => sweep(), pick: (id) => pick(id), toList: () => goTo(selectedCard()), toBar: () => goTo(under.querySelector("button")) };
  const scene = createMemo(() => {
    const key = sceneKey();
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
    picks[sceneKey()] = id;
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

  // Which page is open decides what there is to aim at.
  let shownScene;
  createEffect(scene, (sc) => {
    if (shownScene !== undefined) {
      hovered = null;
      sweep();
    }
    shownScene = sc;
  });
  const long = () => items().length > BIG;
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
  const selectedCard = () => column.querySelector(".card.on");
  const bring = (smooth) => {
    const el = fitted() && scene() && selectedCard();
    if (!el) return;
    column.scrollTo({ top: el.offsetTop + el.offsetHeight / 2 - column.clientHeight / 2, behavior: smooth && !reduced() ? "smooth" : "instant" });
  };
  let shownItems = null;
  createEffect(() => [items(), item()?.id, fitted()], ([list]) => {
    bring(list === shownItems);
    shownItems = list;
    bend();
    motion?.aim();
    wake();
  });

  // What there is to use in the frame, such as a board to play or a player to move to another team.
  const INSIDE = "button, a[href], input, textarea, [tabindex='0']";
  const inside = () => [...frame.querySelectorAll(INSIDE)].filter((e) => e.tabIndex >= 0 && e.getClientRects().length);
  // The keys have moved on from wherever the mouse was left.
  const goTo = (el) => {
    hovered = null;
    el?.focus({ preventScroll: true });
    return !!el;
  };
  const enter = () => goTo(inside()[0]);
  // A second click on the selected item.
  const work = (it = item()) => {
    const c = it?.control;
    if (!c || it.careful) return;
    if (it.inside) { enter(); return; }
    if (c.type === "acts") {
      const act = c.acts()[0];
      if (!act.off) act.run();
    } else if (c.type === "pick") c.pick((c.current() + 1) % c.labels().length);
    else if (c.type === "step" || c.type === "text") under.querySelector("input[type=text]")?.focus();
  };
  // Enter or Space on it. The arrows already change what has values, so there it goes on to what can be used in the frame.
  const press = (it = item()) => {
    if (!["pick", "step", "none"].includes(it?.control.type) || !enter()) work(it);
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

  const TILES = [
    ["Handling", "settings", "handling"], ["Controls", "controls", "controls"], ["Skins", "skins", "skins"], ["Sound", "sound", "sound"],
    ["Replays", "replays", "replays"], ["Scoring", "scoring", "scoring"], ["Cold Clear", "bot", "coldclear"], ["About", "about", "about"],
  ];
  const open = (key) => (PAGE_SCENES.includes(key) ? go(key) : go("settings", { tab: key }));
  const title = () => TILES.find((t) => t[2] === scene().key)?.[0] ?? "LAN Room";
  const sdfText = () => (settings.sdf >= SDF_INSTANT ? "Instant" : `${settings.sdf}×`);
  const replayPreview = () => {
    const r = latest();
    if (r === undefined) return { sub: "Watch, export or delete your recent rounds.", board: "wait", rows: [] };
    if (!r) return { sub: "Watch, export or delete your recent rounds.", board: "demo", tag: "Demo", note: ["No replays saved yet", "Finish a round and it is saved here."], rows: [] };
    return {
      sub: "Watch, export or delete your recent rounds.",
      board: "replay", tag: "Latest replay", text: r.text,
      rows: [["Mode", r.info.mode], ["Result", r.info.result || "—"], ["Played", r.info.date ? ago(r.info.date) : "—"],
        ["Date", r.info.date ? new Date(r.info.date * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "—"],
        ["Length", clock(r.info.duration_ms)], ["Saved", String(r.count)]],
    };
  };
  const PREVIEWS = [
    () => ({ sub: "How pieces move when you hold a direction.", board: "demo", tag: "Demo", rows: [["DAS", `${settings.das} ms`], ["ARR", `${settings.arr} ms`], ["Soft drop", sdfText()]] }),
    () => ({ sub: "Keyboard and controller bindings.", board: "demo", tag: "Demo", rows: ACTION_ORDER.map((x) => [ACTION_LABELS[x], (settings.keys[x] || []).map(keyLabel).join("  ") || "—"]) }),
    () => ({ sub: "Block style for every board.", board: "skins", tag: skinList()[shownSkin()]?.name ?? settings.skin, list: "skins" }),
    () => ({ sub: "Sound pack, voice and volume.", board: "demo", tag: "Demo", rows: [["Volume", `${settings.volume}%`], ["Voice", settings.voice], ["Pack", settings.pack || "Built in"]] }),
    replayPreview,
    () => ({
      sub: "How lines turn into attack.", board: "demo", tag: "Demo", dense: true,
      rows: [...scoring.rows.map(([k, v]) => [k, String(v)]), ["Back-to-back", `+${scoring.b2b}`], ["All clear", `+${scoring.all_clear}`], ["Combo", `up to +${Math.max(...scoring.combo)}`]],
    }),
    () => ({ sub: "How the versus bot plays.", board: "demo", tag: "Cold Clear", cc: true, rows: [["Pace", settings.bot_turn_based ? "Turn-based" : "Real-time"], ["Speed", `${settings.bot_pps.toFixed(1)} pps`], ["Think", `${settings.bot_think} ms`]] }),
    () => ({ sub: `${a.name} v${a.version}`, board: null, list: "about" }),
  ];
  const preview = createMemo(() => (viewing() === null ? null : PREVIEWS[viewing()]()));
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
    return play() ? (touchOn() ? "Tap the board to try it" : "Enter or click to try it") : item()?.prompt?.() ?? "";
  };
  const tally = () => (scene() && stats() ? `${(stats().pps ?? 0).toFixed(2)} pps · ${stats().pieces === 1 ? "1 piece" : `${stats().pieces ?? 0} pieces`}` : "");

  let avatar;
  createEffect(() => skin(), (sk) => {
    const ctx = avatar.getContext("2d");
    const t = app.wasm.piece_cells(6);
    ctx.clearRect(0, 0, avatar.width, avatar.height);
    for (let i = 0; i < t.length; i += 2) drawBlock(ctx, 8 + t[i] * 12, 20 + t[i + 1] * 12, 12, 12, 6, sk);
  });

  let hovered = null;
  onSettled(() => {
    modeRecords().then(setRecords);
    let laneY = null;
    let back = null;
    const AIMS = "button:not(.mapper *), .frame, .stepper, .ask";
    const focused = () => (stage.contains(document.activeElement) ? document.activeElement.closest(AIMS) : null);
    // A card that has been scrolled out of its column is nothing to point at.
    const seen = (el) => {
      if (!el?.isConnected) return null;
      if (!scene() || !fitted() || el.parentElement !== column) return el;
      const y = el.offsetTop + el.offsetHeight / 2 - column.scrollTop;
      return y > 0 && y < column.clientHeight ? el : null;
    };
    const target = () => (trying() ? frame : seen(hovered) || seen(focused()) || frame);
    const scrolled = () => {
      hovered = null;
      bend();
      motion.aim();
      wake();
    };
    column.addEventListener("scroll", scrolled, { passive: true });
    const onMove = (e) => {
      if (`${e.screenX},${e.screenY}` === pointerAt || e.pointerType === "touch") return;
      const over = e.target.closest(AIMS);
      if (over && stage.contains(over)) hovered = over;
      laneY = null;
      back = null;
      wake();
    };
    stage.addEventListener("pointermove", onMove);
    motion = new MenuMotion({ stage, frame, far, captions, fx, ring, still: reduced });
    motion.layout(fitted(), zoom(), width());
    bring(false);
    bend();
    // Runs while something moves, and sleeps until the pointer, the focus or the layout gives it a new aim.
    let last = null;
    follow = (now) => {
      raf = 0;
      const t = target();
      if (scene()) setViewing(null);
      else {
        if (t.classList.contains("tile")) setViewing(Number(t.dataset.tile));
        else if (t !== frame) setViewing(null);
        if (t.classList.contains("card") && t === hovered) select(Number(t.dataset.mode));
      }
      const settled = motion.frameAt(last === null ? 1 / 60 : Math.min(0.05, Math.max(0, (now - last) / 1000)), t, t === frame ? laneY : null);
      last = settled ? null : now;
      if (!settled) wake();
    };
    wake();
    document.addEventListener("focusin", wake);
    document.addEventListener("focusout", wake);
    const fit = () => {
      setFitted(wide());
      setZoom(scale());
      bend();
    };
    addEventListener("resize", fit);
    const fitRaf = requestAnimationFrame(fit);

    const nav = (dir) => {
      const cards = [...column.querySelectorAll(".card")];
      const sel = Math.max(0, cards.findIndex((c) => c.classList.contains("on")));
      const at = document.activeElement;
      const within = at !== frame && frame.contains(at);
      const cur = seen(hovered) || (within ? at : focused()) || cards[sel] || frame;
      hovered = null;
      wake();
      const onCard = cur.classList.contains("card");
      if (onCard && dir[0] === 0) {
        cards[(sel + (dir[1] > 0 ? 1 : cards.length - 1)) % cards.length].focus({ preventScroll: true });
        return;
      }
      // Left and right change a setting. Tab leads away from it, and so do they where there is nothing to change.
      if (onCard && scene() && adjust(dir[0])) return;
      const c = cur.getBoundingClientRect();
      const cx = c.left + c.width / 2;
      const lane = cur === frame && dir[0] !== 0 && laneY !== null;
      const cy = lane ? laneY : c.top + c.height / 2;
      const gap = (lo, hi, v) => (v < lo ? lo - v : v > hi ? v - hi : 0);
      let best = null;
      let bestScore = Infinity;
      for (const n of [...cards, ...(frame.contains(cur) ? [] : [frame]), ...(within ? inside() : []), ...tiles, ...root.querySelectorAll(".under button, .notice, .back")]) {
        if (n === cur || (n.tabIndex < 0 && n !== frame) || !n.getClientRects().length || (n.parentElement === column && !seen(n))) continue;
        const r = n.getBoundingClientRect();
        const ahead = dir[0] > 0 ? r.left + r.width / 2 - c.right : dir[0] < 0 ? c.left - (r.left + r.width / 2) : dir[1] > 0 ? r.top + r.height / 2 - c.bottom : c.top - (r.top + r.height / 2);
        if (ahead <= 0) continue;
        const along = dir[0] ? gap(r.left, r.right, cx) : gap(r.top, r.bottom, cy);
        const perp = dir[0] ? gap(r.top, r.bottom, cy) : gap(r.left, r.right, cx);
        const score = along + 2.5 * perp;
        if (score < bestScore) { bestScore = score; best = n; }
      }
      if (best?.classList.contains("card") && !onCard && !lane) best = cards[sel];
      if (best === frame && scene() && enter()) return;
      const next = best === frame && dir[0] !== 0 ? (back && back.from === cur ? back.lane : cy) : null;
      back = cur === frame && lane && best ? { from: best, lane: laneY } : null;
      laneY = next;
      best?.focus({ preventScroll: true });
    };
    app.consoleApi = {
      select: (i) => !scene() && column.children[i].focus(),
      nav,
      keys: (e) => {
        if (["INPUT", "TEXTAREA"].includes(e.target.tagName)) return false;
        const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.code];
        if (dir) { nav(dir); return true; }
        if (e.code === "Enter" && hovered?.isConnected && hovered !== document.activeElement) { hovered.click(); return true; }
        if (e.code === "Tab") { hovered = null; wake(); }
        if (scene()) {
          const at = document.activeElement;
          if ((e.code === "Enter" || e.code === "Space") && !stage.contains(at)) { press(); return true; }
          // Digits type a setting's exact value: the key goes on to the field.
          if (/^[\d.]$/.test(e.key) && item()?.control.type === "step" && !frame.contains(at)) {
            const field = under.querySelector("input[type=text]");
            field?.focus();
            field?.select();
          }
          return false;
        }
        if (e.code === "Enter" && !(document.activeElement?.tagName === "BUTTON" && !document.activeElement.classList.contains("card"))) {
          app.start(selected());
          return true;
        }
        if (e.code === "KeyL") { go("lan"); return true; }
        return false;
      },
    };
    return () => {
      follow = null;
      cancelAnimationFrame(raf);
      cancelAnimationFrame(fitRaf);
      document.removeEventListener("focusin", wake);
      document.removeEventListener("focusout", wake);
      column.removeEventListener("scroll", scrolled);
      removeEventListener("resize", fit);
      showcase?.stop();
      app.consoleApi = null;
    };
  });

  return (
    <section
      ref={root}
      class={{
        console: true, solo: !scene() && !versus() && viewing() === null, viewing: viewing() !== null, fitted: fitted(),
        scene: !!scene(), mid: !!scene() && width() < WIDE, panelled: !!scene()?.panel?.(), plain: !!scene()?.plain, duel: duel(), silent: !prompt(),
      }}
    >
      <div class="stage" ref={stage} style={{ "--fw": `${width()}px`, transform: fitted() ? `scale(${zoom()})` : undefined }}>
        <div class="fring" aria-hidden="true" ref={ring}><i class="tl" /><i class="tr" /><i class="bl" /><i class="br" /></div>
        <div class="deco" aria-hidden="true" data-z="-1.2">
          <For each={PLUSES}>{([x, y]) => <i class="plus" style={`left:${x}%;top:${y}%`} />}</For>
          <i class="sweep s1" /><i class="sweep s2" />
        </div>
        <header class="topl" data-z="0.6">
          <div class="brand">
            <span class="logo"><i /><i /><i /><i /></span>
            <b>RICELTRIS</b>
            <span>{`v${a.version}`}</span>
          </div>
          <nav class="quick">
            <button title="Settings" onClick={() => open("handling")}><Icon name="settings" /></button>
            <button title="Replays" onClick={() => open("replays")}><Icon name="replays" /></button>
            <button title="About" onClick={() => open("about")}><Icon name="about" /></button>
            <button title="Search" onClick={() => app.openSearch()}><Icon name="search" /></button>
          </nav>
        </header>
        <div class="pills" data-z="0.6">
          <Show when={scene()} fallback={
            <>
              <span class="pill"><small>Last</small><b>{record().last || "—"}</b></span>
              <span class="pill"><small>Runs</small><b>{runs()}</b></span>
              <span class="pill bag"><small>Bag</small><Seg labels={["7", "14", "Rnd"]} current={settings.randomizer} onPick={(i) => app.set("randomizer", i)} /></span>
            </>
          }>
            <button class="pill back" onClick={() => app.back()}><i aria-hidden="true" /><b>Menu</b><kbd>Esc</kbd></button>
            <span class="pill"><b>{title()}</b><Show when={long()}><small>{`${items().indexOf(item()) + 1} / ${items().length}`}</small></Show></span>
          </Show>
        </div>
        <Show when={resumable()} fallback={
          <button class="notice" data-z="0.6" onClick={() => open("lan")}><span class="ntag">LAN</span><b>Play a friend</b><span>One room code, no server</span></button>
        }>
          <button class="notice live" data-z="0.6" onClick={() => app.resume()}><span class="ntag">In progress</span><b>Resume</b><span>{resumable()}</span></button>
        </Show>
        <div class="cables" aria-hidden="true" data-z="1" data-hug="left">
          <Show when={!scene()}>
            <For each={MODES}>{(m, i) => <i class={{ cable: true, on: selected() === i() }} style={{ "--i": i() }} />}</For>
          </Show>
        </div>
        <nav class={{ cards: true, reel: !!scene(), long: long(), tall: items().some((it) => it.stats) }} data-z="1" data-hug="left" ref={column}>
          <Show when={scene()} keyed fallback={
            <For each={MODES}>
              {(m, i) => (
                <button
                  class={{ card: true, on: selected() === i() }} style={{ "--i": i() }} data-mode={i()}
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
                      class={{ card: true, item: true, on: item()?.id === it().id }} style={{ "--i": Math.min(i(), 9) }} data-find={read(it().find)}
                      onPointerDown={() => { was = item()?.id === it().id; }}
                      onClick={(e) => {
                        const again = was || e.detail === 0;
                        was = false;
                        if (item()?.id === it().id && again) (e.detail === 0 ? press : work)(it());
                        else pick(it().id);
                      }}
                      onFocus={() => pick(it().id)}
                    >
                      {it().lead ? it().lead() : it().icon ? <Icon name={it().icon} /> : <i class="pip" />}
                      <span class="cname">{it().label}</span>
                      <span class="cval">{it().value?.() ?? ""}</span>
                      <Show when={it().stats}>
                        <span class="cstats"><For each={it().stats()}>{(s) => <span><b>{read(s)[0]}</b> {read(s)[1]}</span>}</For></span>
                      </Show>
                    </button>
                  );
                }}
              </For>
            )}
          </Show>
        </nav>
        <div class="frame" data-z="0.3" data-hug="frame" role={scene() ? "group" : "button"} tabindex={scene() ? -1 : 0} aria-label={scene() ? title() : "start the selected mode"} ref={frame}
          onClick={activate}
          onKeyDown={(e) => { if (e.target === frame && (e.key === "Enter" || e.key === " ")) { activate(); e.preventDefault(); e.stopPropagation(); } }}>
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
              {(sc) => <div class="panel"><sc.View item={item()} /></div>}
            </Show>
            <canvas class="fx" aria-hidden="true" ref={fx} />
          </div>
        </div>
        <div class={["under", item()?.control.type]} data-z="-0.5" data-hug="under" ref={under}>
          <Show when={scene()} fallback={
            <>
              <button class="go" onClick={() => app.start(selected())}><Icon name={mode().icon} /><span>Start</span><kbd>Enter</kbd></button>
              <button class="go" onClick={() => open("lan")}><Icon name="lan" /><span>LAN Room</span><kbd>L</kbd></button>
            </>
          }>
            <Show when={item() && `${scene().key} ${item().id} ${item().control.type}`} keyed>{(_) => <Control item={untrack(item)} />}</Show>
          </Show>
        </div>
        <div class="tiles" data-z="1" data-hug="right">
          <For each={TILES}>
            {([label, ic, key], i) => (
              <button ref={(el) => (tiles[i()] = el)} class={{ tile: true, on: scene()?.key === key }} style={{ "--r": i() >> 1, "--c": i() & 1 }} data-tile={i()} onClick={() => open(key)}>
                <Icon name={ic} />
                <span>{label}</span>
              </button>
            )}
          </For>
        </div>
        <footer class="badge" data-z="0.6" data-find="name">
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
