import { createSignal, createStore, flush, reconcile } from "solid-js";
import { Peer } from "./peer.js";
import { RoomFeed } from "./feeds.js";
import { SDF_INSTANT } from "./store.js";
import { base } from "./router.js";

export function inviteLink(code) {
  return `${location.origin}${base}#join=${code}`;
}

const HOST_LINK = 0;

export class Net {
  constructor(app) {
    this.app = app;
    this.room = null;
    this.info = null;
    this.infoText = "";
    this.peers = new Map();
    this.nextLink = 1;
    this.chatDraft = "";
    this.joinCode = "";
    this.chatInput = null;
    [this.infoNow, this.setInfoNow] = createSignal(null);
    [this.ui, this.setUi] = createStore({
      room: false, invites: [], answerCode: "", error: "", lastClosed: "",
      lite: false, chat: [], overlay: false, typing: false,
    });
  }

  put(fn) {
    this.setUi(fn);
  }

  patchInvite(link, fn) {
    this.put((s) => {
      const inv = s.invites.find((i) => i.link === link);
      if (inv) fn(inv);
    });
  }

  setError(e) {
    this.put((s) => { s.error = e || ""; });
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

  setInfo(info) {
    this.info = info;
    this.setInfoNow(info);
    this.put((s) => { s.room = !!this.room; });
  }

  host() {
    this.leave();
    const w = this.app.wasm;
    this.room = w.WebRoom.host(this.name(), Math.random() * 2 ** 52, this.app.settings.passthrough, ...this.handling());
    this.setInfo(JSON.parse(this.room.info()));
    this.invite();
  }

  invite() {
    const link = this.nextLink++;
    const peer = new Peer();
    this.peers.set(link, peer);
    this.put((s) => { s.invites.push({ link, code: "", answer: "", error: "", connected: false, waiting: false }); });
    peer.offer().then((sdp) => {
      const r = JSON.parse(this.app.wasm.code_from_sdp(sdp, this.app.settings.address || ""));
      this.patchInvite(link, (inv) => {
        inv.code = r.code || "";
        inv.error = r.error || "";
      });
    }).catch((e) => this.patchInvite(link, (inv) => { inv.error = String(e); }));
  }

  async accept(link, code) {
    const d = JSON.parse(this.app.wasm.sdp_from_code(code));
    if (d.error || d.offer) {
      this.patchInvite(link, (inv) => { inv.error = d.error || "that is an invite code; paste the code your friend sent back"; });
      return;
    }
    try {
      await this.peers.get(link).accept(d.sdp);
      this.patchInvite(link, (inv) => {
        inv.error = "";
        inv.waiting = true;
      });
    } catch (e) {
      this.patchInvite(link, (inv) => { inv.error = String(e); });
    }
  }

  removeInvite(link) {
    this.put((s) => {
      const i = s.invites.findIndex((x) => x.link === link);
      if (i >= 0) s.invites.splice(i, 1);
    });
  }

  drop(link) {
    this.peers.get(link)?.close();
    this.peers.delete(link);
    this.removeInvite(link);
  }

  async join(code) {
    const d = JSON.parse(this.app.wasm.sdp_from_code(code));
    if (d.error || !d.offer) {
      this.setError(d.error || "that is a reply code; paste the host's invite code");
      return;
    }
    this.leave();
    const w = this.app.wasm;
    this.room = w.WebRoom.join(this.name(), ...this.handling());
    this.setInfo(JSON.parse(this.room.info()));
    const peer = new Peer();
    this.peers.set(HOST_LINK, peer);
    this.put((s) => { s.lite = !!d.lite; });
    try {
      if (d.lite) {
        await peer.joinRoom(d.sdp);
        return;
      }
      const sdp = await peer.answer(d.sdp);
      const r = JSON.parse(w.code_from_sdp(sdp, this.app.settings.address || ""));
      this.put((s) => {
        s.answerCode = r.code || "";
        s.error = r.error || "";
      });
    } catch (e) {
      this.setError(String(e));
    }
  }

  leave() {
    if (!this.room) return;
    this.room.leave();
    this.flush();
    for (const p of this.peers.values()) p.close("left");
    this.peers.clear();
    this.room.free();
    this.room = null;
    this.app.feed = this.app.solo;
    this.setInfo(null);
    this.put((s) => {
      s.invites = [];
      s.lite = false;
      s.answerCode = "";
      s.overlay = false;
      s.typing = false;
    });
  }

  flush() {
    for (const [link, text] of JSON.parse(this.room.take_outgoing())) this.peers.get(link)?.send(text);
  }

  tick(dt) {
    const room = this.room;
    room.set_handling(...this.handling());
    for (const [link, peer] of this.peers) {
      if (room.is_host()) {
        const inv = this.ui.invites.find((i) => i.link === link);
        if (inv && !inv.connected && peer.state === "open") {
          this.patchInvite(link, (i) => { i.connected = true; });
          room.connect(link);
        }
      }
      for (const msg of peer.take()) room.receive(link, msg);
      if (peer.state === "closed" && (peer.opened || peer.lite)) {
        room.disconnect(link, peer.error);
        this.peers.delete(link);
        this.removeInvite(link);
      }
    }
    room.tick(dt);
    this.flush();
    for (const link of room.take_dropped()) {
      this.peers.get(link)?.close("removed");
      this.peers.delete(link);
      this.removeInvite(link);
    }
    let changed = false;
    for (const ev of JSON.parse(room.take_events())) {
      changed = true;
      if (ev.type === "round_started") this.enterGame();
      if (ev.type === "closed") this.put((s) => { s.lastClosed = ev.reason; });
    }
    const text = room.info();
    if (text === this.infoText && !changed) return;
    this.infoText = text;
    const info = JSON.parse(text);
    if (info.closed) {
      for (const p of this.peers.values()) p.close(info.closed);
      this.peers.clear();
      this.room.free();
      this.room = null;
      this.app.feed = this.app.solo;
      this.setInfo(null);
      this.put((s) => {
        s.lastClosed = info.closed;
        s.invites = [];
        s.overlay = false;
        s.typing = false;
      });
      if (this.app.playing) this.app.openMenu("lan");
      return;
    }
    this.setInfo(info);
    this.put((s) => { reconcile(JSON.parse(room.chat_log()), null)(s.chat); });
    if (this.app.playing) this.app.screen.dirty = true;
  }

  enterGame(push = true) {
    this.app.feed = new RoomFeed(this.app, this.room);
    this.app.screen.dropOpponents();
    this.put((s) => {
      s.overlay = true;
      s.chat = JSON.parse(this.room.chat_log());
    });
    this.app.enterRoomGame(push);
  }

  chatKey(e) {
    if (!this.ui.overlay || (e.code !== "Enter" && e.code !== "KeyT")) return false;
    this.app.input.releaseAll();
    this.put((s) => { s.typing = true; });
    flush();
    this.chatInput?.focus();
    e.preventDefault();
    return true;
  }

  closeChat(send) {
    const input = this.chatInput;
    if (send && input.value.trim()) this.room?.chat(input.value);
    input.value = "";
    this.put((s) => { s.typing = false; });
    input.blur();
  }

  options() {
    if (!this.opts) this.opts = JSON.parse(this.app.wasm.room_options());
    return this.opts;
  }

  setRules(change) {
    const next = { ...(this.info?.settings || {}), ...change };
    this.setError(this.room.set_settings(JSON.stringify(next)));
  }

  setMode(kind, count) {
    this.setError(this.room.set_mode(kind, count));
  }
}
