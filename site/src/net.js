import { Peer } from "./peer.js";
import { RoomFeed } from "./feeds.js";
import { SDF_INSTANT } from "./store.js";

export function inviteLink(code) {
  return `${location.origin}${location.pathname}#join=${code}`;
}

const HOST_LINK = 0;
const MODES = [["Free for all", "ffa"], ["Teams", "teams"], ["Knockout", "knockout"]];

export class Net {
  constructor(app) {
    this.app = app;
    this.room = null;
    this.info = null;
    this.peers = new Map();
    this.invites = [];
    this.nextLink = 1;
    this.joinCode = "";
    this.joining = false;
    this.answerCode = "";
    this.lite = false;
    this.error = "";
    this.chatDraft = "";
    this.lastClosed = "";
    this.overlay = null;
    this.refreshQueued = false;
  }

  handling() {
    const s = this.app.settings;
    return [s.das, s.arr, s.sdf, SDF_INSTANT];
  }

  name() {
    return (this.app.settings.name || "").trim() || "Player";
  }

  playing() {
    return this.info?.phase === "playing";
  }

  host() {
    this.leave();
    const w = this.app.wasm;
    this.room = w.WebRoom.host(this.name(), Math.random() * 2 ** 52, this.app.settings.passthrough, ...this.handling());
    this.info = JSON.parse(this.room.info());
    this.invite();
  }

  invite() {
    const link = this.nextLink++;
    const peer = new Peer();
    const inv = { link, peer, code: "", answer: "", error: "", connected: false };
    this.invites.push(inv);
    this.peers.set(link, peer);
    peer.offer().then((sdp) => {
      const r = JSON.parse(this.app.wasm.code_from_sdp(sdp, this.app.settings.address || ""));
      inv.code = r.code || "";
      inv.error = r.error || "";
      this.refresh();
    }).catch((e) => { inv.error = String(e); this.refresh(); });
    this.refresh();
  }

  async accept(inv, code) {
    const d = JSON.parse(this.app.wasm.sdp_from_code(code));
    if (d.error || d.offer) {
      inv.error = d.error || "that is an invite code; paste the code your friend sent back";
      this.refresh();
      return;
    }
    try {
      await inv.peer.accept(d.sdp);
      inv.error = "";
      inv.waiting = true;
    } catch (e) {
      inv.error = String(e);
    }
    this.refresh();
  }

  async join(code) {
    const d = JSON.parse(this.app.wasm.sdp_from_code(code));
    if (d.error || !d.offer) {
      this.error = d.error || "that is a reply code; paste the host's invite code";
      this.refresh();
      return;
    }
    this.leave();
    const w = this.app.wasm;
    this.room = w.WebRoom.join(this.name(), ...this.handling());
    this.info = JSON.parse(this.room.info());
    const peer = new Peer();
    this.peers.set(HOST_LINK, peer);
    this.joining = true;
    this.lite = !!d.lite;
    try {
      if (d.lite) {
        await peer.joinRoom(d.sdp);
        this.refresh();
        return;
      }
      const sdp = await peer.answer(d.sdp);
      const r = JSON.parse(w.code_from_sdp(sdp, this.app.settings.address || ""));
      this.answerCode = r.code || "";
      this.error = r.error || "";
    } catch (e) {
      this.error = String(e);
    }
    this.refresh();
  }

  leave() {
    if (!this.room) return;
    this.room.leave();
    this.flush();
    for (const p of this.peers.values()) p.close("left");
    this.peers.clear();
    this.invites = [];
    this.room.free();
    this.room = null;
    this.info = null;
    this.joining = false;
    this.lite = false;
    this.answerCode = "";
    this.app.feed = this.app.solo;
    this.hideOverlay();
  }

  flush() {
    for (const [link, text] of JSON.parse(this.room.take_outgoing())) this.peers.get(link)?.send(text);
  }

  tick(dt) {
    const room = this.room;
    room.set_handling(...this.handling());
    for (const [link, peer] of this.peers) {
      if (room.is_host()) {
        const inv = this.invites.find((i) => i.link === link);
        if (inv && !inv.connected && peer.state === "open") {
          inv.connected = true;
          room.connect(link);
          this.refresh();
        }
      }
      for (const msg of peer.take()) room.receive(link, msg);
      if (peer.state === "closed" && (peer.opened || peer.lite)) {
        room.disconnect(link, peer.error);
        this.peers.delete(link);
        this.invites = this.invites.filter((i) => i.link !== link);
        this.refresh();
      }
    }
    room.tick(dt);
    this.flush();
    for (const link of room.take_dropped()) {
      this.peers.get(link)?.close("removed");
      this.peers.delete(link);
      this.invites = this.invites.filter((i) => i.link !== link);
    }
    let changed = false;
    for (const ev of JSON.parse(room.take_events())) {
      changed = true;
      if (ev.type === "round_started") this.enterGame();
      if (ev.type === "chat") this.showChatLine(ev);
      if (ev.type === "closed") this.lastClosed = ev.reason;
      if (["joined", "left", "eliminated"].includes(ev.type)) this.showChatLine({ name: "", text: `${ev.name} ${ev.type}` });
    }
    const info = JSON.parse(room.info());
    if (JSON.stringify(info) !== JSON.stringify(this.info)) changed = true;
    this.info = info;
    if (info.closed) {
      this.lastClosed = info.closed;
      for (const p of this.peers.values()) p.close(info.closed);
      this.peers.clear();
      this.room.free();
      this.room = null;
      this.info = null;
      this.app.feed = this.app.solo;
      this.hideOverlay();
      if (this.app.playing) this.app.openMenu("lan");
      else this.refresh();
      return;
    }
    if (changed) {
      this.joining = this.joining && !info.welcomed;
      this.refresh();
      if (this.app.playing) this.app.screen.dirty = true;
    }
  }

  enterGame() {
    this.app.feed = new RoomFeed(this.app, this.room);
    this.app.screen.opp = {};
    this.showOverlay();
    this.app.show();
  }

  saveReplay() {}

  refresh() {
    if (this.refreshQueued) return;
    this.refreshQueued = true;
    requestAnimationFrame(() => {
      this.refreshQueued = false;
      this.app.pages.refresh("lan");
      if (this.app.drawerOpen && this.app.pages.drawerRoom()) this.app.pages.renderDrawer();
    });
  }

  showOverlay() {
    if (this.overlay) return;
    const o = document.createElement("div");
    o.id = "chat";
    o.innerHTML = `<div class="log"></div><input type="text" maxlength="200" placeholder="say something, Enter to send" hidden>`;
    document.getElementById("stage").append(o);
    const input = o.querySelector("input");
    input.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Enter") {
        if (input.value.trim()) this.room?.chat(input.value);
        input.value = "";
        input.hidden = true;
        input.blur();
      } else if (e.key === "Escape") {
        input.value = "";
        input.hidden = true;
        input.blur();
      }
    });
    this.overlay = o;
    this.renderChat();
  }

  hideOverlay() {
    this.overlay?.remove();
    this.overlay = null;
  }

  chatKey(e) {
    if (!this.overlay || (e.code !== "Enter" && e.code !== "KeyT")) return false;
    const input = this.overlay.querySelector("input");
    this.app.input.releaseAll();
    input.hidden = false;
    input.focus();
    e.preventDefault();
    return true;
  }

  showChatLine() {
    this.renderChat();
  }

  renderChat() {
    if (!this.overlay || !this.room) return;
    const log = this.overlay.querySelector(".log");
    const lines = JSON.parse(this.room.chat_log()).slice(-6);
    log.replaceChildren(...lines.map((l) => {
      const d = document.createElement("div");
      if (l.from === null || l.from === undefined) d.className = "sys";
      d.textContent = l.name ? `${l.name}: ${l.text}` : l.text;
      return d;
    }));
  }

  options() {
    if (!this.opts) this.opts = JSON.parse(this.app.wasm.room_options());
    return this.opts;
  }

  setRules(change) {
    const next = { ...(this.info?.settings || {}), ...change };
    this.error = this.room.set_settings(JSON.stringify(next));
    this.refresh();
  }

  rules(el, box, btn, seg, row) {
    const info = this.info || {};
    const s = info.settings || {};
    const o = this.options();
    const live = info.phase === "playing" ? "from the next round" : "";
    if (!info.host) {
      return box("rules",
        row("Mode", el("b", {}, info.mode_name || ""), ""),
        row("Passthrough", el("b", {}, info.passthrough === "zero" ? "Zero" : "Full"), ""),
        row("Piece bag", el("b", {}, o.bags.find((b) => b.id === s.randomizer)?.name ?? s.randomizer), ""),
        row("Damage", el("b", {}, `${s.attack_percent}%`), ""),
        row("Garbage", el("b", {}, o.garbage.find((g) => g.id === s.garbage)?.name ?? s.garbage), ""),
        row("Map", el("b", {}, info.map_name || "Empty"), ""),
        el("p", { class: "muted", style: "margin:8px 0 0" }, "Only the host can change these."));
    }
    const kind = info.mode?.kind || "free_for_all";
    const garbage = o.garbage.find((g) => g.id === s.garbage);
    const preset = o.maps.findIndex((m) => m.text === s.map);
    if (this.mapSeen !== s.map) {
      this.mapSeen = s.map;
      this.mapDraft = s.map || "";
    }
    const playing = info.phase === "playing";
    const pasted = el("textarea", {
      class: "mapbox", rows: 6, spellcheck: "false", "data-key": "mapdraft",
      placeholder: "one row per line, bottom row last\n. empty   # garbage   IJLOSTZ coloured\n#########.\n####.#####",
      oninput: (e) => { this.mapDraft = e.target.value; },
    }, this.mapDraft);
    return box(live ? `rules · ${live}` : "rules",
      playing ? row("Mode", el("b", {}, info.mode_name || ""), "changes between rounds") : row("Mode", seg(MODES.map((m) => m[0]), ["free_for_all", "teams", "knockout"].indexOf(kind), (i) => {
        this.error = this.room.set_mode(MODES[i][1], i === 1 ? 2 : 1);
        this.refresh();
      }), ""),
      kind === "teams" && !playing ? row("Teams", seg(["2", "3", "4"], info.mode.count - 2, (i) => this.room.set_mode("teams", i + 2)), "") : null,
      kind === "knockout" && !playing ? row("First to", seg(["1", "2", "3", "5"], [1, 2, 3, 5].indexOf(info.mode.first_to), (i) => this.room.set_mode("knockout", [1, 2, 3, 5][i])), "wins per match") : null,
      row("Passthrough", seg(["Full", "Zero"], info.passthrough === "zero" ? 1 : 0, (i) => { this.room.set_passthrough(i); this.app.set("passthrough", i); }), "Full: attacks fired together both land"),
      row("Piece bag", seg(o.bags.map((b) => b.name), o.bags.findIndex((b) => b.id === s.randomizer), (i) => this.setRules({ randomizer: o.bags[i].id })), ""),
      row("Damage", seg(o.damage.map((d) => `${d}%`), o.damage.indexOf(s.attack_percent), (i) => this.setRules({ attack_percent: o.damage[i] })), "lines sent per attack"),
      row("Garbage", seg(o.garbage.map((g) => g.name), o.garbage.indexOf(garbage), (i) => this.setRules({ garbage: o.garbage[i].id })), garbage?.about ?? ""),
      row("Map", seg(o.maps.map((m) => m.name), preset, (i) => { this.mapDraft = o.maps[i].text; this.setRules({ map: o.maps[i].text }); }), preset < 0 ? "custom" : "rows on every board at the start"),
      el("div", { class: "mapedit" }, pasted,
        el("div", { class: "bar" }, btn("use this map", () => this.setRules({ map: this.mapDraft }), "accent"),
          btn("copy", () => navigator.clipboard?.writeText(s.map || "")))),
      this.error ? el("p", { class: "bad" }, this.error) : null);
  }

  page(el, box, btn, seg, row) {
    const s = this.app.settings;
    const out = [el("h1", {}, "lan"), el("p", { class: "lede" }, "Play friends on the same network, a VPN (WireGuard, Tailscale) or through a forwarded port. No server. A desktop or terminal host shows one room code: paste it and you're in. A room hosted here sends each player an invite code and pastes back the code they reply with. Up to 8 players.")];
    if (this.lastClosed && !this.room) out.push(el("p", { class: "bad" }, `room closed: ${this.lastClosed}`));
    const field = (value, placeholder, onchange, attrs = {}) => el("input", {
      type: "text", value, placeholder, "data-key": attrs.key || placeholder,
      oninput: (e) => onchange(e.target.value), ...attrs,
    });
    if (!this.room) {
      out.push(box("you",
        row("Name", field(s.name, "Player", (v) => this.app.set("name", v.trim()), { key: "name" })),
        row("Your address", field(s.address, "optional", (v) => this.app.set("address", v.trim()), { key: "address" }), "your VPN IP if browsers can't find each other"),
        row("Passthrough", seg(["Full", "Zero"], s.passthrough, (i) => { this.app.set("passthrough", i); this.refresh(); }), "Full: attacks fired together both land")));
      const code = field(this.joinCode, "RT1-…", (v) => { this.joinCode = v; }, { style: "width:100%" });
      out.push(el("div", { class: "grid" },
        box("host", el("p", { class: "muted", style: "margin:0 0 10px" }, "Open a room and invite players one at a time."), btn("host a room", () => { this.lastClosed = ""; this.host(); }, "accent")),
        box("join", el("p", { class: "muted", style: "margin:0 0 10px" }, "Paste the invite code the host sent you."), code,
          el("div", { class: "bar" }, btn("join", () => { this.lastClosed = ""; this.join(code.value.trim()); }, "accent")),
          this.error ? el("p", { class: "bad" }, this.error) : null)));
      return out;
    }
    const info = this.info || {};
    const host = info.host;
    if (!host && !info.welcomed && this.lite) {
      out.push(box("joining",
        el("p", { class: "muted" }, "connecting to the host…"),
        el("div", { class: "bar" }, btn("cancel", () => { this.leave(); this.refresh(); }, "danger")),
        this.error ? el("p", { class: "bad" }, this.error) : null));
      return out;
    }
    if (!host && !info.welcomed) {
      out.push(box("joining",
        el("p", { style: "margin:0 0 6px" }, "2  send this reply code back to the host:"),
        this.answerCode ? el("code", { class: "code" }, this.answerCode) : el("p", { class: "muted" }, "preparing…"),
        el("div", { class: "bar" }, this.answerCode ? btn("copy", () => navigator.clipboard?.writeText(this.answerCode)) : null, btn("cancel", () => { this.leave(); this.refresh(); }, "danger")),
        el("p", { class: "muted" }, "waiting for the host to connect…"),
        this.error ? el("p", { class: "bad" }, this.error) : null));
      return out;
    }
    const players = info.players || [];
    const teams = info.mode?.kind === "teams" ? info.mode.count : 0;
    out.push(box(`room · ${info.mode_name} · ${info.phase}${info.round ? ` · round ${info.round}` : ""}`,
      el("p", { class: "muted", style: "margin:0 0 8px" }, info.mode_about),
      el("table", { class: "t" },
        el("tr", {}, el("th", {}, "player"), el("th", {}, teams ? "team" : ""), el("th", {}, "ready"), el("th", {}, "score"), el("th", {}, "")),
        players.map((p) => el("tr", {},
          el("td", {}, p.id === info.me ? el("b", {}, `${p.name} (you)`) : p.name, p.connected ? "" : el("span", { class: "bad" }, "  offline"), p.alive || info.phase !== "playing" ? "" : el("span", { class: "bad" }, "  K.O.")),
          el("td", {}, teams ? (host ? seg(Array.from({ length: teams }, (_, i) => `T${i + 1}`), p.team, (i) => { this.room.set_team(p.id, i); }) : `T${p.team + 1}`) : ""),
          el("td", {}, p.ready ? el("span", { class: "good" }, "ready") : el("span", { class: "muted" }, "…")),
          el("td", { class: "n" }, String(p.score)),
          el("td", { style: "text-align:right" }, host && p.id !== info.me ? btn("kick", () => this.room.kick(p.id), "danger") : null)))),
      el("div", { class: "bar" },
        btn(info.ready ? "not ready" : "ready", () => { this.room.set_ready(!info.ready); }, info.ready ? "" : "accent"),
        host ? btn("start round", () => { const e = this.room.start(); if (e) { this.error = e; this.refresh(); } }, "accent") : null,
        host ? btn(info.auto_start ? "auto-start: on" : "auto-start: off", () => this.room.set_auto_start(!info.auto_start)) : null,
        this.playing() ? btn("back to the game", () => this.enterGame(), "accent") : null,
        btn("leave", () => { this.leave(); this.refresh(); }, "danger")),
      this.error ? el("p", { class: "bad" }, this.error) : null));
    out.push(this.rules(el, box, btn, seg, row));
    if (host) {
      out.push(box("invites",
        el("p", { class: "muted", style: "margin:0 0 8px" }, "One invite per player: send the link, then paste their reply code anywhere on this page."),
        ...this.invites.filter((i) => !i.connected).map((inv) => {
          const ans = field(inv.answer, "their reply code (RT1-…)", (v) => { inv.answer = v; }, { style: "width:100%", key: `answer${inv.link}` });
          return el("div", { style: "margin:10px 0 16px" },
            el("p", { style: "margin:0 0 4px" }, `invite #${inv.link}  1  send this code:`),
            inv.code ? el("code", { class: "code" }, inv.code) : el("p", { class: "muted" }, "preparing…"),
            el("div", { class: "bar" }, inv.code ? btn("copy invite link", () => navigator.clipboard?.writeText(inviteLink(inv.code)), "accent") : null,
              inv.code ? btn("copy code", () => navigator.clipboard?.writeText(inv.code)) : null),
            el("p", { style: "margin:10px 0 4px" }, "2  paste their reply:"), ans,
            el("div", { class: "bar" }, btn(inv.waiting ? "connecting…" : "connect", () => this.accept(inv, ans.value.trim()), "accent"),
              btn("drop", () => { inv.peer.close(); this.peers.delete(inv.link); this.invites = this.invites.filter((i) => i !== inv); this.refresh(); }, "danger")),
            inv.error ? el("p", { class: "bad" }, inv.error) : null);
        }),
        el("div", { class: "bar" }, btn("new invite", () => this.invite(), "accent"))));
    }
    const log = el("div", { class: "chatlog" }, JSON.parse(this.room.chat_log()).slice(-30).map((l) => el("div", { class: l.from === null || l.from === undefined ? "muted" : "" }, l.name ? `${l.name}: ${l.text}` : l.text)));
    const say = field(this.chatDraft, "say something", (v) => { this.chatDraft = v; }, { style: "flex:1", maxlength: 200, onkeydown: (e) => {
      if (e.key === "Enter" && e.target.value.trim()) { this.room.chat(e.target.value); this.chatDraft = ""; e.target.value = ""; }
    } });
    out.push(box("chat", log, el("div", { class: "bar" }, say)));
    return out;
  }
}
