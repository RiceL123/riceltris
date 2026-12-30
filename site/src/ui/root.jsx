import { createEffect, createMemo, onSettled, Show } from "solid-js";
import { gameBehind, playing } from "../state.js";
import { route } from "../router.js";
import { Home, sceneKey } from "./home.jsx";
import { Stage } from "./stage.jsx";
import { VolumeNote } from "./volume.jsx";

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

function focusPage(spot) {
  // A page can have something of its own to start at, as the search has its field.
  const start = pageEl().querySelector("[data-first]");
  if (start) {
    start.focus({ preventScroll: true });
    return;
  }
  if (spot && focusSpot(spot)) return;
  // A list such as the replays fills in late: wait for it, unless the focus has moved on by then.
  const first = document.activeElement;
  const until = performance.now() + LIST_WAIT_MS;
  const retry = () => {
    if (document.activeElement !== first) return;
    if (spot && focusSpot(spot)) return;
    if (selectedCard() && !spot) selectedCard().focus({ preventScroll: true });
    else if (performance.now() < until) requestAnimationFrame(retry);
    else selectedCard()?.focus({ preventScroll: true });
  };
  retry();
}

export function Root(props) {
  const app = props.app;
  const page = createMemo(() => (playing() ? null : sceneKey()));
  createEffect(() => playing(), (on) => { document.body.classList.toggle("in-game", on); });
  createEffect(() => gameBehind() && !playing(), (on) => { document.body.classList.toggle("over-game", on); });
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
    if (shown === "search") app.leftSearch(route().page);
    // Settings opened from a game go back to it, until another page of the menu is opened.
    if (!["settings", "search"].includes(route().page)) app.leftSettings();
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
      <main id="page">
        <Show when={page() !== null}><Home app={app} /></Show>
      </main>
      <Stage app={app} />
      <VolumeNote />
    </>
  );
}
