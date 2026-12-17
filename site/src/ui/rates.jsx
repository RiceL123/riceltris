import { For } from "solid-js";

/**
 * Numbers in a row, each { text, name, css? }. Where they don't all fit, the ones with `css` are rounded, by the
 * stylesheet alone: it has their values in `css` and writes them itself. See .rates there.
 */
export function Rates(props) {
  const Row = (row) => (
    <span class={row.round ? "rounded" : "exact"} aria-hidden={row.round ? "true" : undefined}>
      <For each={props.of}>
        {(s) => <span><b class={row.round && s.css ? s.as : undefined} style={row.round ? s.css : undefined}>{row.round && s.css ? "" : s.text}</b> <span>{s.name}</span></span>}
      </For>
    </span>
  );
  return <span class="cstats rates"><span class="spare"><Row round={true} /></span><Row /></span>;
}
