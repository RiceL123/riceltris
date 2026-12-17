import { createEffect, createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { ACTION_LABELS, ACTION_ORDER, SDF_INSTANT, SDF_STEPS, SHORTCUT_LABELS, SHORTCUT_ORDER, files, resetKeys } from "../store.js";
import { ACTION_COLORS } from "../game.js";
import { drawBlock, drawPiece } from "../blocks.js";
import { ACTION_GLYPHS, highlight, keyboardSVG, padSVG } from "../devices.js";
import { RANDOMIZERS } from "../modes.js";
import { chordParts } from "../shortcuts.js";
import { settings, capturing, setCapturing, touchOn } from "../state.js";
import { GESTURES } from "../gestures.js";
import { Box, Btn, Row, Seg, Stepper, keyLabel, PAD_LABEL } from "./widgets.jsx";

const NODE_LADDER = [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 300000, 500000, 1000000];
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

export function Handling(props) {
  const app = props.app;
  return (
    <>
      <Box title="Handling">
        <Row label="DAS" find="das" hint="delay before auto-shift">
          <Stepper label="DAS" value={settings.das} lo={0} hi={500} max={5000} fmt={(v) => `${v} ms`} onChange={(v) => app.set("das", v)} />
        </Row>
        <Row label="ARR" find="arr" hint="time per column while shifting">
          <Stepper label="ARR" value={settings.arr} lo={0} hi={100} max={5000} words={{ instant: 0, inf: 0 }} fmt={(v) => (v ? `${v} ms` : "instant")} onChange={(v) => app.set("arr", v)} />
        </Row>
        <Row label="SDF" find="sdf" hint="soft drop speed">
          <Stepper label="SDF" value={settings.sdf} ladder={SDF_STEPS} min={1} max={SDF_INSTANT} words={{ instant: SDF_INSTANT, inf: SDF_INSTANT, "∞": SDF_INSTANT }} fmt={(v) => (v >= SDF_INSTANT ? "instant" : `${v}×`)} onChange={(v) => app.set("sdf", v)} />
        </Row>
      </Box>
      <Box title="Piece order" find="order">
        <Seg labels={RANDOMIZERS} current={settings.randomizer} onPick={(i) => app.set("randomizer", i)} />
        <p class="muted" style="margin:10px 0 0;font-size:13px">Applies from the next game.</p>
      </Box>
    </>
  );
}

function TouchControls(props) {
  const { app } = props;
  const kinds = ["gestures", "buttons"];
  return (
    <Box title="Touch">
      <Row label="Play by" find="touch" hint="on a touch screen: moving your fingers over the board, or buttons under it">
        <Seg labels={["Gestures", "Buttons"]} current={Math.max(0, kinds.indexOf(settings.touch))} onPick={(i) => app.set("touch", kinds[i])} />
      </Row>
      <Show when={touchOn() && settings.touch !== "buttons"}>
        <div class="gestures">
          <For each={GESTURES}>{([glyph, how, what]) => <p><i aria-hidden="true">{glyph}</i><span>{how}</span><b>{what}</b></p>}</For>
        </div>
      </Show>
    </Box>
  );
}

export function Controls(props) {
  const app = props.app;
  const [hover, setHover] = createSignal(null);
  const focus = () => (capturing()?.kind === "chord" ? null : capturing()?.action) ?? hover();
  const capture = (kind, a) => {
    setCapturing({ kind, action: a });
    app.input.capture = {
      kind,
      done: (name) => {
        app.input.capture = null;
        setCapturing(null);
        if (!name) return;
        app.update((s) => {
          // A key does one thing: whatever had it before gives it up.
          for (const id of SHORTCUT_ORDER) if (s.shortcuts[id] === name) s.shortcuts[id] = "";
          if (kind === "chord") {
            for (const list of Object.values(s.keys)) if (list.includes(name)) list.splice(list.indexOf(name), 1);
            s.shortcuts[a] = name;
            return;
          }
          const map = kind === "key" ? s.keys : s.pad;
          for (const other of ACTION_ORDER) {
            const list = map[other];
            for (let i = list.length - 1; i >= 0; i--) if (list[i] === name) list.splice(i, 1);
          }
          map[a].push(name);
          while (map[a].length > 4) map[a].shift();
        });
      },
    };
  };
  const listening = (kind, a) => capturing()?.kind === kind && capturing()?.action === a;
  const caps = (list, label) => (list.length ? list.map((n) => <span class="keycap">{label(n)}</span>) : <span class="muted">—</span>);
  const keyboard = createMemo(() => keyboardSVG(settings.keys, ACTION_COLORS, keyLabel));
  const controller = createMemo(() => padSVG(settings.pad, ACTION_COLORS));
  createEffect(() => [keyboard(), controller(), focus()], ([k, p, action]) => { highlight(k, action); highlight(p, action); });
  const kb = <div>{keyboard()}</div>;
  const pad = <div>{controller()}</div>;
  const legend = (
    <div class="legend">
      <For each={ACTION_ORDER}>
        {(a) => (
          <span class={{ on: !focus() || focus() === a }}>
            <i style={{ background: ACTION_COLORS[a] }} />
            {ACTION_LABELS[a]}
          </span>
        )}
      </For>
    </div>
  );
  const table = (
    <table class="t">
      <tbody>
        <tr>
          <th>Action</th>
          <th>Keyboard</th>
          <th>Controller</th>
          <Show when={!props.compact}><th /></Show>
        </tr>
        <For each={ACTION_ORDER}>
          {(a) => (
            <tr title={ACTION_LABELS[a]} data-find={`bind-${a}`} onMouseEnter={() => setHover(a)} onMouseLeave={() => setHover(null)}>
              <td style="white-space:nowrap">
                <span class="icon" style={{ background: ACTION_COLORS[a] }}>{ACTION_GLYPHS[a]}</span>
                {props.compact ? null : ACTION_LABELS[a]}
              </td>
              <td>
                <button class={{ bind: true, listening: listening("key", a) }} title="Click, then press a key to add it" onClick={() => capture("key", a)}>
                  {listening("key", a) ? "press a key…" : caps(settings.keys[a], keyLabel)}
                </button>
              </td>
              <td>
                <button class={{ bind: true, listening: listening("pad", a) }} title="Click, then press a controller button" onClick={() => capture("pad", a)}>
                  {listening("pad", a) ? "press a button…" : caps(settings.pad[a], (p) => PAD_LABEL[p] || p)}
                </button>
              </td>
              <Show when={!props.compact}>
                <td style="text-align:right">
                  <Btn kind="small ghost" onClick={() => app.update((s) => { s.keys[a] = []; s.pad[a] = []; })}>Clear</Btn>
                </td>
              </Show>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
  const reset = <span data-find="reset"><Btn kind="small" onClick={() => app.update((s) => resetKeys(s))}>Reset to defaults</Btn></span>;
  const shortcuts = (
    <Box title="Shortcuts">
      <For each={SHORTCUT_ORDER}>
        {(id) => (
          <Row label={SHORTCUT_LABELS[id]} find={`shortcut-${id}`} hint={{ search: "jump to a page or a setting, from anywhere", settings: "open and close the panel beside the board" }[id]}>
            <button class={{ bind: true, listening: listening("chord", id) }} title="Click, then press the keys together" onClick={() => capture("chord", id)}>
              {listening("chord", id) ? "press keys…" : caps(chordParts(settings.shortcuts[id], keyLabel), (k) => k)}
            </button>
          </Row>
        )}
      </For>
    </Box>
  );
  const hud = (
    <Box title="Input display">
      <Row label="Show" find="hud" hint="the buttons you press, beside the board in solo play and replays">
        <Seg labels={["Off", "On"]} current={settings.input_hud ? 1 : 0} onPick={(i) => app.set("input_hud", i === 1)} />
      </Row>
    </Box>
  );
  if (props.compact) {
    return (
      <>
        <Show when={touchOn()}><TouchControls app={app} /></Show>
        {hud}
        <Show when={!touchOn()}><TouchControls app={app} /></Show>
        {shortcuts}
        <Box title="Bindings">{table}<div class="bar">{reset}</div></Box>
        <Box title="Keyboard">{kb}</Box>
        <Box title="Controller">{pad}</Box>
        {legend}
      </>
    );
  }
  return (
    <>
      <Show when={touchOn()}><TouchControls app={app} /></Show>
      {hud}
      <Show when={!touchOn()}><TouchControls app={app} /></Show>
      {shortcuts}
      <Box title="Keyboard">{kb}</Box>
      <Box title="Controller">{pad}</Box>
      {legend}
      <Box title="Bindings">
        {table}
        <div class="bar">
          {reset}
          <span class="muted">Click a binding and press a key or button to add it; up to four each.</span>
        </div>
      </Box>
    </>
  );
}

export function ColdClear(props) {
  const app = props.app;
  const [params, setParams] = createSignal(JSON.parse(app.session.bot_params()));
  const fmtFor = (key, step) => (key === "node_limit" ? (v) => (v <= 0 ? "1M (max)" : `${+(v / 1000).toFixed(1)}k`) : (v) => (step < 1 ? Number(v).toFixed(step < 0.1 ? 2 : 1) : String(v)));
  return (
    <>
      <Box title="Pace">
        <Row label="Pace" find="pace" hint="turn-based: one piece for each of yours">
          <Seg labels={["Turn-based", "Real-time"]} current={settings.bot_turn_based ? 0 : 1} onPick={(i) => app.set("bot_turn_based", i === 0)} />
        </Row>
        <Row label="Speed" find="speed" hint="when real-time">
          <Stepper label="Speed" value={settings.bot_pps} lo={0.2} hi={10} max={100} step={0.1} fmt={(v) => `${v.toFixed(1)} pps`} onChange={(v) => app.set("bot_pps", v)} />
        </Row>
        <Row label="Think" find="think" hint="pause before each move">
          <Stepper label="Think" value={settings.bot_think} lo={0} hi={5000} max={60000} step={50} fmt={(v) => `${v} ms`} onChange={(v) => app.set("bot_think", v)} />
        </Row>
      </Box>
      <Box title="Engine weights">
        <For each={BOT_PARAMS}>
          {([key, label, lo, hi, step, hint]) => (
            <Row label={label} hint={hint} find={`bot-${key}`}>
              <Stepper
                label={label} value={params()[key]} lo={lo} hi={hi} step={step} min={lo < 0 ? -1000 : 0} max={key === "node_limit" ? 1000000 : 1000} words={key === "node_limit" ? { max: 0, "1m (max)": 0 } : undefined} ladder={key === "node_limit" ? NODE_LADDER : null} fmt={fmtFor(key, step)}
                onChange={(v) => {
                  app.session.set_bot_param(key, v);
                  app.update((s) => { s.bot_params[key] = v; });
                }}
              />
            </Row>
          )}
        </For>
        <div class="bar">
          <Btn kind="small" onClick={() => {
            app.session.reset_bot_params();
            app.update((s) => { s.bot_params = {}; });
            setParams(JSON.parse(app.session.bot_params()));
          }}>Reset engine</Btn>
        </div>
      </Box>
    </>
  );
}

export function Sound(props) {
  const app = props.app;
  const voices = JSON.parse(app.wasm.sound_voices());
  const [packs, setPacks] = createSignal(null);
  const loadPacks = () => files.keys("sounds").then(setPacks);
  onSettled(() => { loadPacks(); });
  let packInput;
  return (
    <Box title="Sound">
      <Row label="Volume" find="volume">
        <Stepper label="Volume" value={settings.volume} lo={0} hi={100} max={100} step={5} words={{ muted: 0, mute: 0 }} fmt={(v) => (v ? `${v}%` : "muted")}
          onChange={(v) => { app.set("volume", v); app.audio.unlock(); app.audio.setVolume(v); app.audio.play("rotate"); }} />
      </Row>
      <Row label="Voice" find="voice" hint="built-in synthesized sounds">
        <Seg labels={voices} current={voices.indexOf(settings.voice)}
          onPick={(i) => { app.set("voice", voices[i]); app.audio.setVoice(); app.audio.unlock(); app.audio.play("line_clear", 4); }} />
      </Row>
      <Row label="Pack" find="pack" hint="files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…">
        <span>
          <Show when={packs()}>
            <Seg labels={["None", ...packs()]} current={packs().indexOf(settings.pack) + 1}
              onPick={async (i) => {
                const names = packs();
                app.set("pack", i === 0 ? "" : names[i - 1]);
                await app.audio.loadPack(settings.pack);
                app.audio.play("line_clear", 4);
              }} />
          </Show>
        </span>
      </Row>
      <div class="bar">
        <Btn kind="small" onClick={() => packInput.click()}>Import sound files</Btn>
        <input ref={packInput} type="file" accept="audio/*,.ogg,.wav,.mp3" multiple hidden onChange={async (ev) => {
          const out = {};
          for (const f of ev.target.files) out[f.name] = await f.arrayBuffer();
          const name = prompt("Name this sound pack", "my pack") || "pack";
          await files.put("sounds", name, out);
          app.set("pack", name);
          await app.audio.loadPack(name);
          loadPacks();
        }} />
      </div>
    </Box>
  );
}

function SkinCard(props) {
  const app = props.app;
  const current = () => settings.skin === props.choice.id;
  const draw = (canvas) => {
    props.choice.load().then((sk) => {
      if (!sk) return;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#1b1d21";
      ctx.fillRect(0, 0, 360, 150);
      const size = 30;
      drawPiece(ctx, app.wasm.piece_cells(6), 6, 20, 22, size, sk);
      drawBlock(ctx, 20 + 5 * size, 22 + size, size, size, 6, sk, true);
      drawBlock(ctx, 20 + 6 * size, 22 + size, size, size, 6, sk, true);
      for (let k = 1; k <= 8; k++) drawBlock(ctx, 20 + (k - 1) * 40, 100, 36, 36, k, sk);
    });
  };
  return (
    <button class={{ skin: true, current: current() }} onClick={async () => { app.set("skin", props.choice.id); await app.loadSkin(); }}>
      <canvas width="360" height="150" ref={draw} />
      <div class="name">
        <span>{props.choice.name}</span>
        <Show when={current()}>
          <span class="mono" style="font-size:11px">■ IN USE</span>
        </Show>
      </div>
    </button>
  );
}

export function Skins(props) {
  const app = props.app;
  const [choices, setChoices] = createSignal([]);
  const load = () => app.skinChoices().then(setChoices);
  onSettled(() => { load(); });
  let skinInput;
  return (
    <>
    <Box title="Effects">
      <Row label="Board shake" find="shake" hint="on clears, spins and incoming garbage">
        <Seg labels={["Off", "On"]} current={settings.shake ? 1 : 0} onPick={(i) => app.set("shake", i === 1)} />
      </Row>
      <Row label="Clear effects" find="effects" hint="pixel bursts on clears and spins">
        <Seg labels={["Off", "On"]} current={settings.effects ? 1 : 0} onPick={(i) => app.set("effects", i === 1)} />
      </Row>
    </Box>
    <Box title="Skin" find="skin">
      <div class="skins">
        <For each={choices()} keyed={(c) => c.id}>
          {(c) => <SkinCard app={app} choice={c()} />}
        </For>
      </div>
      <div class="bar">
        <Btn kind="small" onClick={() => skinInput.click()}>Import image skin</Btn>
        <input ref={skinInput} type="file" accept="image/*" hidden onChange={async (ev) => {
          const f = ev.target.files[0];
          if (!f) return;
          await files.put("skins", f.name, await f.arrayBuffer());
          app.set("skin", `file:${f.name}`);
          await app.loadSkin();
          load();
        }} />
        <span class="muted" style="font-size:13px">Jstris (9:1) or TETR.IO legacy (372×30) strips</span>
      </div>
    </Box>
    </>
  );
}

