import { createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { settings, touchOn } from "../state.js";
import { inviteLink } from "../net.js";
import { MapPainter, MapView, hasFullRow } from "./painter.jsx";
import { Box, Btn, Row, Seg } from "./widgets.jsx";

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
        <Row label="Gravity"><b>{info().gravity_name ?? ""}</b></Row>
        <Row label="Previews"><b>{s().previews}</b></Row>
        <Row label="Hold"><b>{s().hold ? "On" : "Off"}</b></Row>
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
        <Row label="Gravity" hint={info().gravity_about ?? ""}>
          <Seg labels={o.gravity.map((g) => g.name)} current={o.gravity.findIndex((g) => g.ms === s().gravity_ms)} onPick={(i) => net.setRules({ gravity_ms: o.gravity[i].ms })} />
        </Row>
        <Row label="Previews" hint="next pieces everyone can see">
          <Seg labels={o.previews.map(String)} current={o.previews.indexOf(s().previews)} onPick={(i) => net.setRules({ previews: o.previews[i] })} />
        </Row>
        <Row label="Hold">
          <Seg labels={["Off", "On"]} current={s().hold ? 1 : 0} onPick={(i) => net.setRules({ hold: i === 1 })} />
        </Row>
        <Row label="Map" hint={preset() < 0 ? "custom" : "rows on every board at the start"}>
          <Seg labels={o.maps.map((m) => m.name)} current={preset()} onPick={(i) => { setDraft(o.maps[i].text); net.setRules({ map: o.maps[i].text }); }} />
        </Row>
        <div class="mapedit">
          <MapPainter value={draft()} onChange={setDraft} />
          <div class="bar">
            <Btn kind="accent" disabled={hasFullRow(draft())} onClick={() => net.setRules({ map: draft() })}>use this map</Btn>
            <Btn onClick={() => setDraft("")}>clear</Btn>
            <Btn onClick={() => navigator.clipboard?.writeText(draft())}>copy</Btn>
          </div>
        </div>
        <Show when={net.ui.error}>
          <p class="bad">{net.ui.error}</p>
        </Show>
      </Box>
    </Show>
  );
}

function Players(props) {
  const net = props.app.net;
  const info = () => net.infoNow() || {};
  const teams = () => (info().mode?.kind === "teams" ? info().mode.count : 0);
  return (
    <table class="t">
      <tbody>
        <tr><th>player</th><th>{teams() ? "team" : ""}</th><th>ready</th><th class="n">score</th><th /></tr>
        <For each={info().players || []} keyed={(p) => p.id}>
          {(p) => (
            <tr>
              <td>
                {p().id === info().me ? <b>{`${p().name} (you)`}</b> : p().name}
                {p().connected ? "" : <span class="bad">  offline</span>}
                {p().alive || info().phase !== "playing" ? "" : <span class="bad">  K.O.</span>}
              </td>
              <td>
                {teams() ? (info().host
                  ? <Seg labels={Array.from({ length: teams() }, (_, i) => `T${i + 1}`)} current={p().team} onPick={(i) => net.room.set_team(p().id, i)} />
                  : `T${p().team + 1}`) : ""}
              </td>
              <td>{p().ready ? <span class="good">ready</span> : <span class="muted">…</span>}</td>
              <td class="n">{String(p().score)}</td>
              <td style="text-align:right">
                <Show when={info().host && p().id !== info().me}>
                  <Btn kind="small danger" onClick={() => net.room.kick(p().id)}>kick</Btn>
                </Show>
              </td>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
}

function Invites(props) {
  const net = props.app.net;
  return (
    <>
      <p class="muted">One invite per player: send the link, then paste their reply code here.</p>
      <For each={net.ui.invites.filter((i) => !i.connected)}>
        {(inv) => {
          let ans;
          return (
            <div class="invite">
              <h3>{`Invite ${inv.link}`}</h3>
              <p>1 · Send this:</p>
              {inv.code ? <code class="code">{inv.code}</code> : <p class="muted">preparing…</p>}
              <div class="bar">
                <Show when={inv.code}>
                  <Btn kind="accent" onClick={() => navigator.clipboard?.writeText(inviteLink(inv.code))}>copy invite link</Btn>
                  <Btn onClick={() => navigator.clipboard?.writeText(inv.code)}>copy code</Btn>
                </Show>
              </div>
              <p>2 · Paste their reply:</p>
              <Field placeholder="RT1-…" style="width:100%" initial={inv.answer} ref={(el) => (ans = el)}
                onInput={(v) => net.patchInvite(inv.link, (i) => { i.answer = v; })}
                onKeyDown={(e) => { if (e.key === "Enter" && !e.isComposing) net.accept(inv.link, ans.value.trim()); }} />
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
    </>
  );
}

function Lobby(props) {
  const net = props.app.net;
  const info = () => net.infoNow() || {};
  return (
    <>
      <p class="muted">{info().mode_about}</p>
      <Players app={props.app} />
      <div class="chatlog">
        <For each={net.ui.chat.slice(-30)}>
          {(l) => <div class={{ muted: l.from === null || l.from === undefined }}>{l.name ? `${l.name}: ${l.text}` : l.text}</div>}
        </For>
      </div>
    </>
  );
}

function Joining(props) {
  const net = props.app.net;
  return (
    <Show when={!net.ui.lite} fallback={<p>Connecting to the host…</p>}>
      <p>Send this reply code back to the host:</p>
      {net.ui.answerCode ? <code class="code">{net.ui.answerCode}</code> : <p class="muted">preparing…</p>}
      <p class="muted">Then wait here: the game opens when the host connects you.</p>
    </Show>
  );
}

const WIDE = 740;
const FIRST_TO = [1, 2, 3, 5];
const KINDS = ["free_for_all", "teams", "knockout"];

// Finding a room, waiting for its host, and the room itself are three sets of items over one page.
export function lanScene(app, ui) {
  const net = app.net;
  const o = net.options();
  const info = () => net.infoNow() || {};
  const rules = () => info().settings || {};
  const put = (fn) => net.put(fn);
  const [draft, setDraft] = createSignal(() => rules().map || "");
  const [copied, setCopied] = createSignal(false);

  const outside = [
    {
      id: "host", label: "Host a room", icon: "lan", hint: "Open a room, then send each friend an invite.",
      control: { type: "acts", acts: () => [{ label: "Host a room", icon: "lan", run: () => { put((s) => { s.lastClosed = ""; }); net.host(); } }] },
    },
    {
      id: "join", label: "Join a room", icon: "versus", hint: "Paste the invite code the host sent you. A desktop or terminal host shows one too.",
      control: {
        type: "text", placeholder: "Invite code: RT1-…", value: () => net.joinCode, set: (v) => { net.joinCode = v; },
        act: { label: "Join", run: (v) => { put((s) => { s.lastClosed = ""; }); net.join(v.trim()); } },
      },
    },
    {
      id: "name", label: "Your name", value: () => settings.name, hint: "What the others see.",
      control: { type: "text", placeholder: "Player", maxlength: 16, value: () => settings.name, set: (v) => app.set("name", v.trim()) },
    },
    {
      id: "address", label: "Your address", value: () => settings.address || "Automatic", hint: "Your VPN's address, if the two browsers can't find each other.",
      control: { type: "text", placeholder: "Automatic", value: () => settings.address, set: (v) => app.set("address", v.trim()) },
    },
    {
      id: "passthrough", label: "Passthrough", value: () => (settings.passthrough ? "Zero" : "Full"), hint: "Full: attacks fired at the same time both land.",
      control: { type: "pick", labels: () => ["Full", "Zero"], current: () => settings.passthrough, pick: (i) => app.set("passthrough", i) },
    },
  ];
  const leave = (label) => ({ label, quiet: true, run: () => net.leave() });
  const joining = [{
    id: "joining", label: "Joining", icon: "versus", hint: "Waiting for the host.",
    control: {
      type: "acts",
      acts: () => [
        ...(net.ui.answerCode ? [{ label: copied() ? "Copied" : "Copy reply code", run: () => { navigator.clipboard?.writeText(net.ui.answerCode); setCopied(true); } }] : []),
        leave("Cancel"),
      ],
    },
  }];

  const set = (key, values) => (i) => net.setRules({ [key]: values[i] });
  const garbage = () => o.garbage.find((g) => g.id === rules().garbage);
  const bag = () => o.bags.find((b) => b.id === rules().randomizer);
  const host = createMemo(() => !!info().host);
  const kind = createMemo(() => info().mode?.kind ?? "free_for_all");
  const phase = createMemo(() => info().phase ?? "");
  // What only the host can change, and for some of it only between rounds, is there for the others to read.
  const rule = (id, label, value, hint, pick, between = false) => ({
    id, label, value, hint,
    control: !host() ? { type: "none", text: "Only the host can change this." } : between && phase() === "playing" ? { type: "none", text: "Changes between rounds." } : { type: "pick", ...pick },
  });
  const waiting = () => net.ui.invites.filter((i) => !i.connected).length;
  const inside = () => [
    {
      id: "room", label: "Room", icon: "lan", value: () => (phase() === "playing" ? `round ${info().round}` : phase()),
      hint: () => info().mode_name ?? "",
      control: {
        type: "acts",
        acts: () => (phase() === "playing" ? [{ label: "Back to the game", run: () => net.enterGame() }, leave("Leave")] : [
          { label: info().ready ? "Not ready" : "Ready", quiet: !!info().ready, run: () => net.room.set_ready(!net.info.ready) },
          ...(host() ? [{ label: "Start round", run: () => net.setError(net.room.start()) }] : []),
          leave("Leave"),
        ]),
      },
    },
    ...(host() ? [{
      id: "invites", label: "Invites", value: () => String(waiting()), hint: "One for each player.", inside: () => waiting() > 0, prompt: () => (waiting() && !touchOn() ? "Enter to use them" : ""),
      control: { type: "acts", acts: () => [{ label: "New invite", run: () => net.invite() }] },
    }] : []),
    {
      id: "chat", label: "Chat", hint: "Everyone in the room sees it.",
      control: {
        type: "text", placeholder: "Say something", maxlength: 200, value: () => net.chatDraft, set: (v) => { net.chatDraft = v; },
        act: { label: "Send", clear: true, run: (v) => { if (v.trim()) net.room.chat(v); net.chatDraft = ""; } },
      },
    },
    rule("mode", "Mode", () => info().mode_name ?? "", () => info().mode_about ?? "", { labels: () => ROOM_MODES.map((m) => m[0]), current: () => KINDS.indexOf(kind()), pick: (i) => net.setMode(ROOM_MODES[i][1], i === 1 ? 2 : 1) }, true),
    ...(kind() === "teams" ? [rule("teams", "Teams", () => String(info().mode?.count ?? ""), "How many sides there are.", { labels: () => ["2", "3", "4"], current: () => (info().mode?.count ?? 2) - 2, pick: (i) => net.setMode("teams", i + 2) }, true)] : []),
    ...(kind() === "knockout" ? [rule("first", "First to", () => String(info().mode?.first_to ?? ""), "Wins to take the match.", { labels: () => FIRST_TO.map(String), current: () => FIRST_TO.indexOf(info().mode?.first_to), pick: (i) => net.setMode("knockout", FIRST_TO[i]) }, true)] : []),
    ...(host() ? [{
      id: "auto", label: "Auto-start", value: () => (info().auto_start ? "On" : "Off"), hint: "Starts the next round by itself.",
      control: { type: "pick", labels: () => ["Off", "On"], current: () => (info().auto_start ? 1 : 0), pick: (i) => net.room.set_auto_start(i === 1) },
    }] : []),
    rule("passthrough", "Passthrough", () => (info().passthrough === "zero" ? "Zero" : "Full"), "Full: attacks fired at the same time both land.", { labels: () => ["Full", "Zero"], current: () => (info().passthrough === "zero" ? 1 : 0), pick: (i) => { net.room.set_passthrough(i); app.set("passthrough", i); } }),
    rule("bag", "Piece bag", () => bag()?.name ?? "", "How pieces are dealt.", { labels: () => o.bags.map((b) => b.name), current: () => o.bags.indexOf(bag()), pick: set("randomizer", o.bags.map((b) => b.id)) }),
    rule("damage", "Damage", () => `${rules().attack_percent ?? 100}%`, "The share of each attack's lines that is sent.", { labels: () => o.damage.map((d) => `${d}%`), current: () => o.damage.indexOf(rules().attack_percent), pick: set("attack_percent", o.damage) }),
    rule("garbage", "Garbage", () => garbage()?.name ?? "", () => garbage()?.about ?? "", { labels: () => o.garbage.map((g) => g.name), current: () => o.garbage.indexOf(garbage()), pick: set("garbage", o.garbage.map((g) => g.id)) }),
    rule("gravity", "Gravity", () => info().gravity_name ?? "", () => info().gravity_about ?? "", { labels: () => o.gravity.map((g) => g.name), current: () => o.gravity.findIndex((g) => g.ms === rules().gravity_ms), pick: set("gravity_ms", o.gravity.map((g) => g.ms)) }),
    rule("previews", "Previews", () => String(rules().previews ?? ""), "How many of the next pieces everyone can see.", { labels: () => o.previews.map(String), current: () => o.previews.indexOf(rules().previews), pick: set("previews", o.previews) }),
    rule("hold", "Hold", () => (rules().hold ? "On" : "Off"), "Whether a piece can be kept for later.", { labels: () => ["Off", "On"], current: () => (rules().hold ? 1 : 0), pick: set("hold", [false, true]) }),
    rule("map", "Map", () => info().map_name || "Empty", "The rows on every board at the start.", { labels: () => o.maps.map((m) => m.name), current: () => o.maps.findIndex((m) => m.text === rules().map), pick: (i) => { setDraft(o.maps[i].text); net.setRules({ map: o.maps[i].text }); } }),
    ...(host() ? [{
      id: "draw", label: "Draw a map", inside: true, prompt: () => (touchOn() ? "" : "Enter to paint"), hint: () => `The rows every board starts with.${touchOn() ? "" : " Right-click erases."}`, value: () => (draft() === (rules().map || "") ? "" : "not in use yet"),
      control: {
        type: "acts",
        acts: () => [
          { label: "Use this map", off: hasFullRow(draft()), run: () => net.setRules({ map: draft() }) },
          { label: "Clear", quiet: true, run: () => setDraft("") },
          { label: "Copy", quiet: true, run: () => navigator.clipboard?.writeText(draft()) },
          { label: "Paste", quiet: true, run: () => navigator.clipboard?.readText().then((t) => setDraft(t.trim())).catch(() => {}) },
        ],
      },
    }] : []),
  ];

  const where = createMemo(() => (!net.ui.room ? "outside" : host() || info().welcomed ? "inside" : "joining"));
  const items = createMemo(() => (where() === "outside" ? outside : where() === "joining" ? joining : inside()));
  return {
    width: WIDE, items,
    duel: () => where() === "outside",
    panel: () => where() !== "outside",
    error: () => net.ui.error || (!net.ui.room && net.ui.lastClosed ? `Room closed: ${net.ui.lastClosed}` : ""),
    View: (props) => (
      <Switch>
        <Match when={where() === "joining"}><Joining app={app} /></Match>
        <Match when={where() === "inside"}>
          <Switch fallback={<Lobby app={app} />}>
            <Match when={props.item?.id === "invites"}><Invites app={app} /></Match>
            <Match when={props.item?.id === "map"}><MapView value={rules().map || ""} name={info().map_name || "Empty"} /></Match>
            <Match when={props.item?.id === "draw"}><MapPainter value={draft()} onChange={setDraft} onLeave={() => ui.toBar()} /></Match>
          </Switch>
        </Match>
      </Switch>
    ),
  };
}
