import { createEffect, createSignal, For, Match, Show, Switch } from "solid-js";
import { files } from "../store.js";
import { SETTING_TABS } from "../modes.js";
import { route, patch } from "../router.js";
import { settings, skin, replaysChanged, bumpReplays } from "../state.js";
import { chordParts } from "../shortcuts.js";
import { Box, Btn, Head, ago, download, keyLabel } from "./widgets.jsx";
import { Handling, Controls, ColdClear, Sound, Skins } from "./panes.jsx";
import { Tryout } from "./tryout.jsx";

export function Replays(props) {
  const app = props.app;
  const [entries, setEntries] = createSignal(null);
  createEffect(() => replaysChanged(), () => { app.replayEntries().then(setEntries); });
  let importer;
  return (
    <>
      <Head section="Archive" title="Replays" lede="Every finished round is kept in this browser, the latest 100. Watch with ← → to seek, ↑ ↓ for speed, Space to pause." />
      <Box title="Saved rounds">
        <div>
          <Switch>
            <Match when={entries() === null}>
              <p class="muted">Loading…</p>
            </Match>
            <Match when={entries()?.length === 0}>
              <p class="muted" style="margin:0">Nothing yet. Finish a round and it is saved here.</p>
            </Match>
            <Match when={true}>
              <table class="t">
                <tbody>
                  <tr><th>Mode</th><th>Result</th><th>When</th><th /></tr>
                  <For each={entries()} keyed={(e) => e.key}>
                    {(e) => (
                      <tr>
                        <td style="font:600 16px var(--display);letter-spacing:.06em;text-transform:uppercase">{e().info.mode}</td>
                        <td class="mono">{e().info.result}</td>
                        <td class="muted">{ago(e().info.date)}</td>
                        <td style="text-align:right;white-space:nowrap">
                          <Btn kind="small" onClick={() => app.watch(e().text, e().key)}>Watch</Btn>{" "}
                          <Btn kind="small ghost" onClick={() => download(`${e().key}.rrp`, e().text)}>Save</Btn>{" "}
                          <Btn kind="small danger" onClick={async () => { await files.delete("replays", e().key); bumpReplays(); }}>Delete</Btn>
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Match>
          </Switch>
        </div>
        <div class="bar">
          <Btn onClick={() => importer.click()}>Open a replay file</Btn>
          <input ref={importer} type="file" accept=".rrp,text/plain" hidden onChange={async (ev) => {
            for (const f of ev.target.files) await files.put("replays", `${Math.floor(Date.now() / 1000)}-${f.name.replace(/\.rrp$/, "")}`, await f.text());
            bumpReplays();
          }} />
        </div>
      </Box>
    </>
  );
}

export function Scoring(props) {
  const sc = JSON.parse(props.app.wasm.scoring());
  const top = Math.max(...sc.combo, 1);
  const tint = (name) => {
    const colors = skin().colors;
    return name.startsWith("T-Spin") ? colors[6] : name === "Quad" ? colors[1] : name.startsWith("Other") ? colors[5] : "#121316";
  };
  return (
    <>
      <Head section="Reference" title="Scoring" lede="Lines sent to your opponent. Attacks cancel garbage waiting on your own board first; whatever is left is sent." />
      <div class="grid">
        <Box title="Clears">
          <table class="t">
            <tbody>
              <tr><th>Clear</th><th style="text-align:right">Lines</th></tr>
              <For each={sc.rows}>
                {([name, n]) => (
                  <tr>
                    <td><span class="chip" style={{ background: tint(name) }} />{name}</td>
                    <td class={{ n: true, zero: !n }}>{String(n)}</td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </Box>
        <div class="stack">
          <Box title="Bonuses">
            <table class="t">
              <tbody>
                <tr><td>Back-to-back<div class="muted" style="font-size:13px">quads or spins in a row</div></td><td class="n">+{sc.b2b}</td></tr>
                <tr><td>All clear<div class="muted" style="font-size:13px">empty the board</div></td><td class="n">+{sc.all_clear}</td></tr>
              </tbody>
            </table>
          </Box>
          <Box title="Combo bonus">
            <div class="combo">
              <For each={sc.combo}>
                {(v, i) => (
                  <div class={{ hot: v >= top }}>
                    <em>{v ? `+${v}` : ""}</em>
                    <b style={{ height: `${(v / top) * 110}px` }} />
                    <span>{i() === sc.combo.length - 1 ? `${i()}+` : String(i())}</span>
                  </div>
                )}
              </For>
            </div>
            <p class="muted" style="margin:10px 0 0;font-size:13px">Extra lines by combo count: consecutive pieces that each clear at least one line.</p>
          </Box>
        </div>
      </div>
    </>
  );
}

export function About(props) {
  const a = JSON.parse(props.app.wasm.about_info());
  return (
    <>
      <Head section="Credits" title="About" lede="A falling-block puzzle game for the browser, the desktop and the terminal. Rules, replays and netcode live in one Rust core compiled to WebAssembly; this page is a thin shell around it, with no server behind it." />
      <section class="box dark">
        <span class="title">Opponent</span>
        <div style="display:flex;gap:24px;align-items:baseline;flex-wrap:wrap">
          <a href={a.bot.url} target="_blank" rel="noopener" style="font:700 44px/1 var(--display);text-transform:uppercase;color:#fff;text-decoration:none">{a.bot.name}</a>
          <span style="color:#a9abb2">{`${a.bot.role} · by ${a.bot.author} · ${a.bot.license}`}</span>
        </div>
      </section>
      <h2>Built with</h2>
      <div class="credits">
        <For each={a.libraries}>
          {(c) => (
            <div>
              <a href={c.url} target="_blank" rel="noopener">{c.name}</a>
              <div class="role">{`${c.role} · by ${c.author}`}</div>
              <div class="lic">{c.license}</div>
            </div>
          )}
        </For>
      </div>
      <h2>Languages</h2>
      <div class="bar" style="margin-top:0">
        <For each={a.languages}>{(l) => <span class="tag" style="font-size:14px;padding:5px 10px">{l}</span>}</For>
      </div>
      <h2>License</h2>
      <p>{`${a.license}. Source: `}<a href={a.repository} target="_blank" rel="noopener">{a.repository}</a>{` · v${a.version}`}</p>
    </>
  );
}

export function settingsTab() {
  const id = route().query.tab;
  return SETTING_TABS.some((t) => t[1] === id) ? id : SETTING_TABS[0][1];
}

export function Pane(props) {
  return (
    <Switch>
      <Match when={props.tab === "handling"}><Handling app={props.app} /></Match>
      <Match when={props.tab === "controls"}><Controls app={props.app} compact={props.compact} /></Match>
      <Match when={props.tab === "coldclear"}><ColdClear app={props.app} /></Match>
      <Match when={props.tab === "sound"}><Sound app={props.app} /></Match>
      <Match when={props.tab === "skins"}><Skins app={props.app} /></Match>
    </Switch>
  );
}

export function Settings(props) {
  const key = () => chordParts(settings.shortcuts.settings, keyLabel).join("+");
  return (
    <>
      <Head section="Configuration" title="Settings" lede={`Saved in this browser. Everything except Cold Clear can also be changed mid-game${key() ? ` with ${key()}` : ""}.`} />
      <div class="tabs">
        <For each={SETTING_TABS}>
          {([label, id]) => (
            <button class={{ on: settingsTab() === id }} onClick={() => patch({ tab: id })}>
              {label}
            </button>
          )}
        </For>
      </div>
      <div class="tryside">
        <aside>
          <Show when={settingsTab() === "coldclear" ? "bot" : "zen"} keyed>
            {(kind) => <Tryout app={props.app} kind={kind} />}
          </Show>
        </aside>
        <div class="panes">
          <Pane app={props.app} tab={settingsTab()} />
        </div>
      </div>
    </>
  );
}
