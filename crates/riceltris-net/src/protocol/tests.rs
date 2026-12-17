use std::collections::{BTreeSet, VecDeque};

use riceltris_core::board::cell;
use riceltris_core::piece::ActivePiece;
use riceltris_core::replay::Op;
use riceltris_core::rng::Rng;
use riceltris_core::{ActionEvent, Config, Game, GameAction, GameState, WIDTH};

use super::*;

struct Lan {
    host: Room,
    joiners: Vec<Room>,
    up: Vec<VecDeque<String>>,
    down: Vec<VecDeque<String>>,
    cut: BTreeSet<LinkId>,
    log: Vec<(LinkId, Message)>,
}

fn link(i: usize) -> LinkId {
    i as LinkId + 1
}

impl Lan {
    fn new(n: usize, passthrough: Passthrough) -> Self {
        let cfg = Config { das_ms: 90.0, ..Config::default() };
        let host = Room::host("Host", &cfg, 42, passthrough);
        let mut lan = Self { host, joiners: Vec::new(), up: Vec::new(), down: Vec::new(), cut: BTreeSet::new(), log: Vec::new() };
        for i in 0..n - 1 {
            lan.add(&format!("P{}\u{7}", i + 1));
        }
        lan
    }

    fn add(&mut self, name: &str) -> usize {
        let cfg = Config { das_ms: 100.0 + self.joiners.len() as f64 * 10.0, arr_ms: 5.0, ..Config::default() };
        let i = self.joiners.len();
        self.joiners.push(Room::join(name, &cfg));
        self.up.push(VecDeque::new());
        self.down.push(VecDeque::new());
        self.host.connect(link(i));
        self.pump();
        i
    }

    fn collect(&mut self) -> bool {
        let mut moved = false;
        for (l, text) in self.host.take_outgoing() {
            self.log.push((l, serde_json::from_str(&text).unwrap()));
            let i = (l - 1) as usize;
            if !self.cut.contains(&l) {
                self.down[i].push_back(text);
                moved = true;
            }
        }
        for l in self.host.take_dropped() {
            self.cut.insert(l);
        }
        for (i, j) in self.joiners.iter_mut().enumerate() {
            for (_, text) in j.take_outgoing() {
                if !self.cut.contains(&link(i)) {
                    self.up[i].push_back(text);
                    moved = true;
                }
            }
        }
        moved
    }

    fn deliver(&mut self, r: Option<&mut Rng>) {
        let mut r = r;
        for i in 0..self.joiners.len() {
            let take = |q: &VecDeque<String>, r: &mut Option<&mut Rng>| match r {
                Some(r) => r.below(q.len() as u32 + 1) as usize,
                None => q.len(),
            };
            let n = take(&self.down[i], &mut r);
            for text in self.down[i].drain(..n).collect::<Vec<_>>() {
                self.joiners[i].receive(HOST_LINK, &text);
            }
            let n = take(&self.up[i], &mut r);
            for text in self.up[i].drain(..n).collect::<Vec<_>>() {
                if !self.cut.contains(&link(i)) {
                    self.host.receive(link(i), &text);
                }
            }
        }
    }

    fn pump(&mut self) {
        for _ in 0..50 {
            let moved = self.collect();
            if !moved && self.up.iter().chain(&self.down).all(|q| q.is_empty()) {
                return;
            }
            self.deliver(None);
        }
    }

    fn tick(&mut self, dt: f64) {
        self.host.tick(dt);
        for j in &mut self.joiners {
            j.tick(dt);
        }
    }

    fn rooms(&self) -> impl Iterator<Item = &Room> {
        std::iter::once(&self.host).chain(&self.joiners)
    }

    fn rooms_mut(&mut self) -> impl Iterator<Item = &mut Room> {
        std::iter::once(&mut self.host).chain(&mut self.joiners)
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.tick(0.0);
            self.pump();
        }
    }

    fn start(&mut self) {
        self.host.start().unwrap();
        self.pump();
        for r in self.rooms() {
            assert_eq!(r.phase(), RoomPhase::Playing, "{:?}", r.me());
        }
    }

    fn play(&mut self, seed: u64, lag: bool, frames: usize) -> usize {
        let mut r = Rng::new(seed);
        let mut attacks = 0;
        for frame in 0..frames {
            for (k, room) in self.rooms_mut().enumerate() {
                if frame % (9 + k * 2) == 0 {
                    greedy_place(room);
                }
                random_inputs(room, &mut r);
            }
            self.host.tick(0.016 + r.below(4) as f64 / 1000.0);
            for j in &mut self.joiners {
                j.tick(0.016);
            }
            self.collect();
            attacks = self.log.iter().filter(|(_, m)| matches!(m, Message::Attack { .. })).count();
            if lag {
                self.deliver(Some(&mut r));
            } else {
                self.deliver(None);
            }
            if self.rooms().all(|r| r.phase() != RoomPhase::Playing) {
                break;
            }
        }
        self.settle();
        attacks
    }

    fn assert_mirrors(&self) {
        for owner in self.rooms() {
            let Some(real) = owner.game() else { continue };
            let id = owner.me().unwrap();
            for viewer in self.rooms().filter(|v| v.me() != Some(id)) {
                let m = viewer.mirror(id).unwrap_or_else(|| panic!("{:?} has no mirror of {id}", viewer.me()));
                assert_eq!(real.steps(), m.steps(), "steps of {id} seen by {:?}", viewer.me());
                assert_eq!(real.board_bytes(), m.board_bytes());
                assert_eq!(real.state(), m.state());
                assert_eq!(real.stats().pieces, m.stats().pieces);
                assert_eq!(real.stats().attack, m.stats().attack);
                assert_eq!(real.pending_garbage(), m.pending_garbage());
                assert_eq!(real.held_piece(), m.held_piece());
                assert_eq!(real.config().das_ms, m.config().das_ms);
            }
        }
    }

    fn assert_same_rosters(&self) {
        for j in &self.joiners {
            if j.closed().is_none() {
                assert_eq!(j.info(), self.host.info());
            }
        }
    }

    fn attacks(&self) -> Vec<(PlayerId, PlayerId, u32)> {
        let witness = |f: PlayerId| if f == 1 { link(1) } else { link(0) };
        self.log
            .iter()
            .filter_map(|(l, m)| match m {
                Message::Attack { from: Some(f), to, lines, .. } if *l == witness(*f) => Some((*f, *to, *lines)),
                _ => None,
            })
            .collect()
    }
}

fn random_inputs(room: &mut Room, r: &mut Rng) {
    for _ in 0..r.below(2) {
        let action = GameAction::from_u8(r.below(9) as u8).unwrap();
        room.push_input(ActionEvent { action, pressed: r.below(2) == 0, source_id: r.below(2) as u8 });
    }
}

fn greedy_place(room: &mut Room) {
    let Some(g) = room.game() else { return };
    if g.state() != GameState::Playing {
        return;
    }
    let mut kinds = vec![g.active().kind];
    kinds.extend(g.held_piece().or_else(|| g.preview(1).first().copied()));
    let mut best: Option<(f64, ActivePiece)> = None;
    for kind in kinds {
        for rot in 0..4 {
            for x in -2..WIDTH as i32 + 2 {
                let start = ActivePiece { kind, rot, x, ..ActivePiece::spawn(kind) };
                if !start.fits(g.board()) {
                    continue;
                }
                let target = start.dropped(g.board());
                let mut trial = g.clone();
                if !trial.place_piece(target, false) {
                    continue;
                }
                let score = evaluate(&trial, g.stats().attack);
                if best.is_none_or(|(b, _)| score > b) {
                    best = Some((score, target));
                }
            }
        }
    }
    if let Some((_, target)) = best {
        room.place_piece(target, false);
    }
}

fn evaluate(g: &Game, attack_before: u32) -> f64 {
    let cells = g.board_bytes();
    let filled = |x: usize, y: usize| {
        cells[y * WIDTH + x] & !(cell::GHOST_FLAG | cell::ACTIVE_FLAG) != 0
            && cells[y * WIDTH + x] & (cell::GHOST_FLAG | cell::ACTIVE_FLAG) == 0
    };
    let rows = cells.len() / WIDTH;
    let (mut holes, mut heights) = (0, [0usize; WIDTH]);
    for (x, h) in heights.iter_mut().enumerate() {
        let top = (0..rows).find(|&y| filled(x, y)).unwrap_or(rows);
        *h = rows - top;
        holes += (top..rows).filter(|&y| !filled(x, y)).count();
    }
    let bump: usize = heights.windows(2).map(|w| w[0].abs_diff(w[1])).sum();
    let well = heights[WIDTH - 1];
    (g.stats().attack - attack_before) as f64 * 40.0
        - holes as f64 * 9.0
        - bump as f64 * 1.5
        - heights[..WIDTH - 1].iter().sum::<usize>() as f64 * 0.3
        - well as f64 * 4.0
        - if g.state() == GameState::TopOut { 1e6 } else { 0.0 }
}

fn garbage_received(room: &Room) -> u32 {
    room.game().map_or(0, |g| g.log().iter().map(|e| if let Op::Garbage(n) = e.op { n } else { 0 }).sum())
}

fn top_out(lan: &mut Lan, who: Option<usize>) {
    for _ in 0..3000 {
        let room = match who {
            None => &mut lan.host,
            Some(i) => &mut lan.joiners[i],
        };
        if room.game().is_none_or(|g| g.state() == GameState::TopOut) {
            break;
        }
        room.push_input(ActionEvent { action: GameAction::HardDrop, pressed: true, source_id: 0 });
        room.push_input(ActionEvent { action: GameAction::HardDrop, pressed: false, source_id: 0 });
        lan.tick(0.016);
        lan.pump();
    }
    lan.settle();
}

#[test]
fn rooms_of_three_and_four_mirror_every_board() {
    for (n, seed) in [(3, 5), (4, 9)] {
        let mut lan = Lan::new(n, Passthrough::Full);
        assert_eq!(lan.host.players().len(), n);
        assert_eq!(lan.joiners[0].player(1).unwrap().name, "P1");
        lan.assert_same_rosters();
        lan.start();
        let attacks = lan.play(seed, true, 200_000);
        assert!(attacks > 5, "only {attacks} attacks");
        for r in lan.rooms() {
            assert!(garbage_received(r) > 0 || r.me() == lan.host.winners().first().copied(), "{:?} got no garbage", r.me());
            assert_eq!(r.phase(), RoomPhase::RoundOver);
        }
        lan.assert_mirrors();
        lan.assert_same_rosters();
        let winners = lan.host.winners().to_vec();
        assert!(winners.len() <= 1);
        if let [w] = winners[..] {
            assert_eq!(lan.host.player(w).unwrap().score, 1);
            assert_eq!(lan.host.board(w).unwrap().state(), GameState::Finished);
            let places: BTreeSet<u32> = lan.host.players().iter().filter_map(|p| p.place).collect();
            assert!(places.contains(&1) && places.contains(&(n as u32)), "{places:?}");
        }
        lan.host.start().unwrap();
        lan.pump();
        lan.play(seed + 1, false, 200_000);
        lan.assert_mirrors();
    }
}

#[test]
fn free_for_all_targets_agree_and_follow_the_last_attacker() {
    let mut lan = Lan::new(4, Passthrough::Full);
    lan.start();
    let ids: Vec<PlayerId> = lan.host.participants().to_vec();
    for &p in &ids {
        let t = lan.host.target_of(p).unwrap();
        assert_ne!(t, p);
    }
    let mut r = Rng::new(3);
    let mut checked = 0;
    for frame in 0..30_000 {
        for (k, room) in lan.rooms_mut().enumerate() {
            if frame % (7 + k) == 0 {
                greedy_place(room);
            }
            random_inputs(room, &mut r);
        }
        lan.tick(0.016);
        let before = lan.log.len();
        lan.pump();
        let mut last = std::collections::BTreeMap::new();
        for (_, m) in &lan.log[before..] {
            if let Message::Attack { from: Some(f), to, .. } = m {
                last.insert(*to, *f);
            }
        }
        for (to, f) in last {
            if lan.host.player(to).unwrap().alive && lan.host.player(f).unwrap().alive {
                assert_eq!(lan.host.target_of(to), Some(f), "{to} was attacked by {f}");
                checked += 1;
            }
        }
        for j in &lan.joiners {
            for &p in &ids {
                assert_eq!(j.target_of(p), lan.host.target_of(p), "target of {p} seen by {:?}", j.me());
            }
        }
        if lan.host.phase() != RoomPhase::Playing {
            break;
        }
    }
    assert!(checked > 3, "{checked}");
    for (f, t, _) in lan.attacks() {
        assert_ne!(f, t);
    }
}

#[test]
fn teams_never_attack_teammates() {
    let mut lan = Lan::new(4, Passthrough::Full);
    lan.host.set_mode(Mode::Teams { count: 2 }).unwrap();
    lan.pump();
    let team = |lan: &Lan, p: PlayerId| lan.host.player(p).unwrap().team;
    assert_eq!((0..4).map(|p| team(&lan, p)).collect::<Vec<_>>(), [0, 1, 0, 1]);
    lan.host.set_team(3, 0).unwrap();
    lan.host.set_team(2, 1).unwrap();
    lan.pump();
    assert_eq!(lan.joiners[1].player(2).unwrap().team, 1);
    lan.start();
    lan.play(21, true, 200_000);
    let attacks = lan.attacks();
    assert!(attacks.len() > 5, "{attacks:?}");
    let mut targets = BTreeSet::new();
    for (f, t, _) in attacks {
        assert_ne!(team(&lan, f), team(&lan, t), "{f} attacked teammate {t}");
        targets.insert((f, t));
    }
    assert!(targets.len() > 2, "targets never changed: {targets:?}");
    let winners = lan.host.winners().to_vec();
    let w_team: BTreeSet<u8> = winners.iter().map(|&w| team(&lan, w)).collect();
    assert!(winners.is_empty() || winners.len() == 2 && w_team.len() == 1, "{winners:?}");
    lan.assert_mirrors();
    lan.assert_same_rosters();
}

#[test]
fn team_mode_needs_two_teams() {
    let mut lan = Lan::new(3, Passthrough::Full);
    lan.host.set_mode(Mode::Teams { count: 2 }).unwrap();
    for p in 0..3 {
        lan.host.set_team(p, 1).unwrap();
    }
    assert!(lan.host.start().is_err());
    assert!(lan.joiners[0].set_mode(Mode::FreeForAll).is_err());
}

#[test]
fn brackets_seed_byes_and_crown_a_winner() {
    let b = Bracket::new(&[10, 11, 12], 1);
    assert_eq!(b.rounds.len(), 2);
    assert_eq!(b.rounds[0][0].players(), None);
    assert!(b.rounds[0][0].bye && b.rounds[0][0].winner == Some(10));
    assert_eq!(b.rounds[0][1].players(), Some((11, 12)));
    assert_eq!(b.active_pair(), Some((11, 12)));
    assert_eq!(b.rounds[1][0].a, Some(10));

    let mut b = Bracket::new(&[1, 2, 3, 4], 2);
    assert_eq!(b.rounds[0].iter().map(|p| p.players().unwrap()).collect::<Vec<_>>(), [(1, 4), (2, 3)]);
    assert_eq!(b.begin(), Some((1, 4)));
    b.record(4);
    assert_eq!(b.active_pair(), Some((1, 4)));
    b.record(1);
    b.record(1);
    assert_eq!(b.rounds[0][0].winner, Some(1));
    assert_eq!(b.begin(), Some((2, 3)));
    b.record(3);
    b.record(3);
    assert_eq!(b.begin(), Some((1, 3)));
    b.record(3);
    b.record(3);
    assert_eq!(b.champion(), Some(3));
    assert_eq!(b.standings(), vec![(3, 1), (1, 2), (4, 3), (2, 3)]);

    let mut b = Bracket::new(&[1, 2, 3, 4, 5], 1);
    let first: Vec<(Option<u8>, Option<u8>)> = b.rounds[0].iter().map(|p| (p.a, p.b)).collect();
    assert_eq!(first, [(Some(1), None), (Some(4), Some(5)), (Some(2), None), (Some(3), None)]);
    assert_eq!(b.rounds[0].iter().filter(|p| p.bye).count(), 3);
    assert_eq!(b.rounds.len(), 3);
    assert_eq!(b.rounds[1][1].players(), Some((2, 3)));
    let mut played = Vec::new();
    while let Some((x, y)) = b.begin() {
        played.push((x, y));
        b.record(x.max(y));
    }
    assert_eq!(played, [(4, 5), (1, 5), (2, 3), (5, 3)]);
    assert_eq!(b.champion(), Some(5));
    let standings = b.standings();
    assert_eq!(standings[0], (5, 1));
    assert_eq!(standings[1], (3, 2));
    assert_eq!(standings.len(), 5);

    let mut b = Bracket::new(&[1, 2, 3, 4], 1);
    b.forfeit(4);
    assert_eq!(b.rounds[0][0].winner, Some(1));
    assert_eq!(b.active_pair(), Some((2, 3)));
}

fn finish_match(lan: &mut Lan) -> PlayerId {
    let (a, b) = lan.host.current_pair().unwrap();
    let loser = a.max(b);
    top_out(lan, if loser == HOST_PLAYER { None } else { Some(loser as usize - 1) });
    assert_ne!(lan.host.phase(), RoomPhase::Playing);
    a.min(b)
}

#[test]
fn knockout_rooms_play_the_bracket_with_spectators() {
    for n in [3, 4, 5] {
        let mut lan = Lan::new(n, Passthrough::Full);
        lan.host.set_mode(Mode::Knockout { first_to: 1 }).unwrap();
        lan.pump();
        let mut matches = Vec::new();
        while lan.host.phase() != RoomPhase::Finished {
            lan.start();
            let pair = lan.host.current_pair().unwrap();
            assert_eq!(lan.host.participants(), [pair.0, pair.1]);
            for r in lan.rooms() {
                let me = r.me().unwrap();
                assert_eq!(r.game().is_some(), me == pair.0 || me == pair.1);
                assert_eq!(r.current_pair(), Some(pair));
            }
            let w = finish_match(&mut lan);
            matches.push((pair, w));
            lan.assert_mirrors();
            for r in lan.rooms() {
                for p in [pair.0, pair.1] {
                    assert!(r.board(p).is_some(), "{:?} cannot watch {p}", r.me());
                }
            }
            assert!(matches.len() < n, "{matches:?}");
        }
        assert_eq!(matches.len(), n - 1, "{matches:?}");
        assert_eq!(lan.host.bracket().unwrap().champion(), Some(0));
        let standings = lan.host.standings();
        assert_eq!(standings.len(), n);
        assert_eq!(standings[0], (0, 1));
        lan.pump();
        lan.assert_same_rosters();
        for j in &lan.joiners {
            assert_eq!(j.phase(), RoomPhase::Finished);
            assert!(j.chat_log().any(|l| l.from.is_none() && l.text.contains("wins the tournament")));
        }
    }
}

#[test]
fn knockout_first_to_two_and_a_forfeit() {
    let mut lan = Lan::new(3, Passthrough::Full);
    lan.host.set_mode(Mode::Knockout { first_to: 2 }).unwrap();
    lan.pump();
    lan.start();
    assert_eq!(lan.host.current_pair(), Some((1, 2)));
    finish_match(&mut lan);
    assert_eq!(lan.host.phase(), RoomPhase::RoundOver);
    lan.start();
    assert_eq!(lan.host.current_pair(), Some((1, 2)));
    lan.host.disconnect(link(1), "connection lost");
    lan.settle();
    assert_eq!(lan.host.phase(), RoomPhase::RoundOver);
    assert_eq!(lan.host.bracket().unwrap().rounds[0][1].winner, Some(1));
    lan.start();
    assert_eq!(lan.host.current_pair(), Some((0, 1)));
}

#[test]
fn chat_is_relayed_cleaned_and_rate_limited() {
    let mut lan = Lan::new(3, Passthrough::Full);
    lan.joiners[0].chat("  hello\u{1b}[31m   there\n ");
    lan.pump();
    lan.host.chat("hi");
    let long: String = "x".repeat(500);
    lan.joiners[1].chat(&long);
    lan.joiners[1].chat("\u{7}\u{8}");
    lan.pump();
    for r in lan.rooms() {
        let lines: Vec<(Option<PlayerId>, String, String)> =
            r.chat_log().filter(|l| l.from.is_some()).map(|l| (l.from, l.name.clone(), l.text.clone())).collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], (Some(1), "P1".into(), "hello [31m there".into()));
        assert_eq!(lines[1], (Some(0), "Host".into(), "hi".into()));
        assert_eq!(lines[2].2.chars().count(), MAX_CHAT_CHARS);
        assert!(r.chat_log().any(|l| l.from.is_none() && l.text == "P2 joined"));
    }
    for i in 0..20 {
        lan.host.receive(link(0), &Message::Chat { from: Some(2), text: format!("spam {i}") }.to_json());
    }
    lan.pump();
    let spam = |r: &Room| r.chat_log().filter(|l| l.text.starts_with("spam")).count();
    assert_eq!(spam(&lan.joiners[1]), 4);
    assert!(lan.joiners[0].chat_log().last().unwrap().text.contains("slow down"));
    assert!(!lan.joiners[1].chat_log().any(|l| l.text.contains("slow down")));
    lan.tick(3.0);
    lan.joiners[0].chat("later");
    lan.pump();
    assert_eq!(lan.joiners[1].chat_log().last().unwrap().text, "later");
    for _ in 0..8 {
        lan.host.chat("host spam");
    }
    assert!(lan.host.chat_log().last().unwrap().text.contains("slow down"));
}

#[test]
fn a_joiner_dropping_mid_round_is_eliminated_and_the_rest_play_on() {
    let mut lan = Lan::new(4, Passthrough::Full);
    lan.start();
    for _ in 0..100 {
        lan.tick(0.016);
        lan.pump();
    }
    lan.host.disconnect(link(1), "connection lost");
    lan.cut.insert(link(1));
    lan.settle();
    let p2 = lan.host.player(2).unwrap();
    assert!(!p2.alive && !p2.connected && p2.place == Some(4), "{p2:?}");
    assert_eq!(lan.host.phase(), RoomPhase::Playing);
    for i in [0, 2] {
        assert_eq!(lan.joiners[i].phase(), RoomPhase::Playing);
        assert!(!lan.joiners[i].player(2).unwrap().alive);
        assert!(lan.joiners[i].chat_log().any(|l| l.text.contains("P2 disconnected")));
    }
    for p in [0, 1, 3] {
        assert_ne!(lan.host.target_of(p), Some(2));
    }
    top_out(&mut lan, Some(0));
    assert_eq!(lan.host.phase(), RoomPhase::Playing);
    top_out(&mut lan, Some(2));
    assert_eq!(lan.host.phase(), RoomPhase::RoundOver);
    assert_eq!(lan.host.winners(), [0]);
    assert_eq!(lan.joiners[0].winners(), [0]);
    lan.start();
    assert_eq!(lan.host.participants(), [0, 1, 3]);
    assert!(lan.host.player(2).is_none());
}

#[test]
fn silent_joiners_are_dropped_and_pings_keep_the_rest() {
    let mut lan = Lan::new(3, Passthrough::Full);
    for _ in 0..1200 {
        lan.host.tick(0.01);
        lan.joiners[0].tick(0.01);
        lan.collect();
        lan.down[1].clear();
        lan.up[1].clear();
        lan.deliver(None);
    }
    assert!(!lan.host.player(2).is_some_and(|p| p.connected));
    assert_eq!(lan.joiners[0].closed(), None);
    assert!(lan.cut.contains(&link(1)));
}

#[test]
fn mismatched_versions_are_refused_with_a_reason() {
    let mut host = Room::host("A", &Config::default(), 1, Passthrough::Full);
    host.connect(5);
    host.take_outgoing();
    let hello = Message::Hello { protocol: 1, game: GAME_VERSION.into(), name: "Old".into(), rules: RULES_REVISION };
    host.receive(5, &hello.to_json());
    let out = host.take_outgoing();
    let [(5, bye)] = &out[..] else { panic!("{out:?}") };
    let Message::Bye { reason: Some(reason) } = serde_json::from_str(bye).unwrap() else { panic!("{bye}") };
    assert!(reason.contains(&format!("v{PROTOCOL_VERSION}")) && reason.contains("v1"), "{reason}");
    assert_eq!(host.take_dropped(), [5]);
    assert_eq!(host.players().len(), 1);
    assert!(host.take_events().iter().any(|e| matches!(e, RoomEvent::Refused(_))));

    let mut join = Room::join("B", &Config::default());
    join.receive(HOST_LINK, &Message::Hello { protocol: 1, game: GAME_VERSION.into(), name: "A".into(), rules: RULES_REVISION }.to_json());
    assert!(join.closed().is_some_and(|r| r.contains("v1")), "{:?}", join.closed());
    let mut join = Room::join("B", &Config::default());
    join.receive(HOST_LINK, &Message::Hello { protocol: PROTOCOL_VERSION, game: "0.0.0".into(), name: "A".into(), rules: RULES_REVISION }.to_json());
    assert!(join.closed().is_some_and(|r| r.contains("0.0.0")));

    let v1_hello = r#"{"type":"hello","protocol":1,"game":"0.2.2","name":"x"}"#;
    assert!(serde_json::from_str::<Message>(v1_hello).is_ok());
    assert_eq!(serde_json::from_str::<Message>(r#"{"type":"bye"}"#).unwrap(), Message::Bye { reason: None });
}

#[test]
fn rooms_hold_eight_and_the_host_can_kick() {
    let mut lan = Lan::new(MAX_PLAYERS, Passthrough::Full);
    assert_eq!(lan.host.players().len(), MAX_PLAYERS);
    let ninth = lan.add("Nine");
    assert!(lan.joiners[ninth].closed().is_some_and(|r| r.contains("full")), "{:?}", lan.joiners[ninth].closed());
    lan.host.kick(3).unwrap();
    lan.pump();
    assert!(lan.joiners[2].closed().is_some_and(|r| r.contains("removed")));
    assert!(lan.host.player(3).is_none());
    assert!(lan.joiners[0].player(3).is_none());
    assert!(lan.host.kick(0).is_err());
    let late = lan.add("Late");
    assert_eq!(lan.joiners[late].me(), Some(8));
}

#[test]
fn late_joiners_spectate_the_round_in_progress() {
    let mut lan = Lan::new(2, Passthrough::Full);
    lan.start();
    let mut r = Rng::new(4);
    for frame in 0..600 {
        for room in lan.rooms_mut() {
            if frame % 10 == 0 {
                greedy_place(room);
            }
            random_inputs(room, &mut r);
        }
        lan.tick(0.016);
        lan.pump();
    }
    let late = lan.add("Late");
    lan.settle();
    let watcher = &lan.joiners[late];
    assert!(watcher.game().is_none());
    assert_eq!(watcher.round(), lan.host.round());
    for p in [0, 1] {
        let (real, seen) = (lan.host.board(p).unwrap(), watcher.mirror(p).unwrap());
        assert_eq!(real.board_bytes(), seen.board_bytes());
        assert_eq!(real.steps(), seen.steps());
    }
    lan.play(8, false, 200_000);
    lan.assert_mirrors();
    lan.host.start().unwrap();
    lan.pump();
    assert!(lan.joiners[late].game().is_some());
}

#[test]
fn zero_passthrough_cancels_the_same_on_both_ends_of_every_pair() {
    let mut cancelled = 0;
    for seed in 0..60 {
        let mut lan = Lan::new(3, Passthrough::Zero);
        lan.start();
        let mut r = Rng::new(seed);
        for _ in 0..200 {
            match r.below(4) {
                0 => {
                    let who = r.below(3) as usize;
                    let lines = 1 + r.below(4);
                    match who {
                        0 => lan.host.attack_now(lines),
                        i => lan.joiners[i - 1].attack_now(lines),
                    }
                }
                1 => {
                    lan.collect();
                    lan.deliver(Some(&mut r));
                }
                _ => {}
            }
        }
        lan.pump();
        let rooms: Vec<&Room> = lan.rooms().collect();
        for a in &rooms {
            for b in &rooms {
                let (ia, ib) = (a.me().unwrap(), b.me().unwrap());
                if ia == ib {
                    continue;
                }
                let (ab, ba) = (a.ledger(ib), b.ledger(ia));
                assert_eq!(ab.sent, ba.received, "seed {seed}: {ia}->{ib}");
                assert_eq!(ab.cancelled, ba.cancelled, "seed {seed}: {ia}<->{ib}");
                cancelled += ab.cancelled;
            }
            let incoming: u32 = rooms.iter().filter(|b| b.me() != a.me()).map(|b| a.ledger(b.me().unwrap())).map(|l| l.received - l.cancelled).sum();
            assert_eq!(garbage_received(a), incoming, "seed {seed}");
        }
    }
    assert!(cancelled > 20, "{cancelled}");
}

#[test]
fn room_settings_reach_every_board_from_the_next_round() {
    let mut lan = Lan::new(3, Passthrough::Full);
    let settings = RoomSettings {
        randomizer: riceltris_core::Randomizer::FourteenBag.id().into(),
        attack_percent: 150,
        garbage: "bombs".into(),
        map: riceltris_core::maps::preset("TSD stairs").unwrap().into(),
        gravity_ms: 250,
        previews: 2,
        hold: false,
    };
    lan.host.set_settings(settings.clone()).unwrap();
    lan.pump();
    for r in lan.rooms() {
        assert_eq!(r.settings().map_name(), "TSD stairs");
        assert_eq!(r.info().settings.attack_percent, 150);
    }
    assert!(lan.joiners[0].set_settings(RoomSettings::default()).is_err());
    assert!(lan.host.set_settings(RoomSettings { map: "###".into(), ..settings.clone() }).is_err());
    assert!(lan.host.set_settings(RoomSettings { previews: 6, ..settings.clone() }).is_err());
    assert!(lan.host.set_settings(RoomSettings { attack_percent: 1000, ..settings.clone() }).is_err());
    lan.start();
    for r in lan.rooms() {
        let g = r.board(r.me().unwrap()).unwrap();
        assert_eq!(g.config().attack_percent, 150);
        assert_eq!(g.config().garbage, riceltris_core::GarbageStyle::Bombs);
        assert_eq!(g.config().map.len(), 6);
        assert_eq!((g.config().gravity_ms, g.config().previews, g.config().hold), (250.0, 2, false));
        assert_eq!(g.preview(5).len(), 2);
    }
    lan.host.set_settings(RoomSettings { attack_percent: 50, ..settings }).unwrap();
    lan.pump();
    assert_eq!(lan.joiners[0].chat_log().last().unwrap().text, "the host set 50% damage from the next round");
    assert_eq!(lan.host.board(0).unwrap().config().attack_percent, 150, "the round in progress keeps its rules");
    let attacks = lan.play(17, true, 200_000);
    assert!(attacks > 0);
    lan.assert_mirrors();
    lan.host.start().unwrap();
    lan.pump();
    for r in lan.rooms() {
        assert_eq!(r.board(r.me().unwrap()).unwrap().config().attack_percent, 50);
    }
}

#[test]
fn rooms_stay_in_step_at_every_gravity_without_hold() {
    for (i, &gravity_ms) in GRAVITY_STEPS.iter().enumerate() {
        let mut lan = Lan::new(3, Passthrough::Zero);
        lan.host.set_settings(RoomSettings { gravity_ms, hold: i % 2 == 0, previews: i as u32 % 6, ..RoomSettings::default() }).unwrap();
        lan.pump();
        lan.start();
        lan.play(40 + i as u64, true, 30_000);
        lan.assert_mirrors();
    }
}

#[test]
fn an_older_build_plays_the_rules_it_knows() {
    let old = |name: &str| format!(r#"{{"type":"hello","protocol":{PROTOCOL_VERSION},"game":"{GAME_VERSION}","name":"{name}"}}"#);
    let mut host = Room::host("A", &Config::default(), 1, Passthrough::Full);
    host.connect(5);
    host.receive(5, &old("Old"));
    assert_eq!(host.players().len(), 2);
    host.set_settings(RoomSettings { gravity_ms: 100, ..RoomSettings::default() }).unwrap();
    let usual = RoomSettings::default;
    for s in [RoomSettings { hold: false, ..usual() }, RoomSettings { previews: 3, ..usual() }, RoomSettings { gravity_ms: 0, ..usual() }] {
        assert!(host.set_settings(s).unwrap_err().contains("Old"));
    }
    host.kick(1).unwrap();
    host.set_settings(RoomSettings { hold: false, ..RoomSettings::default() }).unwrap();
    host.connect(6);
    host.receive(6, &old("Older"));
    assert_eq!(host.players().len(), 1, "a room without hold turns it away");

    let settings = r#"{"randomizer":"7bag","attack_percent":50,"garbage":"clean","map":""}"#;
    let mut v = serde_json::to_value(Rules::of(&Config::default())).unwrap();
    v.as_object_mut().unwrap().retain(|k, _| k != "hold" && k != "previews");
    let rules: Rules = serde_json::from_value(v).unwrap();
    assert!(rules.hold && rules.previews == 5, "an older host's round has both");
    if let Ok(s) = serde_json::from_str::<RoomSettings>(settings) {
        assert_eq!(s, RoomSettings { randomizer: "7bag".into(), attack_percent: 50, ..RoomSettings::default() });
    } else {
        panic!("an older host's settings can't be read");
    }
}

#[test]
fn full_passthrough_never_cancels() {
    let mut lan = Lan::new(3, Passthrough::Full);
    lan.start();
    lan.host.attack_now(3);
    let t = lan.host.target_of(0).unwrap();
    let target = &mut lan.joiners[t as usize - 1];
    target.attack_now(2);
    lan.pump();
    let total: u32 = lan.rooms().map(garbage_received).sum();
    assert_eq!(total, 5);
}

#[test]
fn match_is_a_two_player_room() {
    let cfg = Config { das_ms: 90.0, ..Config::default() };
    let mut host = Match::host("Alice", &cfg, 42, Passthrough::Full);
    let mut join = Match::join("Bob\n", &Config { das_ms: 133.0, ..Config::default() });
    let pump = |a: &mut Match, b: &mut Match| {
        for _ in 0..4 {
            for m in a.take_outgoing() {
                b.receive(&m);
            }
            for m in b.take_outgoing() {
                a.receive(&m);
            }
        }
    };
    pump(&mut host, &mut join);
    assert_eq!(host.peer_name(), Some("Bob"));
    assert_eq!(join.peer_name(), Some("Alice"));
    assert_eq!((host.phase(), join.phase()), (Phase::Playing, Phase::Playing));
    assert_eq!(host.opponent().unwrap().config().das_ms, 133.0);
    assert_eq!(join.opponent().unwrap().config().das_ms, 90.0);
    let mut r = Rng::new(1);
    for _ in 0..100_000 {
        for m in [&mut host, &mut join] {
            m.push_input(ActionEvent { action: GameAction::HardDrop, pressed: r.below(3) == 0, source_id: 0 });
            m.update(0.016);
        }
        pump(&mut host, &mut join);
        if matches!(host.phase(), Phase::RoundOver(_)) && matches!(join.phase(), Phase::RoundOver(_)) {
            break;
        }
    }
    for _ in 0..3 {
        host.update(0.0);
        join.update(0.0);
        pump(&mut host, &mut join);
    }
    let outcomes = (host.phase(), join.phase());
    assert!(
        matches!(
            outcomes,
            (Phase::RoundOver(Outcome::Won), Phase::RoundOver(Outcome::Lost))
                | (Phase::RoundOver(Outcome::Lost), Phase::RoundOver(Outcome::Won))
                | (Phase::RoundOver(Outcome::Draw), Phase::RoundOver(Outcome::Draw))
        ),
        "{outcomes:?}"
    );
    assert_eq!(host.score(), (join.score().1, join.score().0));
    assert_eq!(host.game().unwrap().board_bytes(), join.opponent().unwrap().board_bytes());
    let seed = host.game().unwrap().seed();
    join.request_rematch();
    pump(&mut host, &mut join);
    assert_eq!(join.rematch_requested(), (true, false));
    assert_eq!(host.rematch_requested(), (false, true));
    host.request_rematch();
    pump(&mut host, &mut join);
    assert_eq!((host.round(), join.round()), (2, 2));
    assert_eq!((host.phase(), join.phase()), (Phase::Playing, Phase::Playing));
    assert_ne!(host.game().unwrap().seed(), seed);
    assert_eq!(host.game().unwrap().seed(), join.game().unwrap().seed());
    join.leave();
    pump(&mut host, &mut join);
    assert_eq!(host.phase(), Phase::Closed("the opponent left the match".into()));
    assert_eq!(join.phase(), Phase::Closed("you left the match".into()));
}

#[test]
fn match_reports_version_mismatch_and_garbage() {
    let mut host = Match::host("A", &Config::default(), 1, Passthrough::Full);
    host.take_outgoing();
    host.receive(&Message::Hello { protocol: PROTOCOL_VERSION + 1, game: GAME_VERSION.into(), name: "B".into(), rules: RULES_REVISION }.to_json());
    let Phase::Closed(reason) = host.phase() else { panic!("{:?}", host.phase()) };
    assert!(reason.contains(&format!("v{}", PROTOCOL_VERSION + 1)), "{reason}");
    let mut join = Match::join("B", &Config::default());
    join.receive("not json");
    assert!(matches!(join.phase(), Phase::Closed(r) if r.contains("unreadable")));
}

#[test]
fn malformed_frames_and_host_only_messages_drop_the_sender() {
    let mut lan = Lan::new(3, Passthrough::Full);
    lan.start();
    lan.host.receive(link(0), &Message::Frame { round: 1, from: None, step: 5, ops: vec!["1 nonsense".into()] }.to_json());
    lan.pump();
    assert!(lan.joiners[0].closed().is_some_and(|r| r.contains("malformed")), "{:?}", lan.joiners[0].closed());
    assert!(!lan.host.player(1).unwrap().alive);
    lan.host.receive(link(1), &Message::Start { round: 9, seed: 1, rules: Rules::of(&Config::default()), players: vec![], targets: vec![] }.to_json());
    lan.pump();
    assert!(lan.joiners[1].closed().is_some());
    assert_eq!(lan.host.phase(), RoomPhase::RoundOver);
    assert_eq!(lan.host.winners(), [0]);
    lan.host.push_input(ActionEvent { action: GameAction::Restart, pressed: true, source_id: 0 });
    assert!(lan.host.game().unwrap().log().iter().all(|e| !matches!(e.op, Op::Input(ActionEvent { action: GameAction::Restart, .. }))));
}

#[test]
fn early_pings_and_slow_hellos_do_not_cost_the_joiner_its_seat() {
    for seed in 0..40 {
        let mut r = Rng::new(seed + 100);
        let mut lan = Lan { host: Room::host("Host", &Config::default(), seed, Passthrough::Full), joiners: Vec::new(), up: Vec::new(), down: Vec::new(), cut: BTreeSet::new(), log: Vec::new() };
        for i in 0..3 {
            lan.joiners.push(Room::join(&format!("J{i}"), &Config::default()));
            lan.up.push(VecDeque::new());
            lan.down.push(VecDeque::new());
            lan.host.connect(link(i));
        }
        for i in 0..3 {
            lan.joiners[i].receive(HOST_LINK, &Message::Ping.to_json());
            lan.host.receive(link(i), &Message::Ping.to_json());
        }
        for _ in 0..400 {
            lan.tick(0.05);
            lan.collect();
            lan.deliver(Some(&mut r));
        }
        lan.pump();
        assert_eq!(lan.host.players().len(), 4, "seed {seed}: {:?}", lan.host.chat_log().collect::<Vec<_>>());
        assert!(lan.joiners.iter().all(|j| j.welcomed() && j.closed().is_none()), "seed {seed}");
        lan.assert_same_rosters();
    }
}
