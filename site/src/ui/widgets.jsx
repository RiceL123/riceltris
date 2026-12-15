import { createSignal, For, Show } from "solid-js";
import { ICONS } from "../console.js";

export function Icon(props) {
  return (
    <svg viewBox="0 0 32 32" class={props.class ?? "ico"} aria-hidden="true">
      <path d={ICONS[props.name]} />
    </svg>
  );
}

export function Box(props) {
  return (
    <section class={["box", props.class]}>
      <Show when={props.title}>
        <span class="title">{props.title}</span>
      </Show>
      {props.children}
    </section>
  );
}

const BTN_CLASS = { accent: "btn primary", danger: "btn danger", "": "btn" };

export function Btn(props) {
  return (
    <button class={BTN_CLASS[props.kind ?? ""] ?? ["btn", props.kind]} onClick={(e) => props.onClick(e)}>
      {props.children}
    </button>
  );
}

export function Seg(props) {
  return (
    <span class="seg">
      <For each={props.labels}>
        {(label, i) => (
          <button class={{ on: i() === props.current }} onClick={() => props.onPick(i())}>
            {label}
          </button>
        )}
      </For>
    </span>
  );
}

export function Row(props) {
  return (
    <div class="row">
      <label>{props.label}</label>
      {props.children}
      <span class="hint">{props.hint ?? ""}</span>
    </div>
  );
}

export function Head(props) {
  return (
    <header class="head">
      <div class="kicker">
        <span class="idx">{props.idx}</span>
        <span>{props.section}</span>
        <span class="rule" />
        <span>RCL/TRS</span>
      </div>
      <h1>{props.title}</h1>
      <Show when={props.lede}>
        <p class="lede">{props.lede}</p>
      </Show>
    </header>
  );
}

export function Stepper(props) {
  const [value, setValue] = createSignal(() => props.value);
  const fmt = (v) => (props.fmt ? props.fmt(v) : String(v));
  const nudge = (d) => {
    let v = value();
    if (props.ladder) {
      let i = 0;
      props.ladder.forEach((x, j) => { if (x <= v + 1e-6) i = j; });
      v = props.ladder[Math.max(0, Math.min(props.ladder.length - 1, i + d))];
    } else {
      const step = props.step ?? 1;
      v = Math.max(props.lo, Math.min(props.hi, Math.round((v + d * step) / step) * step));
      v = Number(v.toFixed(4));
    }
    setValue(v);
    props.onChange(v);
  };
  return (
    <span
      class="stepper"
      tabindex="0"
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") { nudge(-1); e.preventDefault(); }
        if (e.key === "ArrowRight") { nudge(1); e.preventDefault(); }
      }}
    >
      <button tabindex="-1" onClick={() => nudge(-1)} aria-label="less">−</button>
      <output>{fmt(value())}</output>
      <button tabindex="-1" onClick={() => nudge(1)} aria-label="more">+</button>
    </span>
  );
}

export function ago(t) {
  const d = Math.floor(Date.now() / 1000) - t;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} h ago`;
  if (d < 604800) return `${Math.floor(d / 86400)} days ago`;
  return new Date(t * 1000).toISOString().slice(0, 10);
}

export function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

const KEY_LABEL = {
  Escape: "Esc", Backquote: "`", Minus: "-", Equal: "=", Backspace: "Bksp", Tab: "Tab", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", CapsLock: "Caps", Semicolon: ";", Quote: "'", Enter: "Enter", ShiftLeft: "LShift", ShiftRight: "RShift",
  Comma: ",", Period: ".", Slash: "/", ControlLeft: "LCtrl", ControlRight: "RCtrl", MetaLeft: "Meta", MetaRight: "Meta",
  AltLeft: "LAlt", AltRight: "RAlt", Space: "Space", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
};
export const PAD_LABEL = {
  b0: "A", b1: "B", b2: "X", b3: "Y", b4: "LB", b5: "RB", b6: "LT", b7: "RT", b8: "Back", b9: "Start", b10: "LS", b11: "RS",
  b12: "D↑", b13: "D↓", b14: "D←", b15: "D→", "a0-": "L←", "a0+": "L→", "a1-": "L↑", "a1+": "L↓",
  "a2-": "R←", "a2+": "R→", "a3-": "R↑", "a3+": "R↓",
};

export function keyLabel(code) {
  if (KEY_LABEL[code]) return KEY_LABEL[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  return code;
}
