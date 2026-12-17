import { createEffect, createMemo, createSignal, For, Match, onSettled, Show, Switch } from "solid-js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, files } from "../store.js";
import { drawBlock } from "../blocks.js";
import { Attract, Showcase, modeRecords } from "../console.js";
import { LiveBoard } from "../live.js";
import { MODES } from "../modes.js";
import { go, patchSoon, route } from "../router.js";
import { settings, resumable, skin, replaysChanged } from "../state.js";
import { MenuMotion } from "./motion.js";
import { Icon, Seg, ago, keyLabel } from "./widgets.jsx";

const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const wide = () => innerWidth >= 900 && innerWidth / innerHeight >= 1.15;
const scale = () => Math.min(innerWidth / 1600, innerHeight / 900);

const PLUSES = [[3, 4], [60, 7], [93, 46], [28, 93], [78, 95], [36, 15]];
const WIDE = 740;
const NARROW = 380;

const SKIN_CYCLE_MS = 1500;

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
  const [records, setRecords] = createSignal({});
  const [viewing, setViewing] = createSignal(null);
  const [latest, setLatest] = createSignal(undefined);
  const [skinList, setSkinList] = createSignal([]);
  const [shownSkin, setShownSkin] = createSignal(0);
  const [fitted, setFitted] = createSignal(wide());
  const [zoom, setZoom] = createSignal(scale());

  let root, stage, frame, far, captions, ring, fx, left, right, pboard;
  let motion = null;
  let raf = 0;
  let follow = null;
  const wake = () => { if (follow) raf ||= requestAnimationFrame(follow); };
  const cards = [];
  const tiles = [];

  let swept = 0;
  const sweep = () => {
    if (reduced() || performance.now() - swept < 80) return;
    swept = performance.now();
    motion?.sweep();
    wake();
    app.audio.unlock();
    app.audio.play("menu");
  };
  const select = (i) => {
    if (i === selected()) return;
    setSelected(i);
    patchSoon({ select: MODES[i].key });
    sweep();
  };

  let demos = [];
  createEffect(() => [selected(), skin()], ([i, sk]) => {
    const m = MODES[i];
    demos = [new Attract(left, sk, m.art === "cheese" ? 7 : 0)];
    if (m.key === "versus") demos.push(new Attract(right, sk, 0));
    return () => demos.forEach((d) => d.stop());
  });
  createEffect(() => [viewing() !== null, selected(), skin()], ([hidden]) => demos.forEach((d) => { d.paused = hidden; }));
  createEffect(() => [fitted(), zoom(), mode().key === "versus" || viewing() !== null], ([fit, z, wideFrame]) => {
    motion?.layout(fit, z, wideFrame ? WIDE : NARROW);
    wake();
  });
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

  const settingsTab = (tab) => () => go("settings", { tab });
  const TILES = [
    ["Handling", "settings", settingsTab("handling")], ["Controls", "controls", settingsTab("controls")],
    ["Skins", "skins", settingsTab("skins")], ["Sound", "sound", settingsTab("sound")],
    ["Replays", "replays", () => go("replays")], ["Scoring", "scoring", () => go("scoring")],
    ["LAN Room", "lan", () => go("lan")], ["About", "about", () => go("about")],
  ];
  const sdfText = () => (settings.sdf >= SDF_INSTANT ? "Instant" : `${settings.sdf}×`);
  const bagText = () => ["7-bag", "14-bag", "Random"][settings.randomizer] ?? "7-bag";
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
    () => ({ sub: "Play a friend on your network. One room code, no server.", board: "demo", tag: "Cold Clear", cc: true, rows: [["Name", settings.name], ["Bag", bagText()], ["Room", "One code, no server"]] }),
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
  const activate = () => (viewing() === null ? app.start(selected()) : tiles[viewing()].click());

  let avatar;
  createEffect(() => skin(), (sk) => {
    const ctx = avatar.getContext("2d");
    const t = app.wasm.piece_cells(6);
    ctx.clearRect(0, 0, avatar.width, avatar.height);
    for (let i = 0; i < t.length; i += 2) drawBlock(ctx, 8 + t[i] * 12, 20 + t[i + 1] * 12, 12, 12, 6, sk);
  });

  onSettled(() => {
    modeRecords().then(setRecords);
    let hovered = null;
    let laneY = null;
    let back = null;
    const focused = () => (stage.contains(document.activeElement) && document.activeElement.matches("button, .frame") ? document.activeElement : null);
    const target = () => (hovered?.isConnected ? hovered : null) || focused() || frame;
    const onMove = (e) => {
      if (`${e.screenX},${e.screenY}` === pointerAt || e.pointerType === "touch") return;
      const over = e.target.closest("button, .frame");
      if (over && stage.contains(over)) hovered = over;
      laneY = null;
      back = null;
      wake();
    };
    stage.addEventListener("pointermove", onMove);
    motion = new MenuMotion({ stage, frame, far, captions, fx, ring, still: reduced });
    motion.layout(fitted(), zoom(), mode().key === "versus" || viewing() !== null ? WIDE : NARROW);
    // Runs while something moves, and sleeps until the pointer, the focus or the layout gives it a new aim.
    let last = null;
    follow = (now) => {
      raf = 0;
      const t = target();
      if (t.classList.contains("tile")) setViewing(Number(t.dataset.tile));
      else if (t !== frame) setViewing(null);
      if (t.classList.contains("card") && t === hovered) select(Number(t.dataset.mode));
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
    };
    addEventListener("resize", fit);
    const fitRaf = requestAnimationFrame(fit);

    const nav = (dir) => {
      const sel = selected();
      const cur = (hovered?.isConnected ? hovered : null) || focused() || cards[sel];
      hovered = null;
      wake();
      if (dir[0] === 0 && cur.classList.contains("card")) {
        cards[(sel + (dir[1] > 0 ? 1 : MODES.length - 1)) % MODES.length].focus();
        return;
      }
      const c = cur.getBoundingClientRect();
      const cx = c.left + c.width / 2;
      const lane = cur === frame && dir[0] !== 0 && laneY !== null;
      const cy = lane ? laneY : c.top + c.height / 2;
      const gap = (lo, hi, v) => (v < lo ? lo - v : v > hi ? v - hi : 0);
      let best = null;
      let bestScore = Infinity;
      for (const n of [...cards, frame, ...tiles, ...root.querySelectorAll(".under button, .notice")]) {
        if (n === cur || !n.getClientRects().length) continue;
        const r = n.getBoundingClientRect();
        const ahead = dir[0] > 0 ? r.left + r.width / 2 - c.right : dir[0] < 0 ? c.left - (r.left + r.width / 2) : dir[1] > 0 ? r.top + r.height / 2 - c.bottom : c.top - (r.top + r.height / 2);
        if (ahead <= 0) continue;
        const along = dir[0] ? gap(r.left, r.right, cx) : gap(r.top, r.bottom, cy);
        const perp = dir[0] ? gap(r.top, r.bottom, cy) : gap(r.left, r.right, cx);
        const score = along + 2.5 * perp;
        if (score < bestScore) { bestScore = score; best = n; }
      }
      if (best?.classList.contains("card") && !cur.classList.contains("card") && !lane) best = cards[sel];
      const next = best === frame && dir[0] !== 0 ? (back && back.from === cur ? back.lane : cy) : null;
      back = cur === frame && lane && best ? { from: best, lane: laneY } : null;
      laneY = next;
      best?.focus();
    };
    app.consoleApi = {
      select: (i) => cards[i].focus(),
      nav,
      keys: (e) => {
        if (["INPUT", "TEXTAREA"].includes(e.target.tagName)) return false;
        const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.code];
        if (dir) { nav(dir); return true; }
        if (e.code === "Enter" && hovered?.isConnected && hovered !== document.activeElement) { hovered.click(); return true; }
        if (e.code === "Tab") { hovered = null; wake(); }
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
      removeEventListener("resize", fit);
      showcase?.stop();
      app.consoleApi = null;
    };
  });

  return (
    <section
      ref={root}
      class={{ console: true, solo: !versus() && viewing() === null, viewing: viewing() !== null, fitted: fitted() }}
    >
      <div class="stage" ref={stage} style={fitted() ? { transform: `scale(${zoom()})` } : undefined}>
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
            <button title="Settings" onClick={settingsTab("handling")}><Icon name="settings" /></button>
            <button title="Replays" onClick={() => go("replays")}><Icon name="replays" /></button>
            <button title="About" onClick={() => go("about")}><Icon name="about" /></button>
            <button title="Search" onClick={() => app.openSearch()}><Icon name="search" /></button>
          </nav>
        </header>
        <div class="pills" data-z="0.6">
          <span class="pill"><small>Last</small><b>{record().last || "—"}</b></span>
          <span class="pill"><small>Runs</small><b>{runs()}</b></span>
          <span class="pill bag"><small>Bag</small><Seg labels={["7", "14", "Rnd"]} current={settings.randomizer} onPick={(i) => app.set("randomizer", i)} /></span>
        </div>
        <Show when={resumable()} fallback={
          <button class="notice" data-z="0.6" onClick={() => go("lan")}><span class="ntag">LAN</span><b>Play a friend</b><span>One room code, no server</span></button>
        }>
          <button class="notice live" data-z="0.6" onClick={() => app.resume()}><span class="ntag">In progress</span><b>Resume</b><span>{resumable()}</span></button>
        </Show>
        <div class="cables" aria-hidden="true" data-z="1" data-hug="left">
          <For each={MODES}>{(m, i) => <i class={{ cable: true, on: selected() === i() }} style={{ "--i": i() }} />}</For>
        </div>
        <nav class="cards" data-z="1" data-hug="left">
          <For each={MODES}>
            {(m, i) => (
              <button
                ref={(el) => (cards[i()] = el)}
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
        </nav>
        <div class="frame" data-z="0.3" data-hug="frame" role="button" tabindex="0" aria-label="start the selected mode" ref={frame}
          onClick={activate}
          onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { activate(); e.preventDefault(); e.stopPropagation(); } }}>
          <i class="corner tl" /><i class="corner tr" /><i class="corner bl" /><i class="corner br" />
          <i class="mark ml" /><i class="mark mr" />
          <div class="well">
            <div class="far" ref={far}>
              <div class={{ boards: true, solo: !versus() }}>
                <div class="bslot"><canvas class="attract" width="400" height="800" ref={left} /><span class="btag">{settings.name || "YOU"}</span></div>
                <span class="vs">VS</span>
                <div class="bslot two"><canvas class="attract" width="400" height="800" ref={right} /><span class="btag cc">COLD CLEAR</span></div>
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
            </div>
            <div class="captions" ref={captions}>
              <div class="fhead">
                <b class="fname">{viewing() === null ? mode().name : TILES[viewing()][0]}</b>
                <span class="fsub">{preview() ? preview().sub : mode().sub}</span>
              </div>
              <div class="fplay"><i />{viewing() === null ? "Click the board to play" : "Click to open"}</div>
            </div>
            <canvas class="fx" aria-hidden="true" ref={fx} />
          </div>
        </div>
        <div class="under" data-z="-0.5" data-hug="under">
          <button class="go" onClick={() => app.start(selected())}><Icon name={mode().icon} /><span>Start</span><kbd>Enter</kbd></button>
          <button class="go alt" onClick={() => go("lan")}><Icon name="lan" /><span>LAN Room</span><kbd>L</kbd></button>
        </div>
        <div class="tiles" data-z="1" data-hug="right">
          <For each={TILES}>
            {([label, ic, open], i) => (
              <button ref={(el) => (tiles[i()] = el)} class="tile" style={{ "--r": i() >> 1, "--c": i() & 1 }} data-tile={i()} onClick={open}>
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
