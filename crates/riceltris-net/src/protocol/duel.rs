use riceltris_core::{ActionEvent, Config, Game, GameAction, GameEvent, GameState};

use super::{HOST_LINK, LinkId, Passthrough, PlayerId, Room, RoomEvent, RoomPhase, RoomSettings};

const PEER_LINK: LinkId = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Draw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Waiting,
    Playing,
    RoundOver(Outcome),
    Closed(String),
}

pub struct Match {
    room: Room,
    peer: Option<PlayerId>,
    closed: Option<String>,
}

impl Match {
    pub fn host(name: &str, config: &Config, seed: u64, passthrough: Passthrough) -> Self {
        let mut room = Room::host(name, config, seed, passthrough);
        room.set_auto_start(true);
        room.set_ready(true);
        room.connect(PEER_LINK);
        Self { room, peer: None, closed: None }
    }

    pub fn join(name: &str, config: &Config) -> Self {
        let mut room = Room::join(name, config);
        room.set_ready(true);
        Self { room, peer: None, closed: None }
    }

    pub fn room(&self) -> &Room {
        &self.room
    }

    pub fn passthrough(&self) -> Passthrough {
        self.room.passthrough()
    }

    pub fn settings(&self) -> &RoomSettings {
        self.room.settings()
    }

    /// Host only; takes effect from the next round.
    pub fn set_settings(&mut self, settings: RoomSettings) -> Result<(), String> {
        self.room.set_settings(settings)
    }

    pub fn is_host(&self) -> bool {
        self.room.is_host()
    }

    pub fn name(&self) -> &str {
        self.room.name()
    }

    pub fn peer_name(&self) -> Option<&str> {
        self.peer.and_then(|p| self.room.player(p)).map(|p| p.name.as_str())
    }

    pub fn round(&self) -> u32 {
        self.room.round()
    }

    pub fn score(&self) -> (u32, u32) {
        let score = |id: Option<PlayerId>| id.and_then(|p| self.room.player(p)).map_or(0, |p| p.score);
        (score(self.room.me()), score(self.peer))
    }

    pub fn game(&self) -> Option<&Game> {
        self.room.game()
    }

    pub fn opponent(&self) -> Option<&Game> {
        self.peer.and_then(|p| self.room.mirror(p))
    }

    pub fn set_handling(&mut self, config: &Config) {
        self.room.set_handling(config);
    }

    pub fn phase(&self) -> Phase {
        if let Some(reason) = self.closed.as_deref().or(self.room.closed()) {
            return Phase::Closed(reason.to_string());
        }
        let Some(game) = self.room.game() else { return Phase::Waiting };
        match self.room.phase() {
            RoomPhase::RoundOver | RoomPhase::Finished => {
                let winners = self.room.winners();
                Phase::RoundOver(match self.room.me() {
                    _ if winners.is_empty() => Outcome::Draw,
                    Some(me) if winners.contains(&me) => Outcome::Won,
                    _ => Outcome::Lost,
                })
            }
            _ if game.state() == GameState::TopOut => Phase::RoundOver(Outcome::Lost),
            _ => Phase::Playing,
        }
    }

    pub fn rematch_requested(&self) -> (bool, bool) {
        let over = matches!(self.phase(), Phase::RoundOver(_));
        let peer = self.peer.and_then(|p| self.room.player(p)).is_some_and(|p| p.ready);
        (over && self.room.ready(), over && peer)
    }

    pub fn take_outgoing(&mut self) -> Vec<String> {
        self.room.take_outgoing().into_iter().map(|(_, text)| text).collect()
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        self.room.drain_game_events()
    }

    pub fn drain_opponent_events(&mut self) -> Vec<GameEvent> {
        match self.peer {
            Some(p) => self.room.drain_mirror_events(p),
            None => Vec::new(),
        }
    }

    pub fn push_input(&mut self, ev: ActionEvent) {
        self.room.push_input(ev);
    }

    pub fn resume_hold(&mut self, action: GameAction, source_id: u8, held_ms: f64) {
        self.room.resume_hold(action, source_id, held_ms);
    }

    pub fn release_all(&mut self) {
        self.room.release_all();
    }

    pub fn request_rematch(&mut self) {
        if matches!(self.phase(), Phase::RoundOver(_)) && self.room.phase() != RoomPhase::Playing {
            self.room.set_ready(true);
        }
    }

    pub fn leave(&mut self) {
        if self.closed.is_none() {
            self.room.leave();
            self.closed = Some("you left the match".into());
        }
    }

    pub fn disconnected(&mut self, reason: &str) {
        if self.closed.is_none() {
            self.closed = Some(reason.into());
        }
    }

    pub fn update(&mut self, dt: f64) {
        if self.closed.is_none() {
            self.room.tick(dt);
            self.watch();
        }
    }

    pub fn receive(&mut self, text: &str) {
        if self.closed.is_none() {
            let link = if self.room.is_host() { PEER_LINK } else { HOST_LINK };
            self.room.receive(link, text);
            self.watch();
        }
    }

    fn watch(&mut self) {
        let me = self.room.me();
        for ev in self.room.take_events() {
            match ev {
                RoomEvent::Joined(p) if Some(p) != me && self.peer.is_none() => self.peer = Some(p),
                RoomEvent::Left(p) if Some(p) == self.peer => self.closed = Some("the opponent left the match".into()),
                RoomEvent::Refused(reason) => self.closed = Some(reason),
                _ => {}
            }
        }
        if self.peer.is_none() {
            self.peer = self.room.players().iter().map(|p| p.id).find(|&p| Some(p) != me);
        }
        if self.room.is_host() && self.room.take_dropped().contains(&PEER_LINK) && self.closed.is_none() {
            self.closed = Some(self.room.closed().unwrap_or("the opponent left the match").to_string());
        }
    }
}
