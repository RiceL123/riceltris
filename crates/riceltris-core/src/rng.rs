use crate::piece::PieceKind;

/// Small deterministic PRNG (xorshift64*). Seeded runs replay identically on every
/// target, which matters for replays and for comparing TUI vs Godot behaviour.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % n as u64) as u32
    }
}

/// 7-bag randomizer: every run of 7 pieces contains each kind once.
#[derive(Clone, Debug)]
pub struct Bag {
    rng: Rng,
    queue: Vec<PieceKind>,
    draws: u64,
}

impl Bag {
    pub fn new(seed: u64) -> Self {
        let mut bag = Self { rng: Rng::new(seed), queue: Vec::with_capacity(14), draws: 0 };
        bag.refill();
        bag
    }

    fn refill(&mut self) {
        while self.queue.len() < 7 {
            let mut set = PieceKind::ALL;
            for i in (1..set.len()).rev() {
                set.swap(i, self.rng.below(i as u32 + 1) as usize);
            }
            self.queue.extend(set);
        }
    }

    /// Pieces taken from the bag so far.
    pub fn draws(&self) -> u64 {
        self.draws
    }

    pub fn next(&mut self) -> PieceKind {
        self.draws += 1;
        let p = self.queue.remove(0);
        self.refill();
        p
    }

    /// Upcoming pieces (always at least 6).
    pub fn preview(&self) -> &[PieceKind] {
        &self.queue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bag_has_all_seven() {
        let mut bag = Bag::new(42);
        for _ in 0..10 {
            let mut seen: Vec<u8> = (0..7).map(|_| bag.next() as u8).collect();
            seen.sort();
            assert_eq!(seen, vec![1, 2, 3, 4, 5, 6, 7]);
        }
    }
}
