import { createEffect, createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT } from "../store.js";
import { drawBlock, drawPiece } from "../blocks.js";
import { Attract, modeRecords } from "../console.js";
import { MODES } from "../modes.js";
import { go, patch, route } from "../router.js";
import { settings, resumable, skin } from "../state.js";
import { Icon, Seg, keyLabel } from "./widgets.jsx";

const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const wide = () => innerWidth >= 900 && innerWidth / innerHeight >= 1.15;
const scale = () => Math.min(innerWidth / 1600, innerHeight / 900);

const PLUSES = [[3, 4], [60, 7], [93, 46], [28, 93], [78, 95], [36, 15]];
const SPARKS = Array.from({ length: 60 }, (_, k) => {
  const c = k % 12;
  const r = Math.floor(k / 12);
  return `left:${5 + c * 8.2}%;top:${10 + r * 19}%;--d:${(Math.abs(c - 5.5) * 0.035 + r * 0.02).toFixed(3)}s`;
});

function SkinArt(props) {
  let canvas;
  createEffect(() => props.skin, (sk) => {
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    for (let k = 1; k <= 7; k++) drawPiece(ctx, props.app.wasm.piece_cells(k), k, 22 + ((k - 1) % 3) * 92, 24 + Math.floor((k - 1) / 3) * 66, 18, sk);
  });
  return <canvas width="300" height="220" ref={canvas} />;
}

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
  const [replayRows, setReplayRows] = createSignal([["Saved", "…"]]);
  const [fitted, setFitted] = createSignal(wide());
  const [zoom, setZoom] = createSignal(scale());
  const [tilt, setTilt] = createSignal(null);

  let root, stage, frame, ring, fx, left, right;
  const cards = [];
  const tiles = [];

  const sweep = () => {
    if (reduced()) return;
    fx.classList.remove("run");
    void fx.offsetWidth;
    fx.classList.add("run");
    app.audio.unlock();
    app.audio.play("menu");
  };
  const select = (i) => {
    if (i === selected()) return;
    setSelected(i);
    patch({ select: MODES[i].key });
    sweep();
  };

  createEffect(() => [selected(), skin()], ([i, sk]) => {
    const m = MODES[i];
    const demos = [new Attract(left, sk, m.art === "cheese" ? 7 : 0)];
    if (m.key === "versus") demos.push(new Attract(right, sk, 0));
    return () => demos.forEach((d) => d.stop());
  });

  createEffect(() => viewing(), (v) => {
    if (v !== 4) return;
    setReplayRows([["Saved", "…"]]);
    app.replayEntries().then((e) => {
      if (viewing() === 4) setReplayRows([["Saved", String(e.length)], ...e.slice(0, 6).map((x) => [x.info.mode, x.info.result])]);
    });
  });

  const settingsTab = (tab) => () => go("settings", { tab });
  const TILES = [
    ["Handling", "settings", settingsTab("handling")], ["Controls", "controls", settingsTab("controls")],
    ["Skins", "skins", settingsTab("skins")], ["Sound", "sound", settingsTab("sound")],
    ["Replays", "replays", () => go("replays")], ["Scoring", "scoring", () => go("scoring")],
    ["LAN Room", "lan", () => go("lan")], ["About", "about", () => go("about")],
  ];
  const sdfText = () => (settings.sdf >= SDF_INSTANT ? "Instant" : `${settings.sdf}×`);
  const PREVIEWS = [
    () => ["How pieces move when you hold a direction.", [["DAS", `${settings.das} ms`], ["ARR", `${settings.arr} ms`], ["Soft drop", sdfText()]]],
    () => ["Keyboard and controller bindings.", ACTION_ORDER.map((x) => [ACTION_LABELS[x], (settings.keys[x] || []).map(keyLabel).join("  ") || "—"])],
    () => ["Block style for every board.", [["Skin", settings.skin]], "skin"],
    () => ["Sound pack, voice and volume.", [["Volume", `${settings.volume}%`], ["Voice", settings.voice], ["Pack", settings.pack || "Built in"]]],
    () => ["Watch, export or delete your recent rounds.", replayRows(), "replays"],
    () => ["How lines turn into attack.", scoring.rows.slice(0, 8).map(([k, v]) => [k, String(v)])],
    () => ["Play a friend on your network. One room code, no server.", [["Name", settings.name], ["Bag", ["7-bag", "14-bag", "Random"][settings.randomizer] ?? "7-bag"]]],
    () => [`${a.name} v${a.version}`, [["License", a.license], ["Bot", a.bot.name], ["Built with", (a.languages || []).join(", ")]]],
  ];
  const preview = createMemo(() => (viewing() === null ? null : PREVIEWS[viewing()]()));
  const record = () => records()[mode().key] ?? { runs: 0, last: "" };
  const runs = () => String(Object.values(records()).reduce((n, x) => n + x.runs, 0));
  const activate = () => (viewing() === null ? app.start(selected()) : TILES[viewing()][2]());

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
    let lastXY = "";
    let raf = 0;
    const focused = () => (stage.contains(document.activeElement) && document.activeElement.matches("button, .frame") ? document.activeElement : null);
    const target = () => (hovered?.isConnected ? hovered : null) || focused() || frame;
    const onMove = (e) => {
      const xy = `${e.screenX},${e.screenY}`;
      if (xy === lastXY || e.pointerType === "touch") return;
      lastXY = xy;
      const over = e.target.closest("button, .frame");
      if (over && stage.contains(over)) hovered = over;
    };
    stage.addEventListener("pointermove", onMove);
    const follow = () => {
      const t = target();
      if (t.classList.contains("tile")) setViewing(Number(t.dataset.tile));
      else if (t !== frame) setViewing(null);
      const sr = stage.getBoundingClientRect();
      const k = root.classList.contains("fitted") ? sr.width / 1600 : 1;
      const r = t.getBoundingClientRect();
      const pad = t === frame ? 22 : 9;
      ring.style.cssText = `left:${(r.left - sr.left) / k - pad}px;top:${(r.top - sr.top) / k - pad}px;width:${r.width / k + pad * 2}px;height:${r.height / k + pad * 2}px`;
      raf = requestAnimationFrame(follow);
    };
    raf = requestAnimationFrame(follow);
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
      if (dir[0] === 0 && cur.classList.contains("card")) {
        cards[(sel + (dir[1] > 0 ? 1 : MODES.length - 1)) % MODES.length].focus();
        return;
      }
      const c = cur.getBoundingClientRect();
      const [cx, cy] = [c.left + c.width / 2, c.top + c.height / 2];
      const gap = (lo, hi, v) => (v < lo ? lo - v : v > hi ? v - hi : 0);
      let best = null;
      let bestScore = Infinity;
      for (const n of [...cards, frame, ...tiles, ...root.querySelectorAll(".under button, .notice")]) {
        if (n === cur || !n.getClientRects().length) continue;
        const r = n.getBoundingClientRect();
        if ((r.left + r.width / 2 - cx) * dir[0] + (r.top + r.height / 2 - cy) * dir[1] <= 4) continue;
        const along = dir[0] ? gap(r.left, r.right, cx) : gap(r.top, r.bottom, cy);
        const perp = dir[0] ? gap(r.top, r.bottom, cy) : gap(r.left, r.right, cx);
        const score = along + 2.5 * perp;
        if (score < bestScore) { bestScore = score; best = n; }
      }
      if (best?.classList.contains("card") && !cur.classList.contains("card")) best = cards[sel];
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
        if (e.code === "Tab") hovered = null;
        if (e.code === "Enter" && !(document.activeElement?.tagName === "BUTTON" && !document.activeElement.classList.contains("card"))) {
          app.start(selected());
          return true;
        }
        if (e.code === "KeyL") { go("lan"); return true; }
        return false;
      },
    };
    return () => {
      cancelAnimationFrame(raf);
      cancelAnimationFrame(fitRaf);
      removeEventListener("resize", fit);
      app.consoleApi = null;
    };
  });

  return (
    <section
      ref={root}
      class={{ console: true, solo: !versus(), viewing: viewing() !== null, fitted: fitted() }}
      style={tilt() ? { "--sx": tilt()[0], "--sy": tilt()[1] } : undefined}
      onPointerMove={(e) => {
        if (reduced()) return;
        setTilt([(e.clientX / innerWidth - 0.5).toFixed(3), (e.clientY / innerHeight - 0.5).toFixed(3)]);
      }}
    >
      <div class="stage" ref={stage} style={fitted() ? { transform: `scale(${zoom()})` } : undefined}>
        <div class="fx" aria-hidden="true" ref={fx}>
          <b class="s1" /><b class="s2" /><b class="s3" />
          <For each={SPARKS}>{(s) => <i style={s} />}</For>
        </div>
        <div class="fring" aria-hidden="true" ref={ring}><i class="tl" /><i class="tr" /><i class="bl" /><i class="br" /></div>
        <For each={PLUSES}>{([x, y]) => <i class="plus" style={`left:${x}%;top:${y}%`} />}</For>
        <i class="sweep s1" /><i class="sweep s2" />
        <header class="topl">
          <div class="brand">
            <span class="logo"><i /><i /><i /><i /></span>
            <b>RICELTRIS</b>
            <span>{`v${a.version}`}</span>
          </div>
          <nav class="quick">
            <button title="Settings" onClick={settingsTab("handling")}><Icon name="settings" /></button>
            <button title="Replays" onClick={() => go("replays")}><Icon name="replays" /></button>
            <button title="About" onClick={() => go("about")}><Icon name="about" /></button>
          </nav>
        </header>
        <div class="pills">
          <span class="pill"><small>Last</small><b>{record().last || "—"}</b></span>
          <span class="pill"><small>Runs</small><b>{runs()}</b></span>
          <span class="pill bag"><small>Bag</small><Seg labels={["7", "14", "Rnd"]} current={settings.randomizer} onPick={(i) => app.set("randomizer", i)} /></span>
        </div>
        <Show when={resumable()} fallback={
          <button class="notice" onClick={() => go("lan")}><span class="ntag">LAN</span><b>Play a friend</b><span>One room code, no server</span></button>
        }>
          <button class="notice live" onClick={() => app.resume()}><span class="ntag">In progress</span><b>Resume</b><span>{resumable()}</span></button>
        </Show>
        <nav class="cards">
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
                <i class="cable" />
              </button>
            )}
          </For>
        </nav>
        <div class="frame" role="button" tabindex="0" aria-label="start the selected mode" ref={frame}
          onClick={activate}
          onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { activate(); e.preventDefault(); e.stopPropagation(); } }}>
          <i class="corner tl" /><i class="corner tr" /><i class="corner bl" /><i class="corner br" />
          <i class="mark ml" /><i class="mark mr" />
          <div class="well">
            <div class={{ boards: true, solo: !versus() }}>
              <div class="bslot"><canvas class="attract" width="200" height="400" ref={left} /><span class="btag">{settings.name || "YOU"}</span></div>
              <span class="vs">VS</span>
              <div class="bslot two"><canvas class="attract" width="200" height="400" ref={right} /><span class="btag cc">COLD CLEAR</span></div>
            </div>
            <div class="fhead">
              <b class="fname">{viewing() === null ? mode().name : TILES[viewing()][0]}</b>
              <span class="fsub">{preview() ? preview()[0] : mode().sub}</span>
            </div>
            <div class="tview">
              <Show when={preview()}>
                <dl>
                  <For each={preview()[1]}>{([k, v]) => <><dt>{k}</dt><dd>{v}</dd></>}</For>
                </dl>
                <Show when={preview()[2] === "skin"}>
                  <SkinArt app={app} skin={skin()} />
                </Show>
              </Show>
            </div>
            <div class="fplay"><i />{viewing() === null ? "Click the board to play" : "Click to open"}</div>
          </div>
        </div>
        <div class="under">
          <button class="go" onClick={() => app.start(selected())}><Icon name={mode().icon} /><span>Start</span><kbd>Enter</kbd></button>
          <button class="go alt" onClick={() => go("lan")}><Icon name="lan" /><span>LAN Room</span><kbd>L</kbd></button>
        </div>
        <div class="tiles">
          <For each={TILES}>
            {([label, ic, open], i) => (
              <button ref={(el) => (tiles[i()] = el)} class="tile" style={{ "--r": i() >> 1, "--c": i() & 1 }} data-tile={i()} onClick={open}>
                <Icon name={ic} />
                <span>{label}</span>
              </button>
            )}
          </For>
        </div>
        <footer class="badge">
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
        <div class="foot"><span><i class="dot" />P2P · no server</span><span>Rust core · WASM</span></div>
      </div>
    </section>
  );
}
