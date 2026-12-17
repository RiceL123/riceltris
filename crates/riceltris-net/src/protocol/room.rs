use std::collections::{BTreeMap, BTreeSet, VecDeque};

use riceltris_core::piece::ActivePiece;
use riceltris_core::rng::Rng;
use riceltris_core::{ActionEvent, Config, Game, GameAction, GameEvent, GameState};
use serde::{Deserialize, Serialize};

use super::{
    Bracket, GAME_VERSION, Handling, Ledger, MAX_PLAYERS, Message, Mirror, PROTOCOL_VERSION, Passthrough, RULES_REVISION, RoomSettings, Rules,
    clean_chat, clean_name, op_line, splitmix,
};

pub type PlayerId = u8;
pub type LinkId = u32;
pub const HOST_LINK: LinkId = 0;
pub const HOST_PLAYER: PlayerId = 0;
const FRAME_INTERVAL_MS: f64 = 16.0;
const SILENCE_LIMIT_MS: f64 = 10_000.0;
const PING_INTERVAL_MS: f64 = 1_000.0;
const CHAT_BURST: f64 = 5.0;
const CHAT_REFILL_PER_SEC: f64 = 1.0;
const CHAT_LOG_LINES: usize = 200;
const MAX_GARBAGE_PER_ATTACK: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mode {
    FreeForAll,
    Teams { count: u8 },
    Knockout { first_to: u8 },
}

impl Mode {
    pub const MAX_TEAMS: u8 = 4;
    pub const MAX_FIRST_TO: u8 = 9;

    pub fn name(self) -> String {
        match self {
            Mode::FreeForAll => "Free for all".into(),
            Mode::Teams { count } => format!("{count} teams"),
            Mode::Knockout { first_to: 1 } => "Knockout".into(),
            Mode::Knockout { first_to } => format!("Knockout, first to {first_to}"),
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Mode::FreeForAll => "last one standing wins; you attack whoever attacked you last",
            Mode::Teams { .. } => "last team standing wins; attacks go to a random opponent",
            Mode::Knockout { .. } => "a bracket of 1v1 matches; the others watch",
        }
    }

    fn teams(self) -> u8 {
        match self {
            Mode::Teams { count } => count.clamp(2, Self::MAX_TEAMS),
            _ => 0,
        }
    }

    fn clamped(self) -> Self {
        match self {
            Mode::FreeForAll => Mode::FreeForAll,
            Mode::Teams { count } => Mode::Teams { count: count.clamp(2, Self::MAX_TEAMS) },
            Mode::Knockout { first_to } => Mode::Knockout { first_to: first_to.clamp(1, Self::MAX_FIRST_TO) },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomPhase {
    Lobby,
    Playing,
    RoundOver,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub team: u8,
    pub alive: bool,
    pub ready: bool,
    pub connected: bool,
    pub playing: bool,
    pub score: u32,
    pub place: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInfo {
    pub mode: Mode,
    pub passthrough: Passthrough,
    pub settings: RoomSettings,
    pub phase: RoomPhase,
    pub round: u32,
    pub players: Vec<Player>,
    pub winners: Vec<PlayerId>,
    pub bracket: Option<Bracket>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub from: Option<PlayerId>,
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomEvent {
    Welcomed,
    Refused(String),
    Joined(PlayerId),
    Left(PlayerId),
    Chat(ChatLine),
    RoundStarted(u32),
    Eliminated(PlayerId),
    RoundOver { winners: Vec<PlayerId> },
    Finished,
    Closed(String),
}

struct Link {
    player: Option<PlayerId>,
    rules: u32,
    quiet_ms: f64,
    chat_tokens: f64,
}

impl Link {
    fn new() -> Self {
        Self { player: None, rules: 0, quiet_ms: 0.0, chat_tokens: CHAT_BURST }
    }
}

pub struct Room {
    host: bool,
    me: Option<PlayerId>,
    name: String,
    handling: Handling,
    rules: Rules,
    seed: u64,
    info: RoomInfo,
    links: BTreeMap<LinkId, Link>,
    outbox: Vec<(LinkId, String)>,
    dropped: Vec<LinkId>,
    closed: Option<String>,
    round: u32,
    round_seed: u64,
    round_handling: Handling,
    game: Option<Game>,
    mirrors: BTreeMap<PlayerId, Mirror>,
    participants: Vec<PlayerId>,
    targets: BTreeMap<PlayerId, PlayerId>,
    announced: BTreeMap<PlayerId, BTreeSet<PlayerId>>,
    ledgers: BTreeMap<PlayerId, Ledger>,
    sent_ops: usize,
    sent_step: u64,
    chat: VecDeque<ChatLine>,
    chat_tokens: f64,
    events: Vec<RoomEvent>,
    ping_ms: f64,
    rng: Rng,
    ready: bool,
    auto_start: bool,
    dirty: bool,
    next_id: PlayerId,
}

impl Room {
    pub fn host(name: &str, config: &Config, seed: u64, passthrough: Passthrough) -> Self {
        let mut r = Self::new(true, name, config, seed);
        r.rules.passthrough = passthrough;
        r.info.passthrough = passthrough;
        r.me = Some(HOST_PLAYER);
        let name = if r.name.is_empty() { "Host".to_string() } else { r.name.clone() };
        r.info.players.push(Player {
            id: HOST_PLAYER,
            name,
            team: 0,
            alive: false,
            ready: false,
            connected: true,
            playing: false,
            score: 0,
            place: None,
        });
        r
    }

    pub fn join(name: &str, config: &Config) -> Self {
        let mut r = Self::new(false, name, config, 0);
        r.links.insert(HOST_LINK, Link::new());
        r.send(HOST_LINK, &r.hello());
        r
    }

    fn new(host: bool, name: &str, config: &Config, seed: u64) -> Self {
        Self {
            host,
            me: None,
            name: clean_name(name),
            handling: Handling::of(config),
            rules: Rules::of(config),
            seed,
            info: RoomInfo {
                mode: Mode::FreeForAll,
                passthrough: Passthrough::Full,
                settings: RoomSettings::of(config),
                phase: RoomPhase::Lobby,
                round: 0,
                players: Vec::new(),
                winners: Vec::new(),
                bracket: None,
            },
            links: BTreeMap::new(),
            outbox: Vec::new(),
            dropped: Vec::new(),
            closed: None,
            round: 0,
            round_seed: 0,
            round_handling: Handling::of(config),
            game: None,
            mirrors: BTreeMap::new(),
            participants: Vec::new(),
            targets: BTreeMap::new(),
            announced: BTreeMap::new(),
            ledgers: BTreeMap::new(),
            sent_ops: 0,
            sent_step: 0,
            chat: VecDeque::new(),
            chat_tokens: CHAT_BURST,
            events: Vec::new(),
            ping_ms: 0.0,
            rng: Rng::new(splitmix(seed ^ 0x5EED)),
            ready: false,
            auto_start: false,
            dirty: false,
            next_id: 1,
        }
    }

    fn hello(&self) -> Message {
        Message::Hello { protocol: PROTOCOL_VERSION, game: GAME_VERSION.into(), name: self.name.clone(), rules: RULES_REVISION }
    }

    pub fn is_host(&self) -> bool {
        self.host
    }

    pub fn me(&self) -> Option<PlayerId> {
        self.me
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn info(&self) -> &RoomInfo {
        &self.info
    }

    pub fn players(&self) -> &[Player] {
        &self.info.players
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.info.players.iter().find(|p| p.id == id)
    }

    pub fn player_name(&self, id: PlayerId) -> String {
        self.player(id).map_or_else(|| format!("Player {id}"), |p| p.name.clone())
    }

    pub fn phase(&self) -> RoomPhase {
        self.info.phase
    }

    pub fn mode(&self) -> Mode {
        self.info.mode
    }

    pub fn passthrough(&self) -> Passthrough {
        self.info.passthrough
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn winners(&self) -> &[PlayerId] {
        &self.info.winners
    }

    pub fn bracket(&self) -> Option<&Bracket> {
        self.info.bracket.as_ref()
    }

    pub fn current_pair(&self) -> Option<(PlayerId, PlayerId)> {
        match self.info.mode {
            Mode::Knockout { .. } => self.bracket().and_then(|b| b.current_pair().or_else(|| b.active_pair())),
            _ => None,
        }
    }

    pub fn standings(&self) -> Vec<(PlayerId, u32)> {
        if let (Mode::Knockout { .. }, Some(b)) = (self.info.mode, self.bracket()) {
            return b.standings();
        }
        let mut out: Vec<(PlayerId, u32)> =
            self.info.players.iter().filter(|p| p.playing).map(|p| (p.id, p.place.unwrap_or(1))).collect();
        out.sort_by_key(|&(id, place)| (place, std::cmp::Reverse(self.player(id).map_or(0, |p| p.score))));
        out
    }

    pub fn participants(&self) -> &[PlayerId] {
        &self.participants
    }

    pub fn target_of(&self, player: PlayerId) -> Option<PlayerId> {
        self.targets.get(&player).copied()
    }

    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    pub fn mirror(&self, player: PlayerId) -> Option<&Game> {
        self.mirrors.get(&player).map(|m| &m.game)
    }

    pub fn board(&self, player: PlayerId) -> Option<&Game> {
        if Some(player) == self.me { self.game() } else { self.mirror(player) }
    }

    pub fn chat_log(&self) -> impl Iterator<Item = &ChatLine> {
        self.chat.iter()
    }

    pub fn closed(&self) -> Option<&str> {
        self.closed.as_deref()
    }

    pub fn welcomed(&self) -> bool {
        self.me.is_some()
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn auto_start(&self) -> bool {
        self.auto_start
    }

    pub fn take_outgoing(&mut self) -> Vec<(LinkId, String)> {
        std::mem::take(&mut self.outbox)
    }

    pub fn take_dropped(&mut self) -> Vec<LinkId> {
        std::mem::take(&mut self.dropped)
    }

    pub fn take_events(&mut self) -> Vec<RoomEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn drain_game_events(&mut self) -> Vec<GameEvent> {
        self.game.as_mut().map(|g| g.drain_events().collect()).unwrap_or_default()
    }

    pub fn drain_mirror_events(&mut self, player: PlayerId) -> Vec<GameEvent> {
        self.mirrors.get_mut(&player).map(|m| m.game.drain_events().collect()).unwrap_or_default()
    }

    pub fn set_handling(&mut self, config: &Config) {
        self.handling = Handling::of(config);
    }

    pub fn push_input(&mut self, ev: ActionEvent) {
        if ev.action == GameAction::Restart || self.closed.is_some() {
            return;
        }
        if let Some(g) = &mut self.game {
            g.push_input(ev);
        }
    }

    pub fn resume_hold(&mut self, action: GameAction, source_id: u8, held_ms: f64) {
        if action == GameAction::Restart || self.closed.is_some() {
            return;
        }
        if let Some(g) = &mut self.game {
            g.resume_hold(action, source_id, held_ms);
        }
    }

    pub fn place_piece(&mut self, target: ActivePiece, spun: bool) -> bool {
        self.closed.is_none() && self.game.as_mut().is_some_and(|g| g.place_piece(target, spun))
    }

    pub fn release_all(&mut self) {
        if let Some(g) = &mut self.game {
            g.release_all();
        }
    }

    pub fn set_ready(&mut self, ready: bool) {
        if self.closed.is_some() || self.ready == ready {
            return;
        }
        self.ready = ready;
        if self.host {
            if let Some(p) = self.player_mut(HOST_PLAYER) {
                p.ready = ready;
            }
            self.dirty = true;
            self.after();
        } else {
            self.send(HOST_LINK, &Message::Ready { ready });
        }
    }

    pub fn set_auto_start(&mut self, on: bool) {
        self.auto_start = on;
        self.after();
    }

    pub fn chat(&mut self, text: &str) {
        if self.closed.is_some() {
            return;
        }
        let text = clean_chat(text);
        if text.is_empty() {
            return;
        }
        if self.chat_tokens < 1.0 {
            self.note("slow down: you are sending messages too fast");
            return;
        }
        self.chat_tokens -= 1.0;
        if self.host {
            self.broadcast(None, &Message::Chat { from: Some(HOST_PLAYER), text: text.clone() });
            self.push_chat(Some(HOST_PLAYER), text);
        } else {
            self.send(HOST_LINK, &Message::Chat { from: None, text });
        }
    }

    pub fn set_mode(&mut self, mode: Mode) -> Result<(), String> {
        self.host_settings()?;
        let mode = mode.clamped();
        if mode == self.info.mode {
            return Ok(());
        }
        self.info.mode = mode;
        self.info.bracket = None;
        self.info.winners.clear();
        self.info.phase = RoomPhase::Lobby;
        let teams = mode.teams();
        for (i, p) in self.info.players.iter_mut().enumerate() {
            p.score = 0;
            p.place = None;
            p.team = if teams > 0 { (i % teams as usize) as u8 } else { 0 };
        }
        self.prune();
        self.notice(format!("the host chose {}", mode.name()));
        self.dirty = true;
        self.after();
        Ok(())
    }

    pub fn set_passthrough(&mut self, passthrough: Passthrough) -> Result<(), String> {
        self.host_rules()?;
        if passthrough == self.info.passthrough {
            return Ok(());
        }
        self.info.passthrough = passthrough;
        self.rules_changed(format!("passthrough {}", passthrough.name()));
        Ok(())
    }

    pub fn settings(&self) -> &RoomSettings {
        &self.info.settings
    }

    pub fn set_settings(&mut self, settings: RoomSettings) -> Result<(), String> {
        self.host_rules()?;
        let settings = settings.validated()?;
        if settings == self.info.settings {
            return Ok(());
        }
        let needs = settings.revision();
        if let Some(p) = self.links.values().filter(|l| l.rules < needs).find_map(|l| l.player) {
            return Err(format!("{} has an older riceltris that can't play without hold, with fewer previews or with instant gravity", self.player_name(p)));
        }
        let changes = settings.changes(&self.info.settings);
        self.info.settings = settings;
        self.rules_changed(changes);
        Ok(())
    }

    fn rules_changed(&mut self, what: String) {
        let when = if self.info.phase == RoomPhase::Playing { " from the next round" } else { "" };
        self.notice(format!("the host set {what}{when}"));
        self.dirty = true;
        self.after();
    }

    fn host_rules(&self) -> Result<(), String> {
        if !self.host {
            return Err("only the host can change the room".into());
        }
        if self.closed.is_some() {
            return Err("the room is closed".into());
        }
        Ok(())
    }

    pub fn set_team(&mut self, player: PlayerId, team: u8) -> Result<(), String> {
        self.host_settings()?;
        let teams = self.info.mode.teams();
        if teams == 0 {
            return Err("teams are only used in team mode".into());
        }
        let p = self.player_mut(player).ok_or("no such player")?;
        p.team = team % teams;
        self.dirty = true;
        self.after();
        Ok(())
    }

    fn host_settings(&self) -> Result<(), String> {
        if !self.host {
            return Err("only the host can change the room".into());
        }
        if self.closed.is_some() {
            return Err("the room is closed".into());
        }
        if self.info.phase == RoomPhase::Playing {
            return Err("wait for the round to end".into());
        }
        Ok(())
    }

    pub fn kick(&mut self, player: PlayerId) -> Result<(), String> {
        if !self.host || player == HOST_PLAYER {
            return Err("only the host can remove other players".into());
        }
        let name = self.player_name(player);
        match self.link_of(player) {
            Some(link) => {
                self.send(link, &Message::Bye { reason: Some("the host removed you from the room".into()) });
                self.drop_link(link, format!("{name} was removed by the host"));
            }
            None => {
                self.info.players.retain(|p| p.id != player || p.playing && self.info.phase == RoomPhase::Playing);
                self.dirty = true;
            }
        }
        self.after();
        Ok(())
    }

    pub fn leave(&mut self) {
        if self.closed.is_some() {
            return;
        }
        if self.host {
            self.broadcast(None, &Message::Bye { reason: Some("the host closed the room".into()) });
            self.close("you closed the room".into());
        } else {
            self.send(HOST_LINK, &Message::Bye { reason: None });
            self.close("you left the room".into());
        }
    }

    pub fn connect(&mut self, link: LinkId) {
        if !self.host || self.closed.is_some() || self.links.contains_key(&link) {
            return;
        }
        self.links.insert(link, Link::new());
        let hello = self.hello();
        self.send(link, &hello);
    }

    pub fn disconnect(&mut self, link: LinkId, reason: &str) {
        if self.closed.is_some() {
            return;
        }
        if self.host {
            if let Some(name) = self.links.get(&link).and_then(|l| l.player).map(|p| self.player_name(p)) {
                self.drop_link(link, format!("{name} disconnected ({reason})"));
            } else {
                self.links.remove(&link);
            }
            self.after();
        } else {
            self.close(reason.into());
        }
    }

    pub fn tick(&mut self, dt: f64) {
        if self.closed.is_some() {
            return;
        }
        let ms = dt.max(0.0) * 1000.0;
        let refill = dt.max(0.0) * CHAT_REFILL_PER_SEC;
        self.chat_tokens = (self.chat_tokens + refill).min(CHAT_BURST);
        let mut silent = Vec::new();
        for (&id, l) in &mut self.links {
            l.chat_tokens = (l.chat_tokens + refill).min(CHAT_BURST);
            if l.player.is_some() {
                l.quiet_ms += ms;
                if l.quiet_ms > SILENCE_LIMIT_MS {
                    silent.push(id);
                }
            }
        }
        for link in silent {
            if self.host {
                let name = self.links.get(&link).and_then(|l| l.player).map(|p| self.player_name(p)).unwrap_or_default();
                self.drop_link(link, format!("{name} stopped responding"));
            } else {
                return self.close("the host stopped responding".into());
            }
        }
        self.ping_ms += ms;
        if self.ping_ms >= PING_INTERVAL_MS && self.me.is_some() {
            self.ping_ms = 0.0;
            self.broadcast(None, &Message::Ping);
        }
        if let Some(g) = &mut self.game {
            g.tick(dt);
        }
        self.settle();
        self.flush();
        if self.host {
            self.check_round();
        }
        self.after();
    }

    fn after(&mut self) {
        if !self.host || self.closed.is_some() {
            return;
        }
        if self.auto_start
            && self.info.phase != RoomPhase::Playing
            && self.connected().len() >= 2
            && self.info.players.iter().filter(|p| p.connected).all(|p| p.ready)
        {
            let _ = self.start();
        }
        if self.dirty {
            self.dirty = false;
            let room = self.info.clone();
            self.broadcast(None, &Message::Roster { room });
        }
    }

    pub fn start(&mut self) -> Result<(), String> {
        if !self.host {
            return Err("only the host can start a round".into());
        }
        if self.closed.is_some() {
            return Err("the room is closed".into());
        }
        if self.info.phase == RoomPhase::Playing {
            return Err("a round is already being played".into());
        }
        self.prune();
        let connected = self.connected();
        let participants = match self.info.mode {
            Mode::FreeForAll => connected,
            Mode::Teams { .. } => {
                let teams: BTreeSet<u8> = connected.iter().filter_map(|&p| self.player(p).map(|p| p.team)).collect();
                if teams.len() < 2 {
                    return Err("put players on at least two teams".into());
                }
                connected
            }
            Mode::Knockout { first_to } => {
                if self.info.bracket.as_ref().is_none_or(|b| b.champion().is_some()) {
                    if connected.len() < 2 {
                        return Err("at least two players are needed".into());
                    }
                    self.info.bracket = Some(Bracket::new(&connected, first_to as u32));
                    for p in &mut self.info.players {
                        p.score = 0;
                    }
                }
                let gone: Vec<PlayerId> = self.info.players.iter().filter(|p| !p.connected).map(|p| p.id).collect();
                let Some(b) = self.info.bracket.as_mut() else { return Err("no bracket".into()) };
                for p in gone {
                    b.forfeit(p);
                }
                match b.begin() {
                    Some((a, b)) => vec![a, b],
                    None => return Err("the tournament is over".into()),
                }
            }
        };
        if participants.len() < 2 {
            return Err("at least two players are needed".into());
        }
        self.settle();
        self.flush();
        let round = self.round + 1;
        let seed = splitmix(self.seed.wrapping_add(round as u64));
        for p in &mut self.info.players {
            p.playing = participants.contains(&p.id);
            p.alive = p.playing;
            p.place = None;
            p.ready = false;
        }
        self.info.winners.clear();
        self.info.phase = RoomPhase::Playing;
        self.info.round = round;
        self.participants = participants.clone();
        self.targets.clear();
        self.announced.clear();
        let mut targets = Vec::new();
        for &p in &participants {
            if let Some(t) = self.pick_target(p) {
                self.targets.insert(p, t);
                self.announced.entry(p).or_default().insert(t);
                targets.push((p, t));
            }
        }
        self.rules.passthrough = self.info.passthrough;
        let settings = self.info.settings.clone();
        self.rules.adopt(&settings);
        let rules = self.rules.clone();
        self.broadcast(None, &Message::Start { round, seed, rules: rules.clone(), players: participants.clone(), targets: targets.clone() });
        self.begin(round, seed, rules, participants, targets)?;
        self.dirty = true;
        self.after();
        Ok(())
    }

    fn begin(
        &mut self,
        round: u32,
        seed: u64,
        rules: Rules,
        players: Vec<PlayerId>,
        targets: Vec<(PlayerId, PlayerId)>,
    ) -> Result<(), String> {
        self.round = round;
        self.round_seed = seed;
        self.rules = rules;
        self.participants = players;
        self.targets = targets.into_iter().collect();
        self.mirrors.clear();
        self.ledgers.clear();
        self.sent_ops = 0;
        self.sent_step = 0;
        self.ready = false;
        self.game = None;
        if let Some(me) = self.me.filter(|m| self.participants.contains(m)) {
            let config = self.rules.config(self.handling)?;
            self.game = Some(Game::new(config, seed));
            self.round_handling = self.handling;
            let handling = self.handling;
            if self.host {
                self.broadcast(None, &Message::Play { round, from: Some(me), handling });
            } else {
                self.send(HOST_LINK, &Message::Play { round, from: None, handling });
            }
        }
        self.events.push(RoomEvent::RoundStarted(round));
        Ok(())
    }

    pub fn receive(&mut self, link: LinkId, text: &str) {
        if self.closed.is_some() {
            return;
        }
        if self.host {
            self.host_receive(link, text);
            self.after();
        } else {
            self.join_receive(text);
        }
    }

    fn host_receive(&mut self, link: LinkId, text: &str) {
        let Some(l) = self.links.get_mut(&link) else { return };
        l.quiet_ms = 0.0;
        let player = l.player;
        let msg = match serde_json::from_str::<Message>(text) {
            Ok(m) => m,
            Err(e) => return self.kick_link(link, format!("sent an unreadable message ({e})")),
        };
        let Some(p) = player else {
            return match msg {
                Message::Hello { protocol, game, name, rules } => self.admit(link, protocol, game, name, rules),
                Message::Ping => {}
                Message::Bye { .. } => {
                    self.links.remove(&link);
                    self.dropped.push(link);
                }
                _ => self.kick_link(link, "did not introduce itself".into()),
            };
        };
        let round = self.round;
        match msg {
            Message::Hello { .. } | Message::Ping => {}
            Message::Bye { .. } => {
                let name = self.player_name(p);
                self.drop_link(link, format!("{name} left"));
            }
            Message::Ready { ready } => {
                if let Some(pl) = self.player_mut(p)
                    && pl.ready != ready
                {
                    pl.ready = ready;
                    self.dirty = true;
                }
            }
            Message::Play { round: r, handling, .. } if r == round && self.participants.contains(&p) => {
                match Mirror::new(&self.rules, self.round_seed, handling) {
                    Ok(m) => {
                        self.mirrors.insert(p, m);
                        self.broadcast(Some(link), &Message::Play { round, from: Some(p), handling });
                    }
                    Err(e) => self.kick_link(link, e),
                }
            }
            Message::Frame { round: r, step, ops, .. } if r == round => {
                let Some(m) = self.mirrors.get_mut(&p) else { return };
                match m.feed(step, &ops) {
                    Ok(()) => self.broadcast(Some(link), &Message::Frame { round, from: Some(p), step, ops }),
                    Err(e) => self.kick_link(link, format!("sent {e}")),
                }
            }
            Message::Attack { round: r, to, lines, seen, .. } if r == round => {
                if let Err(e) = self.route_attack(p, to, lines, seen) {
                    self.kick_link(link, e);
                }
            }
            Message::Chat { text, .. } => self.relay_chat(link, p, &text),
            Message::Play { .. } | Message::Frame { .. } | Message::Attack { .. } => {}
            Message::Welcome { .. }
            | Message::Roster { .. }
            | Message::Start { .. }
            | Message::Target { .. }
            | Message::Notice { .. } => self.kick_link(link, "sent a message only the host may send".into()),
        }
    }

    fn admit(&mut self, link: LinkId, protocol: u32, game: String, name: String, rules: u32) {
        let refuse = if protocol != PROTOCOL_VERSION {
            Some(format!(
                "the room speaks multiplayer protocol v{PROTOCOL_VERSION}, the player speaks v{protocol}; everyone needs the same riceltris version ({GAME_VERSION})"
            ))
        } else if game != GAME_VERSION {
            Some(format!("the room runs riceltris {GAME_VERSION}, the player runs {game}; everyone needs the same version"))
        } else if rules < self.info.settings.revision() {
            Some("this room's rules for hold, previews or gravity need the newest riceltris".into())
        } else if self.connected().len() >= MAX_PLAYERS {
            Some(format!("the room is full ({MAX_PLAYERS} players)"))
        } else {
            None
        };
        if let Some(reason) = refuse {
            self.send(link, &Message::Bye { reason: Some(reason.clone()) });
            self.links.remove(&link);
            self.dropped.push(link);
            self.note(&format!("a player could not join: {reason}"));
            self.events.push(RoomEvent::Refused(reason));
            return;
        }
        let Some(id) = (self.next_id..=PlayerId::MAX).chain(1..self.next_id).find(|&i| self.player(i).is_none()) else {
            return;
        };
        self.next_id = id.checked_add(1).unwrap_or(1);
        let name = match clean_name(&name) {
            n if n.is_empty() => format!("Player {id}"),
            n => n,
        };
        let teams = self.info.mode.teams();
        let team = (0..teams)
            .min_by_key(|t| self.info.players.iter().filter(|p| p.connected && p.team == *t).count())
            .unwrap_or(0);
        self.info.players.push(Player {
            id,
            name: name.clone(),
            team,
            alive: false,
            ready: false,
            connected: true,
            playing: false,
            score: 0,
            place: None,
        });
        if let Some(l) = self.links.get_mut(&link) {
            l.player = Some(id);
            l.rules = rules;
        }
        self.send(link, &Message::Welcome { you: id });
        let room = self.info.clone();
        self.broadcast(None, &Message::Roster { room });
        self.events.push(RoomEvent::Joined(id));
        self.notice(format!("{name} joined"));
        if self.round > 0 && self.info.phase != RoomPhase::Lobby {
            self.catch_up(link);
        }
    }

    fn catch_up(&mut self, link: LinkId) {
        let round = self.round;
        let targets: Vec<(PlayerId, PlayerId)> = self.targets.iter().map(|(&a, &b)| (a, b)).collect();
        let start = Message::Start {
            round,
            seed: self.round_seed,
            rules: self.rules.clone(),
            players: self.participants.clone(),
            targets,
        };
        let mut msgs = vec![start];
        if let Some(g) = &self.game {
            msgs.push(Message::Play { round, from: Some(HOST_PLAYER), handling: self.round_handling });
            msgs.push(Message::Frame { round, from: Some(HOST_PLAYER), step: g.steps(), ops: g.log().iter().map(op_line).collect() });
        }
        for (&p, m) in &self.mirrors {
            msgs.push(Message::Play { round, from: Some(p), handling: m.handling });
            msgs.push(Message::Frame { round, from: Some(p), step: m.target, ops: m.backlog() });
        }
        for m in msgs {
            self.send(link, &m);
        }
    }

    fn relay_chat(&mut self, link: LinkId, player: PlayerId, text: &str) {
        let text = clean_chat(text);
        if text.is_empty() {
            return;
        }
        let Some(l) = self.links.get_mut(&link) else { return };
        if l.chat_tokens < 1.0 {
            self.send(link, &Message::Notice { text: "slow down: you are sending messages too fast".into() });
            return;
        }
        l.chat_tokens -= 1.0;
        self.broadcast(None, &Message::Chat { from: Some(player), text: text.clone() });
        self.push_chat(Some(player), text);
    }

    fn route_attack(&mut self, from: PlayerId, to: PlayerId, lines: u32, seen: u32) -> Result<(), String> {
        if lines == 0 || !self.alive(from) || !self.participants.contains(&from) {
            return Ok(());
        }
        let allowed = to != from
            && self.participants.contains(&to)
            && self.announced.get(&from).is_some_and(|s| s.contains(&to))
            && (self.info.mode.teams() == 0 || self.team(from) != self.team(to));
        if !allowed {
            return Err(format!("attacked player {to}, who is not its target"));
        }
        let round = self.round;
        let skip = self.link_of(from);
        self.broadcast(skip, &Message::Attack { round, from: Some(from), to, lines, seen });
        if Some(to) == self.me {
            self.apply_attack(from, lines, seen);
        }
        match self.info.mode {
            Mode::FreeForAll => {
                if self.alive(to) && self.targets.get(&to) != Some(&from) {
                    self.set_target(to, from);
                }
            }
            Mode::Teams { .. } => {
                if let Some(t) = self.pick_target(from)
                    && self.targets.get(&from) != Some(&t)
                {
                    self.set_target(from, t);
                }
            }
            Mode::Knockout { .. } => {}
        }
        Ok(())
    }

    fn apply_attack(&mut self, from: PlayerId, lines: u32, seen: u32) {
        let ledger = self.ledgers.entry(from).or_default();
        ledger.received += lines;
        let cancelled = match self.rules.passthrough {
            Passthrough::Full => 0,
            Passthrough::Zero => ledger.cancel(lines, seen),
        };
        if let Some(g) = &mut self.game {
            g.receive_garbage((lines - cancelled).min(MAX_GARBAGE_PER_ATTACK));
        }
    }

    fn set_target(&mut self, player: PlayerId, target: PlayerId) {
        self.targets.insert(player, target);
        self.announced.entry(player).or_default().insert(target);
        let round = self.round;
        self.broadcast(None, &Message::Target { round, player, target });
    }

    fn pick_target(&mut self, player: PlayerId) -> Option<PlayerId> {
        let team = self.team(player);
        let teams = self.info.mode.teams() > 0;
        let options: Vec<PlayerId> = self
            .participants
            .iter()
            .copied()
            .filter(|&q| q != player && self.alive(q) && (!teams || self.team(q) != team))
            .collect();
        if options.is_empty() {
            return None;
        }
        Some(options[self.rng.below(options.len() as u32) as usize])
    }

    fn check_round(&mut self) {
        if self.info.phase != RoomPhase::Playing {
            return;
        }
        let out: Vec<PlayerId> = self
            .participants
            .iter()
            .copied()
            .filter(|&p| self.alive(p) && (self.topped_out(p) || !self.player(p).is_some_and(|pl| pl.connected)))
            .collect();
        if !out.is_empty() {
            let alive_before = self.participants.iter().filter(|&&p| self.alive(p)).count();
            let place = (alive_before - out.len() + 1) as u32;
            for &p in &out {
                if let Some(pl) = self.player_mut(p) {
                    pl.alive = false;
                    pl.place = Some(place);
                }
                self.events.push(RoomEvent::Eliminated(p));
            }
            self.dirty = true;
            let alive: Vec<PlayerId> = self.participants.iter().copied().filter(|&p| self.alive(p)).collect();
            for p in alive {
                if self.targets.get(&p).is_none_or(|t| !self.alive(*t))
                    && let Some(t) = self.pick_target(p)
                {
                    self.set_target(p, t);
                }
            }
        }
        let alive: Vec<PlayerId> = self.participants.iter().copied().filter(|&p| self.alive(p)).collect();
        let over = if self.info.mode.teams() > 0 {
            alive.iter().map(|&p| self.team(p)).collect::<BTreeSet<u8>>().len() <= 1
        } else {
            alive.len() <= 1
        };
        if over {
            let winners = match (self.info.mode.teams() > 0, alive.first()) {
                (true, Some(&a)) => {
                    let team = self.team(a);
                    self.participants.iter().copied().filter(|&p| self.team(p) == team).collect()
                }
                _ => alive,
            };
            self.finish_round(winners);
        }
    }

    fn finish_round(&mut self, winners: Vec<PlayerId>) {
        for &w in &winners {
            if let Some(p) = self.player_mut(w) {
                p.score += 1;
                if p.alive {
                    p.place = Some(1);
                }
            }
        }
        if self.me.is_some_and(|m| winners.contains(&m)) {
            self.declare_win();
        }
        self.info.winners = winners.clone();
        self.info.phase = RoomPhase::RoundOver;
        let mut champion = None;
        if let (Mode::Knockout { .. }, Some(b)) = (self.info.mode, self.info.bracket.as_mut()) {
            if let [w] = winners[..] {
                b.record(w);
            }
            champion = b.champion();
            if champion.is_some() {
                self.info.phase = RoomPhase::Finished;
            }
        }
        for p in &mut self.info.players {
            p.ready = false;
        }
        self.ready = false;
        let names: Vec<String> = winners.iter().map(|&w| self.player_name(w)).collect();
        let text = match (self.info.mode, &names[..]) {
            (_, []) => format!("round {} is a draw", self.round),
            (Mode::Teams { .. }, _) => format!("team {} wins round {}", names.join(", "), self.round),
            _ => format!("{} wins round {}", names.join(", "), self.round),
        };
        self.notice(text);
        self.events.push(RoomEvent::RoundOver { winners });
        if let Some(c) = champion {
            let name = self.player_name(c);
            self.notice(format!("{name} wins the tournament"));
            self.events.push(RoomEvent::Finished);
        }
        self.dirty = true;
    }

    fn declare_win(&mut self) {
        if let Some(g) = self.game.as_mut().filter(|g| g.state() == GameState::Playing) {
            g.declare_win();
        }
    }

    fn join_receive(&mut self, text: &str) {
        if let Some(l) = self.links.get_mut(&HOST_LINK) {
            l.quiet_ms = 0.0;
        }
        let msg = match serde_json::from_str::<Message>(text) {
            Ok(m) => m,
            Err(e) => return self.fail(format!("unreadable message from the host ({e})")),
        };
        let greeted = self.links.get(&HOST_LINK).is_some_and(|l| l.player.is_some());
        if !greeted && matches!(msg, Message::Ping) {
            return;
        }
        if !greeted && !matches!(msg, Message::Hello { .. } | Message::Bye { .. }) {
            return self.fail("the host did not introduce itself".into());
        }
        let round = self.round;
        match msg {
            Message::Hello { protocol, game, .. } => {
                if protocol != PROTOCOL_VERSION {
                    return self.fail(format!(
                        "the host speaks multiplayer protocol v{protocol}, this build speaks v{PROTOCOL_VERSION}; everyone needs the same riceltris version"
                    ));
                }
                if game != GAME_VERSION {
                    return self.fail(format!(
                        "the host runs riceltris {game}, you run {GAME_VERSION}; everyone needs the same version"
                    ));
                }
                if let Some(l) = self.links.get_mut(&HOST_LINK) {
                    l.player = Some(HOST_PLAYER);
                }
            }
            Message::Welcome { you } => {
                if self.me.is_none() {
                    self.me = Some(you);
                    self.events.push(RoomEvent::Welcomed);
                }
            }
            Message::Roster { room } => self.apply_roster(room),
            Message::Start { round: r, seed, rules, players, targets } if r > round => {
                self.settle();
                self.flush();
                if let Err(e) = self.begin(r, seed, rules, players, targets) {
                    self.fail(format!("the host sent rules this build cannot play: {e}"));
                }
            }
            Message::Play { round: r, from: Some(p), handling } if r == round && Some(p) != self.me => {
                match Mirror::new(&self.rules, self.round_seed, handling) {
                    Ok(m) => {
                        self.mirrors.insert(p, m);
                    }
                    Err(e) => self.fail(e),
                }
            }
            Message::Frame { round: r, from: Some(p), step, ops } if r == round => {
                if let Some(m) = self.mirrors.get_mut(&p)
                    && let Err(e) = m.feed(step, &ops)
                {
                    let name = self.player_name(p);
                    self.fail(format!("{name} sent {e}"));
                }
            }
            Message::Attack { round: r, from: Some(f), to, lines, seen } if r == round => {
                if Some(to) == self.me {
                    self.apply_attack(f, lines, seen);
                }
            }
            Message::Target { round: r, player, target } if r == round => {
                self.targets.insert(player, target);
            }
            Message::Chat { from: Some(p), text } => {
                let text = clean_chat(&text);
                if !text.is_empty() {
                    self.push_chat(Some(p), text);
                }
            }
            Message::Notice { text } => self.push_chat(None, clean_chat(&text)),
            Message::Bye { reason } => self.close(reason.unwrap_or_else(|| "the host closed the room".into())),
            _ => {}
        }
    }

    fn apply_roster(&mut self, room: RoomInfo) {
        let old = std::mem::replace(&mut self.info, room);
        if !old.players.is_empty() {
            for p in &self.info.players {
                match old.players.iter().find(|o| o.id == p.id) {
                    None => self.events.push(RoomEvent::Joined(p.id)),
                    Some(o) if o.connected && !p.connected => self.events.push(RoomEvent::Left(p.id)),
                    Some(o) if o.alive && !p.alive && p.playing && o.playing => self.events.push(RoomEvent::Eliminated(p.id)),
                    _ => {}
                }
            }
            for o in &old.players {
                if o.connected && !self.info.players.iter().any(|p| p.id == o.id) {
                    self.events.push(RoomEvent::Left(o.id));
                }
            }
        }
        let over = matches!(self.info.phase, RoomPhase::RoundOver | RoomPhase::Finished);
        if over && (old.phase != self.info.phase || old.round != self.info.round) {
            self.events.push(RoomEvent::RoundOver { winners: self.info.winners.clone() });
            if self.info.phase == RoomPhase::Finished {
                self.events.push(RoomEvent::Finished);
            }
            if self.info.round == self.round && self.me.is_some_and(|m| self.info.winners.contains(&m)) {
                self.settle();
                self.declare_win();
            }
        }
        if let Some(me) = self.me.and_then(|m| self.player(m)) {
            self.ready = me.ready;
        }
    }

    fn settle(&mut self) {
        for m in self.mirrors.values_mut() {
            m.advance();
        }
    }

    fn flush(&mut self) {
        let Some(me) = self.me else { return };
        let Some(g) = &mut self.game else { return };
        let lines = g.take_outgoing();
        let interval = (FRAME_INTERVAL_MS / g.config().step_ms).max(1.0) as u64;
        let log = g.log();
        let frame = (log.len() > self.sent_ops || g.steps() >= self.sent_step + interval).then(|| {
            let ops: Vec<String> = log[self.sent_ops..].iter().map(op_line).collect();
            (g.steps(), ops)
        });
        if let Some((steps, _)) = &frame {
            self.sent_ops = log.len();
            self.sent_step = *steps;
        }
        let round = self.round;
        self.fire(me, lines);
        if let Some((step, ops)) = frame {
            if self.host {
                self.broadcast(None, &Message::Frame { round, from: Some(me), step, ops });
            } else {
                self.send(HOST_LINK, &Message::Frame { round, from: None, step, ops });
            }
        }
    }

    fn fire(&mut self, me: PlayerId, lines: u32) {
        let Some(&to) = self.targets.get(&me).filter(|_| lines > 0) else { return };
        let ledger = self.ledgers.entry(to).or_default();
        ledger.sent += lines;
        let seen = ledger.received;
        if self.host {
            let _ = self.route_attack(me, to, lines, seen);
        } else {
            let round = self.round;
            self.send(HOST_LINK, &Message::Attack { round, from: None, to, lines, seen });
        }
    }

    fn kick_link(&mut self, link: LinkId, reason: String) {
        let name = self.links.get(&link).and_then(|l| l.player).map(|p| self.player_name(p));
        self.send(link, &Message::Bye { reason: Some(format!("the host dropped you: you {reason}")) });
        match name {
            Some(name) => self.drop_link(link, format!("{name} was dropped: {reason}")),
            None => {
                self.links.remove(&link);
                self.dropped.push(link);
            }
        }
    }

    fn drop_link(&mut self, link: LinkId, notice: String) {
        let Some(l) = self.links.remove(&link) else { return };
        self.dropped.push(link);
        let Some(id) = l.player else { return };
        if let Some(p) = self.player_mut(id) {
            p.connected = false;
            p.ready = false;
        }
        let decided = self.info.bracket.as_ref().is_some_and(|b| b.champion().is_some());
        if let Some(b) = self.info.bracket.as_mut() {
            b.forfeit(id);
        }
        self.events.push(RoomEvent::Left(id));
        self.notice(notice);
        if self.info.phase == RoomPhase::Playing {
            self.check_round();
        } else {
            self.prune();
            let champion = self.info.bracket.as_ref().and_then(|b| b.champion());
            if let Some(c) = champion.filter(|_| !decided && self.info.phase == RoomPhase::RoundOver) {
                self.info.phase = RoomPhase::Finished;
                let name = self.player_name(c);
                self.notice(format!("{name} wins the tournament"));
                self.events.push(RoomEvent::Finished);
            }
        }
        self.dirty = true;
    }

    fn prune(&mut self) {
        let bracket = self.info.bracket.clone().filter(|b| b.champion().is_none());
        self.info.players.retain(|p| p.connected || bracket.as_ref().is_some_and(|b| b.contains(p.id)));
    }

    fn connected(&self) -> Vec<PlayerId> {
        self.info.players.iter().filter(|p| p.connected).map(|p| p.id).collect()
    }

    fn link_of(&self, player: PlayerId) -> Option<LinkId> {
        self.links.iter().find(|(_, l)| l.player == Some(player)).map(|(&id, _)| id)
    }

    fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.info.players.iter_mut().find(|p| p.id == id)
    }

    fn alive(&self, id: PlayerId) -> bool {
        self.player(id).is_some_and(|p| p.alive)
    }

    fn team(&self, id: PlayerId) -> u8 {
        self.player(id).map_or(0, |p| p.team)
    }

    fn topped_out(&self, id: PlayerId) -> bool {
        self.board(id).is_some_and(|g| g.state() == GameState::TopOut)
    }

    fn notice(&mut self, text: String) {
        self.broadcast(None, &Message::Notice { text: text.clone() });
        self.push_chat(None, text);
    }

    fn note(&mut self, text: &str) {
        self.push_chat(None, text.to_string());
    }

    fn push_chat(&mut self, from: Option<PlayerId>, text: String) {
        let name = from.map(|p| self.player_name(p)).unwrap_or_default();
        let line = ChatLine { from, name, text };
        if self.chat.len() >= CHAT_LOG_LINES {
            self.chat.pop_front();
        }
        self.chat.push_back(line.clone());
        self.events.push(RoomEvent::Chat(line));
    }

    fn fail(&mut self, reason: String) {
        self.send(HOST_LINK, &Message::Bye { reason: Some(reason.clone()) });
        self.close(reason);
    }

    fn close(&mut self, reason: String) {
        if self.closed.is_none() {
            self.closed = Some(reason.clone());
            self.events.push(RoomEvent::Closed(reason));
        }
    }

    fn send(&mut self, link: LinkId, msg: &Message) {
        self.outbox.push((link, msg.to_json()));
    }

    fn broadcast(&mut self, except: Option<LinkId>, msg: &Message) {
        let text = msg.to_json();
        for (&id, l) in &self.links {
            if Some(id) != except && l.player.is_some() {
                self.outbox.push((id, text.clone()));
            }
        }
    }
}

#[cfg(test)]
impl Room {
    pub(super) fn ledger(&self, player: PlayerId) -> Ledger {
        self.ledgers.get(&player).copied().unwrap_or_default()
    }

    pub(super) fn attack_now(&mut self, lines: u32) {
        if let Some(me) = self.me {
            self.fire(me, lines);
        }
    }
}
