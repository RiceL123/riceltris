import { createMemo, createSignal, Match, onSettled, Show, Switch, untrack } from "solid-js";
import { patchSoon, route } from "../router.js";
import { find, searchIndex } from "../search.js";
import { touchOn } from "../state.js";
import { DemoBoard, Devices, LessonBoards } from "./boards.jsx";
import { Act } from "./under.jsx";
import { Icon } from "./widgets.jsx";

const WIDE = 740;
const read = (v) => (typeof v === "function" ? v() : v);

// What a result is: the picture its own page has of it where that is only a picture, or a board beside its value.
function Result(props) {
  const of = (page) => (props.item?.page === page ? props.item.item : null);
  const action = () => of("controls")?.action;
  const lesson = () => (of("scoring")?.id === "combo" ? null : of("scoring"));
  return (
    <Switch fallback={<div class="nothing"><Icon name="search" /><p>{`Nothing matches “${props.query.trim()}”.`}</p></div>}>
      <Match when={action()}><Devices action={action()} /></Match>
      <Match when={lesson()}><LessonBoards name={lesson()?.id} sent={lesson()?.sent} /></Match>
      <Match when={props.item}>
        <div class="pair">
          <DemoBoard skin={props.item.item?.skin} />
          <div class="readout">
            <Icon name={props.item.icon} />
            <Show when={read(props.item.value)}>{(v) => <b>{v()}</b>}</Show>
          </div>
        </div>
      </Match>
    </Switch>
  );
}

// The field the results follow. It keeps the focus while the arrows go through them. A controller's buttons come to
// it as keys too (data-keys), but made-up ones: its Space is the button that presses things, and types nothing.
function Field(props) {
  let field;
  const keydown = (e) => {
    // Until it is done, what an input method is composing has the keys.
    if (e.isComposing) { e.stopPropagation(); return; }
    const d = { ArrowUp: -1, ArrowDown: 1 }[e.code];
    if (d) props.step(d);
    else if (["Enter", "NumpadEnter"].includes(e.code) || (e.code === "Space" && !e.isTrusted)) {
      if (!e.repeat) props.act?.run();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  onSettled(() => { field.setSelectionRange(field.value.length, field.value.length); });
  return (
    <>
      <label class="ask" data-group="">
        <Icon name="search" />
        <input
          type="text" data-first="" data-keys="" aria-label="Search pages and settings" placeholder="Type to search" autocomplete="off" autocapitalize="off" spellcheck={false} enterkeyhint="go"
          ref={(el) => { field = el; el.value = untrack(() => props.query); el.addEventListener("keydown", keydown); }}
          onInput={(e) => props.onInput(e.currentTarget.value)}
        />
      </label>
      <Show when={props.act}><Act act={props.act} enter={true} /></Show>
      <span class="unseen" role="status">{props.said}</span>
    </>
  );
}

export function searchScene(app, ui, build) {
  const [query, setQuery] = createSignal(untrack(() => route().query.q ?? ""));
  const index = createMemo(searchIndex(app, build, ui.open));
  const items = createMemo(() => find(index(), query()).map((hit) => ({
    ...hit,
    hint: () => [hit.page && hit.path, read(hit.hint)].filter(Boolean).join(" · "),
    prompt: () => `${touchOn() ? "Tap" : "Enter or click"} to ${hit.verb.toLowerCase()}`,
    control: { type: "acts", acts: () => [{ label: hit.verb, run: hit.run }] },
  })));
  const ask = (text) => {
    setQuery(text);
    patchSoon({ q: text });
    ui.first();
  };
  const said = (item) => (item ? `${item.label}, ${item.path}, ${items().indexOf(item) + 1} of ${items().length}` : "No results");
  return {
    width: WIDE, items, title: "Search", long: true, passing: true, leave: () => app.closeSearch(),
    View: (props) => <Result item={props.item} query={query()} />,
    Bar: (props) => <Field query={query()} onInput={ask} step={ui.step} act={props.item?.control.acts()[0]} said={said(props.item)} />,
  };
}
