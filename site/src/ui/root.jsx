import { createEffect, createMemo, For, Match, Show, Switch } from "solid-js";
import { TABS } from "../modes.js";
import { base, go, route } from "../router.js";
import { playing, resumable, searchOpen } from "../state.js";
import { Home } from "./home.jsx";
import { Lan } from "./lan.jsx";
import { About, Replays, Scoring, Settings } from "./pages.jsx";
import { Search } from "./search.jsx";
import { Stage } from "./stage.jsx";
import { Chord, Icon } from "./widgets.jsx";

function focusFirst() {
  const first = document.getElementById("page").querySelector(".card.on, .mode, button, [tabindex='0'], input");
  first?.focus({ preventScroll: true });
}

export function Root(props) {
  const app = props.app;
  const version = JSON.parse(app.wasm.about_info()).version;
  const page = createMemo(() => (playing() ? null : route().page));
  createEffect(() => route().page === "", (on) => { document.body.classList.toggle("console-on", on); });
  createEffect(() => playing(), (on) => { document.body.classList.toggle("in-game", on); });
  createEffect(page, (p) => {
    if (p === null) return;
    window.scrollTo(0, 0);
    focusFirst();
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
