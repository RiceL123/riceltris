import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { LiveBoard } from "../live.js";
import { settings, capturing } from "../state.js";
import { keyLabel } from "./widgets.jsx";

const STATS_MS = 250;

function fit(canvas, board) {
  const r = canvas.getBoundingClientRect();
  const dpr = devicePixelRatio || 1;
  const w = Math.max(1, Math.round(r.width * dpr));
  const h = Math.max(1, Math.round(r.height * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    board?.draw(performance.now());
  }
}

export function Tryout(props) {
  const app = props.app;
  const bot = () => props.kind === "bot";
  const [focused, setFocused] = createSignal(false);
  const [stats, setStats] = createSignal(null);
  let canvas, board;

  onSettled(() => {
    let statsAt = 0;
    let danger = false;
    const onFrame = (b) => {
      if (b.kind === "zen") {
        const heard = new Set();
        for (const ev of JSON.parse(b.s.events())) {
          if (ev.cue && !heard.has(ev.cue + ev.variant)) {
            heard.add(ev.cue + ev.variant);
            app.audio.play(ev.cue, ev.variant);
          }
        }
      } else b.s.bot_events();
      const now = performance.now();
      if (now - statsAt < STATS_MS) return;
      statsAt = now;
      const st = b.stats();
      if (b.kind === "zen" && st.danger && !danger) app.audio.play("danger");
      danger = !!st.danger;
      setStats(st);
    };
    fit(canvas);
    board = new LiveBoard(app, canvas, props.kind, { queue: true, onFrame, paused: () => !bot() && !focused() });
    const ro = new ResizeObserver(() => fit(canvas, board));
    ro.observe(canvas);
    const release = () => board.releaseAll();
    addEventListener("blur", release);
    return () => {
      ro.disconnect();
      removeEventListener("blur", release);
      board.stop();
      board = null;
    };
  });

  createEffect(() => [settings.das, settings.arr, settings.sdf], () => { board?.configure(); });

  createEffect(() => settings.randomizer, () => { board?.restart(); });

  let timer;
  let primed = false;
  createEffect(
    () => (bot() ? [settings.bot_pps, settings.bot_think, JSON.stringify(settings.bot_params)] : null),
    (v) => {
      if (!v) return;
      if (!primed) { primed = true; return; }
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (!board) return;
        board.configure();
        board.restart();
        setStats(board.stats());
      }, 300);
      return () => clearTimeout(timer);
    },
  );

  const keyHandler = (pressed) => (e) => {
    if (bot() || !board || capturing() || app.input.capture) return;
    if (pressed && e.code === "Escape") {
      canvas.blur();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.code === "Tab" && !app.input.bound(e.code)) return;
    app.audio.unlock();
    if (pressed && e.repeat) {
      if (app.input.bound(e.code)) { e.preventDefault(); e.stopPropagation(); }
      return;
    }
    if (board.input(e.code, pressed)) {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  const restartKey = () => (settings.keys.restart || [])[0];
  const fixed = (v, n = 2) => (typeof v === "number" ? v.toFixed(n) : "–");

  return (
    <section class={{ tryout: true, bot: bot(), focused: focused() }}>
      <span class="title">{bot() ? "Cold Clear, live" : "Try it"}</span>
      <div class="well">
        <canvas
          ref={canvas}
          tabindex={bot() ? -1 : 0}
          aria-label={bot() ? "Cold Clear playing with these settings" : "Practice board, focus it to play"}
          onFocus={() => { setFocused(true); app.audio.unlock(); }}
          onBlur={() => { setFocused(false); board?.releaseAll(); }}
          onPointerDown={() => { if (!bot()) canvas.focus(); }}
          onKeyDown={keyHandler(true)}
          onKeyUp={keyHandler(false)}
        />
        <Show when={!bot() && !focused()}>
          <button class="hint" tabindex="-1" onClick={() => canvas.focus()}>Click to play</button>
        </Show>
      </div>
      <div class="readout">
        <Show
          when={bot()}
          fallback={
            <>
              <span><b>{fixed(stats()?.pps)}</b> PPS</span>
              <span><b>{stats()?.pieces ?? 0}</b> pieces</span>
              <span class="muted">{focused() ? `Esc to leave${restartKey() ? ` · ${keyLabel(restartKey())} to restart` : ""}` : "Uses your keys and handling"}</span>
            </>
          }
        >
          <span><b>{fixed(stats()?.pps)}</b> PPS</span>
          <span><b>{stats()?.pieces ?? 0}</b> pieces</span>
          <span class="muted">{`target ${settings.bot_pps.toFixed(1)} · think ${settings.bot_think} ms`}</span>
        </Show>
      </div>
    </section>
  );
}
