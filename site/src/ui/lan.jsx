import { createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { settings } from "../state.js";
import { inviteLink } from "../net.js";
import { Box, Btn, Head, Row, Seg } from "./widgets.jsx";

const ROOM_MODES = [["Free for all", "ffa"], ["Teams", "teams"], ["Knockout", "knockout"]];

function Field(props) {
  return (
    <input type="text" placeholder={props.placeholder} style={props.style} maxlength={props.maxlength}
      ref={(el) => {
        el.value = props.initial ?? "";
        props.ref?.(el);
      }}
      onInput={(e) => props.onInput?.(e.target.value)} onKeyDown={props.onKeyDown} />
  );
}

export function RoomRules(props) {
  const app = props.app;
  const net = app.net;
  const info = () => net.infoNow() || {};
  const s = () => info().settings || {};
  const o = net.options();
  const kind = () => info().mode?.kind || "free_for_all";
  const playing = () => info().phase === "playing";
  const garbage = () => o.garbage.find((g) => g.id === s().garbage);
  const preset = () => o.maps.findIndex((m) => m.text === s().map);
  const map = createMemo(() => s().map || "");
  const [draft, setDraft] = createSignal(() => map());
  return (
    <Show when={info().host} fallback={
      <Box title="rules">
        <Row label="Mode"><b>{info().mode_name || ""}</b></Row>
        <Row label="Passthrough"><b>{info().passthrough === "zero" ? "Zero" : "Full"}</b></Row>
        <Row label="Piece bag"><b>{o.bags.find((b) => b.id === s().randomizer)?.name ?? s().randomizer}</b></Row>
        <Row label="Damage"><b>{`${s().attack_percent}%`}</b></Row>
        <Row label="Garbage"><b>{o.garbage.find((g) => g.id === s().garbage)?.name ?? s().garbage}</b></Row>
        <Row label="Map"><b>{info().map_name || "Empty"}</b></Row>
        <p class="muted" style="margin:8px 0 0">Only the host can change these.</p>
      </Box>
    }>
      <Box title={playing() ? "rules · from the next round" : "rules"}>
        <Show when={!playing()} fallback={<Row label="Mode" hint="changes between rounds"><b>{info().mode_name || ""}</b></Row>}>
          <Row label="Mode">
            <Seg labels={ROOM_MODES.map((m) => m[0])} current={["free_for_all", "teams", "knockout"].indexOf(kind())}
              onPick={(i) => net.setMode(ROOM_MODES[i][1], i === 1 ? 2 : 1)} />
          </Row>
          <Show when={kind() === "teams"}>
            <Row label="Teams">
              <Seg labels={["2", "3", "4"]} current={info().mode.count - 2} onPick={(i) => net.room.set_mode("teams", i + 2)} />
            </Row>
          </Show>
          <Show when={kind() === "knockout"}>
            <Row label="First to" hint="wins per match">
              <Seg labels={["1", "2", "3", "5"]} current={[1, 2, 3, 5].indexOf(info().mode.first_to)} onPick={(i) => net.room.set_mode("knockout", [1, 2, 3, 5][i])} />
            </Row>
          </Show>
        </Show>
        <Row label="Passthrough" hint="Full: attacks fired together both land">
          <Seg labels={["Full", "Zero"]} current={info().passthrough === "zero" ? 1 : 0} onPick={(i) => { net.room.set_passthrough(i); app.set("passthrough", i); }} />
        </Row>
        <Row label="Piece bag">
          <Seg labels={o.bags.map((b) => b.name)} current={o.bags.findIndex((b) => b.id === s().randomizer)} onPick={(i) => net.setRules({ randomizer: o.bags[i].id })} />
        </Row>
        <Row label="Damage" hint="lines sent per attack">
          <Seg labels={o.damage.map((d) => `${d}%`)} current={o.damage.indexOf(s().attack_percent)} onPick={(i) => net.setRules({ attack_percent: o.damage[i] })} />
        </Row>
        <Row label="Garbage" hint={garbage()?.about ?? ""}>
          <Seg labels={o.garbage.map((g) => g.name)} current={o.garbage.indexOf(garbage())} onPick={(i) => net.setRules({ garbage: o.garbage[i].id })} />
        </Row>
        <Row label="Map" hint={preset() < 0 ? "custom" : "rows on every board at the start"}>
          <Seg labels={o.maps.map((m) => m.name)} current={preset()} onPick={(i) => { setDraft(o.maps[i].text); net.setRules({ map: o.maps[i].text }); }} />
        </Row>
        <div class="mapedit">
          <textarea class="mapbox" rows="6" spellcheck="false" value={draft()} onInput={(e) => setDraft(e.target.value)}
            placeholder={"one row per line, bottom row last\n. empty   # garbage   IJLOSTZ coloured\n#########.\n####.#####"} />
          <div class="bar">
            <Btn kind="accent" onClick={() => net.setRules({ map: draft() })}>use this map</Btn>
            <Btn onClick={() => navigator.clipboard?.writeText(s().map || "")}>copy</Btn>
          </div>
        </div>
        <Show when={net.ui.error}>
          <p class="bad">{net.ui.error}</p>
        </Show>
      </Box>
    </Show>
  );
}

function ErrorLine(props) {
  return (
    <Show when={props.net.ui.error}>
      <p class="bad">{props.net.ui.error}</p>
    </Show>
  );
}

function Room(props) {
  const app = props.app;
  const net = app.net;
  const info = () => net.infoNow() || {};
  const host = () => info().host;
  const teams = () => (info().mode?.kind === "teams" ? info().mode.count : 0);
  let say;
  return (
    <>
      <Box title={`room · ${info().mode_name} · ${info().phase}${info().round ? ` · round ${info().round}` : ""}`}>
        <p class="muted" style="margin:0 0 8px">{info().mode_about}</p>
        <table class="t">
          <tbody>
            <tr><th>player</th><th>{teams() ? "team" : ""}</th><th>ready</th><th>score</th><th /></tr>
            <For each={info().players || []} keyed={(p) => p.id}>
              {(p) => (
                <tr>
                  <td>
                    {p().id === info().me ? <b>{`${p().name} (you)`}</b> : p().name}
                    {p().connected ? "" : <span class="bad">  offline</span>}
                    {p().alive || info().phase !== "playing" ? "" : <span class="bad">  K.O.</span>}
                  </td>
                  <td>
                    {teams() ? (host()
                      ? <Seg labels={Array.from({ length: teams() }, (_, i) => `T${i + 1}`)} current={p().team} onPick={(i) => net.room.set_team(p().id, i)} />
                      : `T${p().team + 1}`) : ""}
                  </td>
                  <td>{p().ready ? <span class="good">ready</span> : <span class="muted">…</span>}</td>
                  <td class="n">{String(p().score)}</td>
                  <td style="text-align:right">
                    <Show when={host() && p().id !== info().me}>
                      <Btn kind="danger" onClick={() => net.room.kick(p().id)}>kick</Btn>
                    </Show>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
        <div class="bar">
          <Btn kind={info().ready ? "" : "accent"} onClick={() => net.room.set_ready(!net.info.ready)}>{info().ready ? "not ready" : "ready"}</Btn>
          <Show when={host()}>
            <Btn kind="accent" onClick={() => net.setError(net.room.start())}>start round</Btn>
            <Btn onClick={() => net.room.set_auto_start(!net.info.auto_start)}>{info().auto_start ? "auto-start: on" : "auto-start: off"}</Btn>
          </Show>
          <Show when={info().phase === "playing"}>
            <Btn kind="accent" onClick={() => net.enterGame()}>back to the game</Btn>
          </Show>
          <Btn kind="danger" onClick={() => net.leave()}>leave</Btn>
        </div>
        <ErrorLine net={net} />
      </Box>
      <RoomRules app={app} />
      <Show when={host()}>
        <Box title="invites">
          <p class="muted" style="margin:0 0 8px">One invite per player: send the link, then paste their reply code anywhere on this page.</p>
          <For each={net.ui.invites.filter((i) => !i.connected)}>
            {(inv) => {
              let ans;
              return (
                <div style="margin:10px 0 16px">
                  <p style="margin:0 0 4px">{`invite #${inv.link}  1  send this code:`}</p>
                  {inv.code ? <code class="code">{inv.code}</code> : <p class="muted">preparing…</p>}
                  <div class="bar">
                    <Show when={inv.code}>
                      <Btn kind="accent" onClick={() => navigator.clipboard?.writeText(inviteLink(inv.code))}>copy invite link</Btn>
                      <Btn onClick={() => navigator.clipboard?.writeText(inv.code)}>copy code</Btn>
                    </Show>
                  </div>
                  <p style="margin:10px 0 4px">2  paste their reply:</p>
                  <Field placeholder="their reply code (RT1-…)" style="width:100%" initial={inv.answer} ref={(el) => (ans = el)}
                    onInput={(v) => net.patchInvite(inv.link, (i) => { i.answer = v; })} />
                  <div class="bar">
                    <Btn kind="accent" onClick={() => net.accept(inv.link, ans.value.trim())}>{inv.waiting ? "connecting…" : "connect"}</Btn>
                    <Btn kind="danger" onClick={() => net.drop(inv.link)}>drop</Btn>
                  </div>
                  <Show when={inv.error}>
                    <p class="bad">{inv.error}</p>
                  </Show>
                </div>
              );
            }}
          </For>
          <div class="bar">
            <Btn kind="accent" onClick={() => net.invite()}>new invite</Btn>
          </div>
        </Box>
      </Show>
      <Box title="chat">
        <div class="chatlog">
          <For each={net.ui.chat.slice(-30)}>
            {(l) => <div class={{ muted: l.from === null || l.from === undefined }}>{l.name ? `${l.name}: ${l.text}` : l.text}</div>}
          </For>
        </div>
        <div class="bar">
          <Field placeholder="say something" style="flex:1" maxlength="200" initial={net.chatDraft} ref={(el) => (say = el)}
            onInput={(v) => { net.chatDraft = v; }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && say.value.trim()) {
                net.room.chat(say.value);
                net.chatDraft = "";
                say.value = "";
              }
            }} />
        </div>
      </Box>
    </>
  );
}

export function Lan(props) {
  const app = props.app;
  const net = app.net;
  const info = () => net.infoNow() || {};
  let code;
  return (
    <>
      <Head idx="02" section="Local network" title="LAN"
        lede="Play friends on the same network, a VPN (WireGuard, Tailscale) or through a forwarded port. No server. A desktop or terminal host shows one room code: paste it and you're in. A room hosted here sends each player an invite code and pastes back the code they reply with. Up to 8 players." />
      <Show when={net.ui.lastClosed && !net.ui.room}>
        <p class="bad">{`room closed: ${net.ui.lastClosed}`}</p>
      </Show>
      <Switch>
        <Match when={!net.ui.room}>
          <Box title="you">
            <Row label="Name">
              <Field placeholder="Player" initial={settings.name} onInput={(v) => app.set("name", v.trim())} />
            </Row>
            <Row label="Your address" hint="your VPN IP if browsers can't find each other">
              <Field placeholder="optional" initial={settings.address} onInput={(v) => app.set("address", v.trim())} />
            </Row>
            <Row label="Passthrough" hint="Full: attacks fired together both land">
              <Seg labels={["Full", "Zero"]} current={settings.passthrough} onPick={(i) => app.set("passthrough", i)} />
            </Row>
          </Box>
          <div class="grid">
            <Box title="host">
              <p class="muted" style="margin:0 0 10px">Open a room and invite players one at a time.</p>
              <Btn kind="accent" onClick={() => { net.put((s) => { s.lastClosed = ""; }); net.host(); }}>host a room</Btn>
            </Box>
            <Box title="join">
              <p class="muted" style="margin:0 0 10px">Paste the invite code the host sent you.</p>
              <Field placeholder="RT1-…" style="width:100%" initial={net.joinCode} ref={(el) => (code = el)} onInput={(v) => { net.joinCode = v; }} />
              <div class="bar">
                <Btn kind="accent" onClick={() => { net.put((s) => { s.lastClosed = ""; }); net.join(code.value.trim()); }}>join</Btn>
              </div>
              <ErrorLine net={net} />
            </Box>
          </div>
        </Match>
        <Match when={!info().host && !info().welcomed && net.ui.lite}>
          <Box title="joining">
            <p class="muted">connecting to the host…</p>
            <div class="bar"><Btn kind="danger" onClick={() => net.leave()}>cancel</Btn></div>
            <ErrorLine net={net} />
          </Box>
        </Match>
        <Match when={!info().host && !info().welcomed}>
          <Box title="joining">
            <p style="margin:0 0 6px">2  send this reply code back to the host:</p>
            {net.ui.answerCode ? <code class="code">{net.ui.answerCode}</code> : <p class="muted">preparing…</p>}
            <div class="bar">
              <Show when={net.ui.answerCode}>
                <Btn onClick={() => navigator.clipboard?.writeText(net.ui.answerCode)}>copy</Btn>
              </Show>
              <Btn kind="danger" onClick={() => net.leave()}>cancel</Btn>
            </div>
            <p class="muted">waiting for the host to connect…</p>
            <ErrorLine net={net} />
          </Box>
        </Match>
        <Match when={true}>
          <Room app={app} />
        </Match>
      </Switch>
    </>
  );
}
