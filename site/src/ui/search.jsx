import { createMemo, createSignal, For, onSettled, Show, untrack } from "solid-js";
import { find, searchItems } from "../search.js";
import { Icon } from "./widgets.jsx";

export function Search(props) {
  const app = props.app;
  const items = untrack(() => searchItems(app));
  const [query, setQuery] = createSignal("");
  const [active, setActive] = createSignal(0);
  const hits = createMemo(() => find(items, query()));
  let dialog, input, list;
  const from = document.activeElement;

  const close = () => {
    app.closeSearch();
    if (from?.isConnected && from !== document.body) from.focus({ preventScroll: true });
  };
  const choose = (i) => {
    const hit = hits()[i];
    if (!hit) return;
    app.closeSearch();
    hit.run();
  };
  const move = (d) => {
    const n = hits().length;
    if (!n) return;
    const i = (active() + d + n) % n;
    setActive(i);
    list.children[i]?.scrollIntoView({ block: "nearest" });
  };

  onSettled(() => {
    dialog.showModal();
    input.focus();
    app.searchApi = {
      pad: (name) => {
        if (name === "b12" || name === "a1-") move(-1);
        else if (name === "b13" || name === "a1+") move(1);
        else if (name === "b0") choose(active());
        else if (name === "b1" || name === "b9") close();
      },
    };
    return () => { app.searchApi = null; };
  });

  return (
    <dialog
      id="search" ref={dialog} aria-label="Search pages and settings"
      onCancel={(e) => { e.preventDefault(); close(); }}
      onPointerDown={(e) => { if (e.target === dialog) close(); }}
    >
      <div class="panel">
        <label class="ask">
          <Icon name="search" />
          <input
            ref={input} type="text" role="combobox" aria-expanded="true" aria-controls="search-list" aria-autocomplete="list"
            aria-activedescendant={hits().length ? `search-${active()}` : undefined} aria-label="Search pages and settings"
            placeholder="Search pages and settings" autocomplete="off" spellcheck={false}
            value={query()}
            onInput={(e) => { setQuery(e.currentTarget.value); setActive(0); list.scrollTop = 0; }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") { move(e.key === "ArrowDown" ? 1 : -1); e.preventDefault(); }
              if (e.key === "Enter" && !e.isComposing) { choose(active()); e.preventDefault(); }
            }}
          />
          <kbd>Esc</kbd>
        </label>
        <ul id="search-list" role="listbox" aria-label="Results" ref={list}>
          <For each={hits()}>
            {(hit, i) => (
              <li id={`search-${i()}`} role="option" aria-selected={active() === i() ? "true" : "false"} class={{ on: active() === i() }}
                onPointerMove={() => setActive(i())} onClick={() => choose(i())}>
                <b>{hit.label}</b>
                <span class="path">{hit.path}</span>
                <span class="value">{hit.value ?? ""}</span>
              </li>
            )}
          </For>
        </ul>
        <Show when={!hits().length}>
          <p class="none">Nothing matches “{query().trim()}”.</p>
        </Show>
      </div>
    </dialog>
  );
}
