export class SessionFeed {
  constructor(app) {
    this.app = app;
    this.s = app.session;
  }

  push(action, pressed, source) { this.s.push_input(action, pressed, source); }
  releaseAll() { this.s.release_all(); }
  board() { return this.s.board(); }
  stats() { return JSON.parse(this.s.stats()); }
  events() { return JSON.parse(this.s.events()); }
  history() { return this.s.history(); }
  inReplay() { return this.s.in_replay(); }
  replayInfo() { return JSON.parse(this.s.replay_info()); }
  title(st) { return st.mode; }

  opponents() {
    if (!this.s.versus()) return [];
    const st = JSON.parse(this.s.bot_stats());
    return [{
      id: "bot",
      name: "Cold Clear",
      board: () => this.s.bot_board(),
      stats: st,
      events: () => JSON.parse(this.s.bot_events()),
      history: () => this.s.bot_history(),
      bot: true,
    }];
  }
}

export class RoomFeed {
  constructor(app, room) {
    this.app = app;
    this.r = room;
  }

  watched() {
    if (this.r.has_game()) return -1;
    const info = this.app.net.info;
    return (info?.pair ?? info?.participants ?? [])[0] ?? -1;
  }

  push(action, pressed, source) { this.r.push_input(action, pressed, source); }
  releaseAll() { this.r.release_all(); }
  board() { return this.r.board(this.watched()); }
  stats() { return JSON.parse(this.r.stats(this.watched())); }
  events() {
    const w = this.watched();
    return JSON.parse(w < 0 ? this.r.events() : this.r.mirror_events(w));
  }
  history() { return this.r.history(this.watched()); }
  inReplay() { return false; }
  replayInfo() { return {}; }

  title() {
    const info = this.app.net.info;
    const w = this.watched();
    if (w >= 0) return `watching ${info?.players.find((p) => p.id === w)?.name ?? ""}`;
    return info?.mode_name ?? "LAN";
  }

  opponents() {
    const info = this.app.net.info;
    if (!info) return [];
    const me = info.me;
    const w = this.watched();
    let ids = info.participants.filter((p) => p !== me && p !== w);
    if (info.pair && info.pair.includes(me)) ids = info.pair.filter((p) => p !== me);
    else if (info.pair) ids = info.pair.filter((p) => p !== w);
    return ids.map((id) => {
      const p = info.players.find((x) => x.id === id) || { name: `#${id}`, team: 0, alive: true };
      return {
        id,
        name: p.name,
        team: p.team,
        alive: p.alive,
        board: () => this.r.board(id),
        stats: JSON.parse(this.r.stats(id)),
        events: () => JSON.parse(this.r.mirror_events(id)),
        history: () => this.r.history(id),
      };
    });
  }
}
