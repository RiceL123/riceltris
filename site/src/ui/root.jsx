import { createEffect, createMemo, For, Match, onSettled, Show, Switch } from "solid-js";
import { TABS } from "../modes.js";
import { base, go, route } from "../router.js";
import { playing, resumable, searchOpen } from "../state.js";
import { Home } from "./home.jsx";
import { Lan } from "./lan.jsx";
import { About, Replays, Scoring, Settings } from "./pages.jsx";
import { Search } from "./search.jsx";
import { Stage } from "./stage.jsx";
import { Chord, Icon } from "./widgets.jsx";

const STOPS = "button, [tabindex='0'], a[href], input, textarea";
const LIST_WAIT_MS = 1000;

const pageEl = () => document.getElementById("page");
const selectedCard = () => pageEl().querySelector(".card.on");

// Where the last used control sits on its page, which is built anew on every visit.
function spotOf(target) {
  const el = target.closest?.(STOPS);
  const all = [...pageEl().querySelectorAll(STOPS)];
  const i = all.indexOf(el);
  return i < 0 ? null : { i, n: all.length, card: el.classList.contains("card"), y: scrollY };
}

function focusSpot(spot) {
  const all = pageEl().querySelectorAll(STOPS);
  const el = spot.card ? selectedCard() : all.length === spot.n ? all[spot.i] : null;
  if (!el) return false;
  el.focus({ preventScroll: true });
  if (document.activeElement !== el) return false;
  window.scrollTo(0, spot.y);
  return true;
}

// Not a text field, which would take Esc and the other keys, nor a choice that Enter would change.
const firstStop = () => selectedCard() ?? pageEl().querySelector("button:not(.seg button), [tabindex='0']") ?? pageEl().querySelector("button, input");

function focusPage(spot) {
  if (spot && focusSpot(spot)) return;
  firstStop()?.focus({ preventScroll: true });
  if (!spot) return;
  // A list such as the replays fills in late: wait for it, unless the focus has moved on by then.
  const first = document.activeElement;
  const until = performance.now() + LIST_WAIT_MS;
  const retry = () => {
    if (document.activeElement !== first || performance.now() > until || focusSpot(spot)) return;
    requestAnimationFrame(retry);
  };
  requestAnimationFrame(retry);
}

export function Root(props) {
  const app = props.app;
  const version = JSON.parse(app.wasm.about_info()).version;
  const page = createMemo(() => (playing() ? null : route().page));
  createEffect(() => route().page === "", (on) => { document.body.classList.toggle("console-on", on); });
  createEffect(() => playing(), (on) => { document.body.classList.toggle("in-game", on); });
  // The menu, and the page a game was started from, take the focus back to the control that was used there.
  const spots = {};
  let shown = null;
  let launchedFrom = null;
  createEffect(page, (p) => {
    if (p === null) {
      launchedFrom = shown;
      shown = null;
      return;
    }
    const back = p === "" || (shown === null && p === launchedFrom);
    shown = p;
    window.scrollTo(0, 0);
    focusPage(back ? spots[p] : null);
  });
  onSettled(() => {
    const note = (e) => {
      const spot = shown !== null && spotOf(e.target);
      if (spot) spots[shown] = spot;
    };
    const el = pageEl();
    el.addEventListener("focusin", note, true);
    el.addEventListener("click", note, true);
    return () => {
      el.removeEventListener("focusin", note, true);
      el.removeEventListener("click", note, true);
    };
  });
  return (
    <>
      <header id="top" inert={playing()}>
        <a id="logo" href={base} aria-label="riceltris" onClick={(e) => { e.preventDefault(); app.openMenu(""); }}>
          <span class="mark" aria-hidden="true"><i /><i /><i /><i /></span>
          <span class="word">RICELTRIS</span>
          <span class="build" id="build">{`v${version}`}</span>
        </a>
        <nav id="nav">
          <For each={TABS}>
            {([id, tab, label]) => (
              <button data-tab={tab} class={{ active: route().page === id }} onClick={() => go(id)}>
                {label}
              </button>
            )}
          </For>
        </nav>
        <button id="find" title="Search pages and settings" onClick={() => app.openSearch()}><Icon name="search" /><Chord id="search" /></button>
        <button id="resume" class="btn primary" hidden={!resumable()} onClick={() => app.resume()}>Resume</button>
      </header>
      <main id="page">
        <Switch>
          <Match when={page() === ""}><Home app={app} /></Match>
          <Match when={page() === "lan"}><Lan app={app} /></Match>
          <Match when={page() === "replays"}><Replays app={app} /></Match>
          <Match when={page() === "scoring"}><Scoring app={app} /></Match>
          <Match when={page() === "settings"}><Settings app={app} /></Match>
          <Match when={page() === "about"}><About app={app} /></Match>
        </Switch>
      </main>
      <Stage app={app} />
      <Show when={searchOpen()}>
        <Search app={app} />
      </Show>
    </>
  );
}
