use crate::piece::PieceKind;

const MIN_QUEUE: usize = PieceKind::ALL.len();
const XORSHIFT_STAR_MULTIPLIER: u64 = 0x2545_F491_4F6C_DD1D;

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
        self.0.wrapping_mul(XORSHIFT_STAR_MULTIPLIER)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % n as u64) as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Randomizer {
    #[default]
    SevenBag,
    FourteenBag,
    Random,
}

impl Randomizer {
    pub const ALL: [Randomizer; 3] = [Randomizer::SevenBag, Randomizer::FourteenBag, Randomizer::Random];

    pub fn name(self) -> &'static str {
        match self {
            Randomizer::SevenBag => "7-bag",
            Randomizer::FourteenBag => "14-bag",
            Randomizer::Random => "Random",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Randomizer::SevenBag => "7bag",
            Randomizer::FourteenBag => "14bag",
            Randomizer::Random => "random",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.id() == id)
    }
}

#[derive(Clone, Debug)]
pub struct Bag {
    rng: Rng,
    kind: Randomizer,
    queue: Vec<PieceKind>,
    draws: u64,
}

impl Bag {
    pub fn new(seed: u64) -> Self {
        Self::with_randomizer(seed, Randomizer::SevenBag)
    }

    pub fn with_randomizer(seed: u64, kind: Randomizer) -> Self {
        let mut bag = Self { rng: Rng::new(seed), kind, queue: Vec::with_capacity(MIN_QUEUE * 3), draws: 0 };
        bag.refill();
        bag
    }

    pub fn randomizer(&self) -> Randomizer {
        self.kind
    }

    fn refill(&mut self) {
        while self.queue.len() < MIN_QUEUE {
            match self.kind {
                Randomizer::Random => {
                    let k = PieceKind::ALL[self.rng.below(PieceKind::ALL.len() as u32) as usize];
                    self.queue.push(k);
                }
                Randomizer::SevenBag | Randomizer::FourteenBag => {
                    let copies = if self.kind == Randomizer::SevenBag { 1 } else { 2 };
                    let mut set: Vec<PieceKind> = (0..copies).flat_map(|_| PieceKind::ALL).collect();
                    for i in (1..set.len()).rev() {
                        set.swap(i, self.rng.below(i as u32 + 1) as usize);
                    }
                    self.queue.extend(set);
                }
            }
        }
    }

    pub fn draws(&self) -> u64 {
        self.draws
    }

    pub fn draw(&mut self) -> PieceKind {
        self.draws += 1;
        let p = self.queue.remove(0);
        self.refill();
        p
    }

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
            let mut seen: Vec<u8> = (0..7).map(|_| bag.draw() as u8).collect();
            seen.sort();
            assert_eq!(seen, vec![1, 2, 3, 4, 5, 6, 7]);
        }
    }

    #[test]
    fn fourteen_bag_has_each_twice() {
        let mut bag = Bag::with_randomizer(9, Randomizer::FourteenBag);
        for _ in 0..10 {
            let mut seen: Vec<u8> = (0..14).map(|_| bag.draw() as u8).collect();
            seen.sort();
            assert_eq!(seen, vec![1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7]);
        }
    }

    #[test]
    fn random_covers_all_kinds_and_keeps_preview() {
        let mut bag = Bag::with_randomizer(5, Randomizer::Random);
        let mut seen = [0u32; 8];
        for _ in 0..700 {
            assert!(bag.preview().len() >= 6);
            seen[bag.draw() as usize] += 1;
        }
        assert!(seen[1..].iter().all(|&n| n > 50), "{seen:?}");
    }
}
