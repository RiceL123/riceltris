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

  push(action, pressed, source) { this.r.push_input(action, pressed, source); }
  releaseAll() { this.r.release_all(); }
  board() { return this.r.board(-1); }
  stats() { return JSON.parse(this.r.stats(-1)); }
  events() { return JSON.parse(this.r.events()); }
  history() { return this.r.history(-1); }
  inReplay() { return false; }
  replayInfo() { return {}; }
  title() { return this.app.net.info?.mode_name ?? "LAN"; }

  opponents() {
    const info = this.app.net.info;
    if (!info) return [];
    const me = info.me;
    let ids = info.participants.filter((p) => p !== me);
    if (info.pair && info.pair.includes(me)) ids = info.pair.filter((p) => p !== me);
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
