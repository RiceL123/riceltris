/** Another player, or the bot. Its stats are only fetched if something reads them, and once at most. */
class Opponent {
  constructor(fields, readStats) {
    Object.assign(this, fields);
    this.readStats = readStats;
  }

  get stats() {
    return (this.read ??= JSON.parse(this.readStats()));
  }
}

export class SessionFeed {
  constructor(app) {
    this.app = app;
    this.s = app.session;
  }

  push(action, pressed, source) { this.s.push_input(action, pressed, source); }
  releaseAll() { this.s.release_all(); }
  board() { return this.s.board(); }
  stats() { return JSON.parse(this.s.stats()); }
  events(fx, now) { return JSON.parse(this.s.events_fx(fx, now)); }
  history() { return this.s.history(); }
  inReplay() { return this.s.in_replay(); }
  replayInfo() { return JSON.parse(this.s.replay_info()); }
  // The name under your board: who is playing it where there is another to tell it from, and else the mode.
  title(st) { return this.s.versus() ? this.app.settings.name.trim() || "You" : st.mode; }

  opponents() {
    if (!this.s.versus()) return [];
    return [new Opponent({
      id: "bot",
      name: "Cold Clear",
      board: () => this.s.bot_board(),
      events: (fx, now) => JSON.parse(this.s.bot_events_fx(fx, now)),
      history: () => this.s.bot_history(),
      bot: true,
    }, () => this.s.bot_stats())];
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
  events(fx, now) {
    const w = this.watched();
    return JSON.parse(w < 0 ? this.r.events_fx(fx, now) : this.r.mirror_events_fx(w, fx, now));
  }
  history() { return this.r.history(this.watched()); }
  inReplay() { return false; }
  replayInfo() { return {}; }

  title() {
    const info = this.app.net.info;
    const w = this.watched();
    if (w >= 0) return `watching ${info?.players.find((p) => p.id === w)?.name ?? ""}`;
    return info?.players.find((p) => p.id === info.me)?.name ?? this.app.net.name();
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
      return new Opponent({
        id,
        name: p.name,
        team: p.team,
        alive: p.alive,
        board: () => this.r.board(id),
        events: (fx, now) => JSON.parse(this.r.mirror_events_fx(id, fx, now)),
        history: () => this.r.history(id),
      }, () => this.r.stats(id));
    });
  }
}
