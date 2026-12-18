import { For, Match, Show, Switch } from "solid-js";
import { Icon, Seg, Stepper, Swatches } from "./widgets.jsx";

export function Act(props) {
  const a = () => props.act;
  return (
    <button class={{ go: true, quiet: !!a().quiet, on: !!a().on, off: !!a().off }} aria-disabled={a().off ? "true" : undefined} onClick={() => !a().off && a().run()}>
      <Show when={a().icon}><Icon name={a().icon} /></Show>
      <span>{a().label}</span>
      <Show when={props.enter && !a().on}><kbd>Enter</kbd></Show>
    </button>
  );
}

function Ask(props) {
  const c = () => props.control;
  let input;
  const send = () => {
    c().act?.run(input.value);
    if (c().act?.clear) input.value = "";
  };
  return (
    <>
      <label class="ask" data-group="">
        <input
          type="text" spellcheck={false} autocomplete="off" placeholder={c().placeholder} maxlength={c().maxlength} aria-label={props.label}
          ref={(el) => { input = el; el.value = c().value() ?? ""; }}
          onInput={(e) => c().set(e.currentTarget.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.isComposing) { if (c().act) send(); else { input.blur(); props.done?.(); } } }}
        />
      </label>
      <Show when={c().act}><Act act={{ label: c().act.label, run: send }} /></Show>
    </>
  );
}

/** Works the selected item: see scenes.jsx for what a control can be. */
export function Control(props) {
  const c = () => props.item.control;
  return (
    <Switch>
      <Match when={c().type === "acts"}>
        <For each={c().acts()} keyed={false}>{(act) => <Act act={act()} enter={props.enter()?.label === act().label} />}</For>
      </Match>
      <Match when={c().type === "pick"}>
        <Seg labels={c().labels()} current={c().current()} onPick={(i) => c().pick(i)} />
      </Match>
      <Match when={c().type === "swatch"}>
        <Swatches label={props.item.label} colors={c().colors} current={c().current()} onPick={(hex) => c().pick(hex)} onTry={(hex) => c().try?.(hex)} />
      </Match>
      <Match when={c().type === "step"}>
        <Stepper label={c().label} value={c().value()} lo={c().lo} hi={c().hi} min={c().min} max={c().max} step={c().step} ladder={c().ladder} words={c().words} fmt={c().fmt} done={props.done} onChange={(v) => c().onChange(v)} />
      </Match>
      <Match when={c().type === "text"}><Ask control={c()} label={props.item.label} done={props.done} /></Match>
      <Match when={c().type === "none"}><p class="say">{c().text}</p></Match>
    </Switch>
  );
}
