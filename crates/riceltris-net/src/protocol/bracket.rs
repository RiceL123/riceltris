use serde::{Deserialize, Serialize};

use super::PlayerId;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pairing {
    pub a: Option<PlayerId>,
    pub b: Option<PlayerId>,
    pub wins: [u32; 2],
    pub winner: Option<PlayerId>,
    pub bye: bool,
}

impl Pairing {
    pub fn players(&self) -> Option<(PlayerId, PlayerId)> {
        Some((self.a?, self.b?))
    }

    pub fn loser(&self) -> Option<PlayerId> {
        let (a, b) = self.players()?;
        let w = self.winner?;
        Some(if w == a { b } else { a })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bracket {
    pub rounds: Vec<Vec<Pairing>>,
    pub first_to: u32,
    pub forfeited: Vec<PlayerId>,
    pub current: Option<(usize, usize)>,
}

fn seed_order(size: usize) -> Vec<usize> {
    let mut order = vec![1];
    while order.len() < size {
        let n = order.len() * 2;
        order = order.iter().flat_map(|&s| [s, n + 1 - s]).collect();
    }
    order
}

impl Bracket {
    pub fn new(players: &[PlayerId], first_to: u32) -> Self {
        let size = players.len().max(2).next_power_of_two();
        let slots: Vec<Option<PlayerId>> = seed_order(size).into_iter().map(|s| players.get(s - 1).copied()).collect();
        let first: Vec<Pairing> = slots
            .chunks(2)
            .map(|c| Pairing { a: c[0], b: c[1], bye: c[0].is_none() || c[1].is_none(), ..Pairing::default() })
            .collect();
        let mut rounds = vec![first];
        while rounds.last().is_some_and(|r| r.len() > 1) {
            let n = rounds.last().map_or(0, |r| r.len() / 2);
            rounds.push(vec![Pairing::default(); n]);
        }
        let mut b = Self { rounds, first_to: first_to.max(1), forfeited: Vec::new(), current: None };
        b.resolve();
        b
    }

    fn resolve(&mut self) {
        loop {
            let mut changed = false;
            for r in 0..self.rounds.len() {
                for i in 0..self.rounds[r].len() {
                    let p = &self.rounds[r][i];
                    if p.winner.is_none() {
                        let out = |x: PlayerId| self.forfeited.contains(&x);
                        let w = match (p.a, p.b) {
                            (Some(a), None) if p.bye => Some(a),
                            (None, Some(b)) if p.bye => Some(b),
                            (Some(a), Some(b)) if out(a) && !out(b) => Some(b),
                            (Some(a), Some(_)) if out(a) => Some(a),
                            (Some(a), Some(b)) if out(b) => Some(a),
                            _ => None,
                        };
                        if w.is_some() {
                            self.rounds[r][i].winner = w;
                            changed = true;
                        }
                    }
                    if let Some(w) = self.rounds[r][i].winner
                        && let Some(next) = self.rounds.get_mut(r + 1).and_then(|n| n.get_mut(i / 2))
                    {
                        let slot = if i % 2 == 0 { &mut next.a } else { &mut next.b };
                        if slot.is_none() {
                            *slot = Some(w);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    pub fn active(&self) -> Option<(usize, usize)> {
        self.rounds.iter().enumerate().find_map(|(r, round)| {
            round.iter().position(|p| p.winner.is_none() && p.players().is_some()).map(|i| (r, i))
        })
    }

    pub fn active_pair(&self) -> Option<(PlayerId, PlayerId)> {
        self.active().and_then(|(r, i)| self.rounds[r][i].players())
    }

    pub fn current_pair(&self) -> Option<(PlayerId, PlayerId)> {
        self.current.and_then(|(r, i)| self.rounds[r][i].players())
    }

    pub fn begin(&mut self) -> Option<(PlayerId, PlayerId)> {
        self.current = self.active();
        self.current_pair()
    }

    pub fn record(&mut self, winner: PlayerId) {
        let Some((r, i)) = self.current else { return };
        let p = &mut self.rounds[r][i];
        if p.winner.is_some() {
            return;
        }
        let side = if p.a == Some(winner) {
            0
        } else if p.b == Some(winner) {
            1
        } else {
            return;
        };
        p.wins[side] += 1;
        if p.wins[side] >= self.first_to {
            p.winner = Some(winner);
            self.resolve();
        }
    }

    pub fn forfeit(&mut self, player: PlayerId) {
        if !self.forfeited.contains(&player) {
            self.forfeited.push(player);
            self.resolve();
        }
    }

    pub fn contains(&self, player: PlayerId) -> bool {
        self.rounds.first().is_some_and(|r| r.iter().any(|p| p.a == Some(player) || p.b == Some(player)))
    }

    pub fn champion(&self) -> Option<PlayerId> {
        self.rounds.last().and_then(|r| r.first()).and_then(|p| p.winner)
    }

    pub fn standings(&self) -> Vec<(PlayerId, u32)> {
        let mut out: Vec<(PlayerId, u32)> = self.champion().map(|c| (c, 1)).into_iter().collect();
        for round in self.rounds.iter().rev() {
            let place = round.len() as u32 + 1;
            out.extend(round.iter().filter_map(|p| p.loser()).map(|l| (l, place)));
        }
        out
    }
}
