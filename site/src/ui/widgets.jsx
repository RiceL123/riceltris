import { createSignal, For, Show } from "solid-js";
import { ICONS } from "../console.js";
import { chordParts } from "../shortcuts.js";
import { settings } from "../state.js";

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
    <button class={BTN_CLASS[props.kind ?? ""] ?? ["btn", props.kind]} disabled={props.disabled} onClick={(e) => props.onClick(e)}>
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

// The page's one colour field, behind the Custom segment: a colour input under it, opened with its picker.
let any = null;

/**
 * Picks a colour: a segment for each of props.colors ([hex, name]), and one more, Custom, for any other from the
 * system's picker. props.onTry gets each colour as it is tried there, and props.onPick the one picked.
 */
export function Swatches(props) {
  const preset = () => props.colors.some(([hex]) => hex === props.current);
  const custom = (e) => {
    any ??= Object.assign(document.createElement("input"), { type: "color", tabIndex: -1, className: "any-colour" });
    const r = e.currentTarget.getBoundingClientRect();
    Object.assign(any.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
    document.body.append(any);
    any.value = props.current;
    any.oninput = () => props.onTry?.(any.value);
    any.onchange = () => props.onPick(any.value);
    try {
      any.showPicker();
    } catch {
      any.click();
    }
  };
  return (
    <span class="seg swatches" role="radiogroup" aria-label={props.label}>
      <For each={props.colors}>
        {([hex, name]) => (
          <button class={{ on: hex === props.current }} role="radio" aria-checked={hex === props.current ? "true" : "false"} aria-label={name} title={name} onClick={() => props.onPick(hex)}>
            <i class="sw" style={{ background: hex }} />
          </button>
        )}
      </For>
      <button class={{ on: !preset(), any: true }} role="radio" aria-checked={preset() ? "false" : "true"} title="Any colour" onClick={custom}>
        <i class={{ sw: true, wheel: preset() }} style={{ background: preset() ? undefined : props.current }} />
        <span>Custom</span>
      </button>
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

export function Stepper(props) {
  const [value, setValue] = createSignal(() => props.value);
  const [draft, setDraft] = createSignal(null);
  const fmt = (v) => (props.fmt ? props.fmt(v) : String(v));
  const min = () => props.min ?? props.lo ?? props.ladder?.[0] ?? -Infinity;
  const max = () => props.max ?? Infinity;
  const step = () => props.step ?? 1;
  const commit = (v) => {
    v = Math.max(min(), Math.min(max(), v));
    v = Number(v.toFixed(4));
    setValue(v);
    if (v !== props.value) props.onChange(v);
  };
  const rung = (v) => {
    let i = 0;
    props.ladder.forEach((x, j) => { if (x <= v + 1e-6) i = j; });
    return i;
  };
  const nudge = (d) => {
    const v = value();
    if (props.ladder) {
      commit(props.ladder[Math.max(0, Math.min(props.ladder.length - 1, rung(v) + d))]);
    } else {
      const s = step();
      commit(Math.max(Math.min(props.lo, v), Math.min(v >= props.hi ? max() : props.hi, Math.round((v + d * s) / s) * s)));
    }
  };
  const parse = (text) => {
    const t = text.trim().toLowerCase().replace(/,/g, "");
    for (const [word, v] of Object.entries(props.words ?? {})) if (t === word) return v;
    const m = t.match(/^([-+]?\d*\.?\d+)\s*(?:(k|m)(?![a-z]))?/);
    if (!m) return null;
    const n = parseFloat(m[1]) * (m[2] === "k" ? 1e3 : m[2] === "m" ? 1e6 : 1);
    return Number.isFinite(n) ? n : null;
  };
  const sliderMax = () => (props.ladder ? props.ladder.length - 1 : props.hi);
  const sliderValue = () => {
    const v = value();
    if (props.ladder) return rung(v);
    return Math.max(props.lo, Math.min(props.hi, v));
  };
  let field;
  let typed = null;
  return (
    <span
      class="stepper" data-group=""
      onKeyDown={(e) => {
        if (e.target === field) return;
        if (e.key === "ArrowLeft" || e.key === "ArrowDown") { nudge(-1); e.preventDefault(); }
        if (e.key === "ArrowRight" || e.key === "ArrowUp") { nudge(1); e.preventDefault(); }
      }}
    >
      <button tabindex="-1" onClick={() => nudge(-1)} aria-label="less">−</button>
      <input
        type="range"
        aria-label={props.label}
        min={props.ladder ? 0 : props.lo}
        max={sliderMax()}
        step={props.ladder ? 1 : step()}
        value={sliderValue()}
        class={{ slide: true, pinned: !props.ladder && value() > props.hi }}
        onInput={(e) => {
          const n = Number(e.currentTarget.value);
          commit(props.ladder ? props.ladder[n] : n);
        }}
      />
      <input
        ref={field}
        type="text"
        class="num"
        inputmode="decimal"
        spellcheck={false}
        aria-label={props.label}
        value={draft() ?? fmt(value())}
        onFocus={(e) => { typed = null; setDraft(fmt(value())); e.currentTarget.select(); }}
        onInput={(e) => { typed = e.currentTarget.value; setDraft(typed); }}
        onBlur={() => {
          const n = typed === null ? null : parse(typed);
          typed = null;
          setDraft(null);
          if (n !== null) commit(n);
        }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Escape") typed = null;
          if (e.key === "Enter" || e.key === "Escape") { e.currentTarget.blur(); props.done?.(); }
          if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            const n = typed === null ? null : parse(typed);
            typed = null;
            if (n !== null) commit(n);
            nudge(e.key === "ArrowUp" ? 1 : -1);
            setDraft(null);
          }
        }}
      />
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

// The keys of one shortcut, or nothing when it has none.
export function Chord(props) {
  const text = () => chordParts(settings.shortcuts[props.id], keyLabel).join(" ");
  return <Show when={text()}><kbd>{text()}</kbd></Show>;
}

export function keyLabel(code) {
  if (KEY_LABEL[code]) return KEY_LABEL[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  return code;
}
