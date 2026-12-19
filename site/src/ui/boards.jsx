import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import { Showcase } from "../console.js";
import { highlight, keyboardSVG, padSVG } from "../devices.js";
import { ACTION_COLORS } from "../game.js";
import { Lesson } from "../lesson.js";
import { LiveBoard } from "../live.js";
import { RANDOMIZERS } from "../modes.js";
import { capturing, settings, skin } from "../state.js";
import { SDF_INSTANT } from "../store.js";
import { keyLabel } from "./widgets.jsx";

const STATS_MS = 250;
const NOTE_MS = 1600;
const KINDS = { I: 1, J: 2, L: 3, O: 4, S: 5, T: 6, Z: 7, G: 8 };
const STACK = [
  "...Z...LL.",
  "..ZZ.SS.L.",
  "OOZTSSSSL.",
  "OOLTTSSOO.",
  "LLLTOOJOO.",
  "IIIIOOJJJ.",
  "GGGGGG.GGG",
].map((r) => [...r].map((c) => KINDS[c] || 0));

const ms = (v) => (v ? `${v} ms` : "instant");

// The tilt stretches what is measured on screen, so only the height says how big the board is drawn.
function fit(canvas, board) {
  const { clientWidth, clientHeight } = canvas;
  if (!clientHeight) return;
  const k = (canvas.getBoundingClientRect().height / clientHeight) * (devicePixelRatio || 1);
  const w = Math.max(1, Math.round(clientWidth * k));
  const h = Math.max(1, Math.round(clientHeight * k));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    board?.draw(performance.now());
  }
}

/** A board that plays with the settings as they are now: yours ("zen", once it has the focus) or Cold Clear's ("bot"). */
export function TryBoard(props) {
  const { app, ui } = props;
  const bot = () => props.kind === "bot";
  const [note, setNote] = createSignal(null);
  let canvas, board, noteTimer;

  const announce = (text) => {
    clearTimeout(noteTimer);
    setNote({ text });
    noteTimer = setTimeout(() => setNote(null), NOTE_MS);
  };

  const watch = (read, describe) => {
    let prev;
    let primed = false;
    createEffect(read, (v) => {
      if (primed && v !== prev) announce(describe(v));
      primed = true;
      prev = v;
    });
  };

  onSettled(() => {
    let statsAt = 0;
    let danger = false;
    const onFrame = (b, resting) => {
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
      if (now - statsAt < STATS_MS && !resting) return;
      statsAt = now;
      const st = b.stats();
      if (b.kind === "zen" && st.danger && !danger) app.audio.play("danger");
      danger = !!st.danger;
      ui.setStats({ pps: st.pps, pieces: st.pieces });
    };
    const onRestart = (b) => { if (b.kind === "zen") b.paint(STACK); };
    fit(canvas);
    board = new LiveBoard(app, canvas, props.kind, { queue: true, spawn: true, onFrame, onRestart, paused: () => !bot() && !ui.trying(), hud: props.hud && (() => settings.input_hud) });
    const refit = () => fit(canvas, board);
    const ro = new ResizeObserver(refit);
    ro.observe(canvas);
    const release = () => board.releaseAll();
    const wake = () => board.wake();
    addEventListener("resize", refit);
    addEventListener("blur", release);
    document.fonts.addEventListener("loadingdone", wake);
    if (!bot()) ui.setPlay(() => canvas.focus({ preventScroll: true }));
    return () => {
      ro.disconnect();
      removeEventListener("resize", refit);
      removeEventListener("blur", release);
      document.fonts.removeEventListener("loadingdone", wake);
      board.stop();
      board = null;
      clearTimeout(noteTimer);
      ui.setPlay(null);
      ui.setTrying(false);
      ui.setStats(null);
    };
  });

  watch(() => settings.das, (v) => `DAS ${v} ms applied`);
  watch(() => settings.arr, (v) => `ARR ${ms(v)} applied`);
  watch(() => settings.sdf, (v) => `SDF ${v >= SDF_INSTANT ? "instant" : `${v}×`} applied`);
  watch(() => settings.randomizer, (v) => `${RANDOMIZERS[v] ?? "Piece order"} applied, board reset`);
  watch(() => (bot() ? JSON.stringify([settings.bot_pps, settings.bot_think, settings.bot_params]) : ""), () => "Restarted with new settings");

  createEffect(() => [ui.trying(), skin(), settings.input_hud], () => { board?.wake(); });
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
        board?.configure();
        board?.restart();
      }, 300);
      return () => clearTimeout(timer);
    },
  );

  const keyHandler = (pressed) => (e) => {
    if (bot() || !board || capturing() || app.input.capture) return;
    if (pressed && e.code === "Escape") {
      canvas.blur();
      ui.toList();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.code === "Tab" && !app.input.bound(e.code)) return;
    app.audio.unlock();
    // The board has the keys until Esc: the menu around it must not move on the same ones.
    e.stopPropagation();
    if (pressed && e.repeat ? app.input.bound(e.code) : board.input(e.code, pressed)) e.preventDefault();
  };

  return (
    <div class={{ try: true, bot: bot(), trying: ui.trying() }} data-group="centre">
      <canvas
        ref={(el) => {
          canvas = el;
          // Bound here and not through Solid, which listens on the document, where it is too late to stop the key.
          el.addEventListener("keydown", keyHandler(true));
          el.addEventListener("keyup", keyHandler(false));
        }}
        tabindex={bot() ? undefined : 0}
        aria-label={bot() ? "Cold Clear playing with these settings" : "Practice board, click it to play"}
        onFocus={() => { ui.setTrying(true); app.audio.unlock(); }}
        onBlur={() => { ui.setTrying(false); board?.releaseAll(); }}
      />
      <Show when={note()} keyed>
        {(n) => <span class="note" role="status">{n.text}</span>}
      </Show>
    </div>
  );
}

/** A board that plays itself, in `skin` or the one in use. */
export function DemoBoard(props) {
  let canvas;
  let demo = null;
  createEffect(() => props.skin ?? skin(), (sk) => {
    demo ??= new Showcase(canvas, sk);
    demo.skin = sk;
    demo.draw();
  });
  onSettled(() => () => demo?.stop());
  return <div class="rich"><canvas width="864" height="1200" ref={canvas} /></div>;
}

export function ReplayBoard(props) {
  let canvas;
  createEffect(() => [props.text, skin()], ([text]) => {
    if (!text) return;
    const board = new LiveBoard(props.app, canvas, "replay", { text, queue: "right" });
    return () => board.stop();
  });
  return <div class="rich"><canvas width="864" height="1200" ref={canvas} /></div>;
}

/** Your board making the clear called `name`, and another getting the `sent` lines it is worth. */
export function LessonBoards(props) {
  let mine, theirs;
  let lesson = null;
  createEffect(() => [props.name, props.sent, skin()], ([name, sent, sk]) => {
    lesson ??= new Lesson(mine, theirs, sk);
    lesson.skin = sk;
    lesson.show(name, sent);
  });
  onSettled(() => () => lesson?.stop());
  return (
    <div class="pair">
      <div class="bslot"><canvas width="400" height="800" ref={mine} /><span class="btag">You</span></div>
      <b class={{ sent: true, none: !props.sent }}>{props.sent ? `+${props.sent}` : "0"}<small>{props.sent === 1 ? "line" : "lines"}</small></b>
      <div class="bslot"><canvas width="400" height="800" ref={theirs} /><span class="btag cc">Opponent</span></div>
    </div>
  );
}

/** The keyboard and the controller with what each key does; everything but `action` is dimmed. */
export function Devices(props) {
  const keyboard = createMemo(() => keyboardSVG(settings.keys, ACTION_COLORS, keyLabel));
  const controller = createMemo(() => padSVG(settings.pad, ACTION_COLORS));
  createEffect(() => [keyboard(), controller(), props.action], ([k, p, action]) => { highlight(k, action); highlight(p, action); });
  return <div class="devices"><div>{keyboard()}</div><div>{controller()}</div></div>;
}
