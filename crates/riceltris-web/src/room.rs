use riceltris_core::{ActionEvent, Config, GameAction, GameMode};
use riceltris_net::code;
use riceltris_net::protocol::{
    ATTACK_PERCENT_STEPS, GRAVITY_STEPS, Mode, Passthrough, Room, RoomEvent, RoomSettings, gravity_about, gravity_name,
};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::fx::WebFx;
use crate::{event_json, history, stats_json};

fn passthrough(p: u8) -> Passthrough {
    if p == 1 { Passthrough::Zero } else { Passthrough::Full }
}

fn handling(das: f64, arr: f64, sdf: f64, instant_sdf: f64) -> Config {
    Config {
        mode: GameMode::Versus,
        das_ms: das.max(0.0),
        arr_ms: arr.max(0.0),
        sdf: if sdf >= instant_sdf { f64::INFINITY } else { sdf.max(1.0) },
        ..Config::default()
    }
}

#[wasm_bindgen]
pub struct WebRoom {
    room: Room,
}

#[wasm_bindgen]
impl WebRoom {
    pub fn host(name: &str, seed: f64, pass: u8, das: f64, arr: f64, sdf: f64, instant_sdf: f64) -> WebRoom {
        WebRoom { room: Room::host(name, &handling(das, arr, sdf, instant_sdf), seed as u64, passthrough(pass)) }
    }

    pub fn join(name: &str, das: f64, arr: f64, sdf: f64, instant_sdf: f64) -> WebRoom {
        WebRoom { room: Room::join(name, &handling(das, arr, sdf, instant_sdf)) }
    }

    pub fn set_handling(&mut self, das: f64, arr: f64, sdf: f64, instant_sdf: f64) {
        self.room.set_handling(&handling(das, arr, sdf, instant_sdf));
    }

    pub fn is_host(&self) -> bool {
        self.room.is_host()
    }

    pub fn me(&self) -> i32 {
        self.room.me().map_or(-1, i32::from)
    }

    pub fn connect(&mut self, link: u32) {
        self.room.connect(link);
    }

    pub fn disconnect(&mut self, link: u32, reason: &str) {
        self.room.disconnect(link, reason);
    }

    pub fn receive(&mut self, link: u32, text: &str) {
        self.room.receive(link, text);
    }

    pub fn tick(&mut self, dt: f64) {
        self.room.tick(dt);
    }

    pub fn take_outgoing(&mut self) -> String {
        Value::Array(self.room.take_outgoing().into_iter().map(|(l, t)| json!([l, t])).collect()).to_string()
    }

    pub fn take_dropped(&mut self) -> Vec<u32> {
        self.room.take_dropped()
    }

    pub fn take_events(&mut self) -> String {
        let events = self.room.take_events();
        let room = &self.room;
        Value::Array(
            events
                .into_iter()
                .map(|e| match e {
                    RoomEvent::Welcomed => json!({ "type": "welcomed" }),
                    RoomEvent::Refused(r) => json!({ "type": "refused", "reason": r }),
                    RoomEvent::Joined(p) => json!({ "type": "joined", "player": p, "name": room.player_name(p) }),
                    RoomEvent::Left(p) => json!({ "type": "left", "player": p, "name": room.player_name(p) }),
                    RoomEvent::Chat(c) => json!({ "type": "chat", "from": c.from, "name": c.name, "text": c.text }),
                    RoomEvent::RoundStarted(r) => json!({ "type": "round_started", "round": r }),
                    RoomEvent::Eliminated(p) => json!({ "type": "eliminated", "player": p, "name": room.player_name(p) }),
                    RoomEvent::RoundOver { winners } => json!({ "type": "round_over", "winners": winners }),
                    RoomEvent::Finished => json!({ "type": "finished" }),
                    RoomEvent::Closed(r) => json!({ "type": "closed", "reason": r }),
                })
                .collect(),
        )
        .to_string()
    }

    pub fn info(&self) -> String {
        let r = &self.room;
        let mut v = serde_json::to_value(r.info()).unwrap_or(Value::Null);
        v["mode_name"] = json!(r.mode().name());
        v["settings_summary"] = json!(r.settings().summary());
        v["map_name"] = json!(r.settings().map_name());
        v["gravity_name"] = json!(gravity_name(r.settings().gravity_ms));
        v["gravity_about"] = json!(gravity_about(r.settings().gravity_ms));
        v["mode_about"] = json!(r.mode().about());
        v["me"] = json!(r.me());
        v["host"] = json!(r.is_host());
        v["closed"] = json!(r.closed());
        v["welcomed"] = json!(r.welcomed());
        v["ready"] = json!(r.ready());
        v["auto_start"] = json!(r.auto_start());
        v["participants"] = json!(r.participants());
        v["pair"] = json!(r.current_pair());
        v["standings"] = json!(r.standings());
        v["target"] = json!(r.me().and_then(|m| r.target_of(m)));
        v.to_string()
    }

    pub fn chat_log(&self) -> String {
        Value::Array(self.room.chat_log().map(|c| json!({ "from": c.from, "name": c.name, "text": c.text })).collect())
            .to_string()
    }

    pub fn chat(&mut self, text: &str) {
        self.room.chat(text);
    }

    pub fn set_mode(&mut self, kind: &str, n: u8) -> String {
        let mode = match kind {
            "teams" => Mode::Teams { count: n },
            "knockout" => Mode::Knockout { first_to: n },
            _ => Mode::FreeForAll,
        };
        self.room.set_mode(mode).err().unwrap_or_default()
    }

    pub fn set_passthrough(&mut self, pass: u8) -> String {
        self.room.set_passthrough(passthrough(pass)).err().unwrap_or_default()
    }

    pub fn set_settings(&mut self, json: &str) -> String {
        match serde_json::from_str::<RoomSettings>(json) {
            Ok(s) => self.room.set_settings(s).err().unwrap_or_default(),
            Err(e) => e.to_string(),
        }
    }

    pub fn set_team(&mut self, player: u8, team: u8) -> String {
        self.room.set_team(player, team).err().unwrap_or_default()
    }

    pub fn kick(&mut self, player: u8) -> String {
        self.room.kick(player).err().unwrap_or_default()
    }

    pub fn start(&mut self) -> String {
        self.room.start().err().unwrap_or_default()
    }

    pub fn set_ready(&mut self, ready: bool) {
        self.room.set_ready(ready);
    }

    pub fn set_auto_start(&mut self, on: bool) {
        self.room.set_auto_start(on);
    }

    pub fn leave(&mut self) {
        self.room.leave();
    }

    pub fn push_input(&mut self, action: u8, pressed: bool, source: u8) {
        if let Some(action) = GameAction::from_u8(action) {
            self.room.push_input(ActionEvent { action, pressed, source_id: source });
        }
    }

    pub fn release_all(&mut self) {
        self.room.release_all();
    }

    pub fn has_game(&self) -> bool {
        self.room.game().is_some()
    }

    pub fn board(&self, player: i32) -> Vec<u8> {
        self.game_of(player).map(|g| g.board_bytes()).unwrap_or_default()
    }

    pub fn stats(&self, player: i32) -> String {
        self.game_of(player).map_or("{}".into(), |g| stats_json(g).to_string())
    }

    pub fn history(&self, player: i32) -> Vec<f32> {
        self.game_of(player).map(history).unwrap_or_default()
    }

    pub fn events_fx(&mut self, fx: &mut WebFx, now: f64) -> String {
        let events = self.room.drain_game_events();
        fx.react(&events, now);
        Value::Array(events.iter().map(event_json).collect()).to_string()
    }

    pub fn mirror_events_fx(&mut self, player: u8, fx: &mut WebFx, now: f64) -> String {
        let events = self.room.drain_mirror_events(player);
        fx.react(&events, now);
        Value::Array(events.iter().map(event_json).collect()).to_string()
    }
}

impl WebRoom {
    fn game_of(&self, player: i32) -> Option<&riceltris_core::Game> {
        if player < 0 || self.room.me() == Some(player as u8) {
            self.room.game()
        } else {
            self.room.board(player as u8)
        }
    }
}

#[wasm_bindgen]
pub fn code_from_sdp(sdp: &str, address: &str) -> String {
    let code = code::sdp_code(sdp);
    let code = match (code, address.trim()) {
        (Ok(c), "") => Ok(c),
        (Ok(c), ip) => match ip.parse() {
            Ok(ip) => code::add_address(&c, ip),
            Err(_) => return json!({ "error": format!("{ip} is not an IP address") }).to_string(),
        },
        (Err(e), _) => Err(e),
    };
    match code {
        Ok(c) => json!({ "code": c }),
        Err(e) => json!({ "error": e.to_string() }),
    }
    .to_string()
}

#[wasm_bindgen]
pub fn sdp_from_code(code_text: &str) -> String {
    match code::Description::from_code(code_text.trim()) {
        Ok(d) => json!({ "sdp": d.to_sdp(), "offer": d.is_offer(), "lite": d.lite }),
        Err(e) => json!({ "error": e.to_string() }),
    }
    .to_string()
}

#[wasm_bindgen]
pub fn room_options() -> String {
    use riceltris_core::{GarbageStyle, MAX_PREVIEWS, Randomizer, maps};
    json!({
        "bags": Randomizer::ALL.iter().map(|r| json!({"id": r.id(), "name": r.name()})).collect::<Vec<_>>(),
        "garbage": GarbageStyle::ALL.iter().map(|g| json!({"id": g.id(), "name": g.name(), "about": g.about()})).collect::<Vec<_>>(),
        "damage": ATTACK_PERCENT_STEPS,
        "gravity": GRAVITY_STEPS.map(|ms| json!({"ms": ms, "name": gravity_name(ms)})),
        "previews": (0..=MAX_PREVIEWS).collect::<Vec<_>>(),
        "maps": maps::PRESETS.iter().map(|(name, rows)| json!({"name": name, "text": maps::text(&maps::parse(rows).unwrap_or_default())})).collect::<Vec<_>>(),
    })
    .to_string()
}
