//! The game's generators, one each in main's memory (`SaveState::main`
//! holds them from power-on): newlib's `rand()` (INF main 0x00133a38),
//! state `*_impure_ptr + 168` (64 bits): `state = state *
//! 6364136223846793005 + 1`, returning `(state >> 32) & 0x7fffffff`, which
//! every caller draws from, so the rules take it as a [`Rng`]; `ccRand()`
//! (main 0x001d9a10), [`Genrand`]; `ccRandS()`, [`rand_s`], and
//! `ccInitRand`, [`init_rand`] (docs/engine/battle.md, "RNG"). `fieldrand`
//! is [`crate::dungeon::Rng`].

/// Something that answers `rand()`.
pub trait Rng {
    /// The next value, 0 to 0x7fffffff.
    fn rand(&mut self) -> i32;
}

/// newlib's generator. `srand(s)` sets the state to `s`; a fresh `_reent`
/// starts at 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rand(pub u64);

impl Default for Rand {
    fn default() -> Self {
        Rand(1)
    }
}

impl Rand {
    pub const MUL: u64 = 6_364_136_223_846_793_005;

    pub fn new(state: u64) -> Self {
        Rand(state)
    }

    /// The next value, 0 to 0x7fffffff.
    pub fn rand(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(Self::MUL).wrapping_add(1);
        ((self.0 >> 32) & 0x7fff_ffff) as i32
    }
}

impl Rng for Rand {
    fn rand(&mut self) -> i32 {
        Rand::rand(self)
    }
}

impl<F: FnMut() -> i32> Rng for F {
    fn rand(&mut self) -> i32 {
        self()
    }
}

/// Counts the draws of another generator (for callers that must know how
/// many values a rule used).
pub struct Counted<'a> {
    pub inner: &'a mut dyn Rng,
    pub count: u32,
}

impl Rng for Counted<'_> {
    fn rand(&mut self) -> i32 {
        self.count += 1;
        self.inner.rand()
    }
}

/// `ccRand`'s source: `genrand()` (main 0x001d9620), MT19937 with the 1998
/// `sgenrand` seeding.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Genrand {
    #[serde(with = "crate::keyed::array")]
    pub mt: [u32; 624],
    /// `mti`: the next word; 624 or more regenerates, 625 (the value in
    /// the executable) seeds with 4352 first.
    pub mti: i32,
}

impl Default for Genrand {
    fn default() -> Self {
        Genrand { mt: [0; 624], mti: 625 }
    }
}

impl Genrand {
    /// The state `sgenrand(seed)` leaves (the loop of `genrand` and
    /// `ccInitRand`), `mti` 624.
    pub fn seeded(seed: u32) -> Genrand {
        let mut g = Genrand::default();
        g.seed(seed);
        g
    }

    pub fn seed(&mut self, mut seed: u32) {
        for w in self.mt.iter_mut() {
            *w = seed & 0xffff_0000;
            seed = seed.wrapping_mul(69069).wrapping_add(1);
            *w |= (seed & 0xffff_0000) >> 16;
            seed = seed.wrapping_mul(69069).wrapping_add(1);
        }
        self.mti = 624;
    }

    /// `genrand()`: the next tempered word.
    pub fn next_u32(&mut self) -> u32 {
        const N: usize = 624;
        const M: usize = 397;
        let mix = |a: u32, b: u32, c: u32| {
            let y = (a & 0x8000_0000) | (b & 0x7fff_ffff);
            c ^ (y >> 1) ^ if y & 1 != 0 { 0x9908_b0df } else { 0 }
        };
        if self.mti >= N as i32 {
            if self.mti == 625 {
                self.seed(4352);
            }
            for k in 0..N - M {
                self.mt[k] = mix(self.mt[k], self.mt[k + 1], self.mt[k + M]);
            }
            for k in N - M..N - 1 {
                self.mt[k] = mix(self.mt[k], self.mt[k + 1], self.mt[k + M - N]);
            }
            self.mt[N - 1] = mix(self.mt[N - 1], self.mt[0], self.mt[M - 1]);
            self.mti = 0;
        }
        let mut y = self.mt[self.mti as usize];
        self.mti += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }
}

impl Rng for Genrand {
    /// `ccRand()`: the word as a signed `int`.
    fn rand(&mut self) -> i32 {
        self.next_u32() as i32
    }
}

/// `ccRandS()` (main 0x001d9c10): `lastRnd = rotl2(((lastRnd ^ 0x1100) -
/// 25939) & 0xffff)`, returned as a `short`. `lastRnd` (main 0x00378aec)
/// is 0 at power-on and never reset.
pub fn rand_s(s: &mut u16) -> i16 {
    let v = u32::from((*s ^ 0x1100).wrapping_sub(25939));
    let r = ((v << 2) | (v >> 14)) as u16;
    *s = r;
    r as i16
}

/// `ccInitRand` (main 0x001d9900), in every scene's set-up
/// (`ccSetupGameCtrl`, 0x00168c78): `ccRand` seeded with 4352, then
/// `ccRand` and `ccRandS` drawn in turn `count` times, `count` the frames
/// since power-on (`ccSys+0x358`). So each arrival has its own `ccRand`;
/// `lastRnd` is moved on, not reset.
pub fn init_rand(count: u32, last_rnd: &mut u16) -> Genrand {
    let mut g = Genrand::seeded(4352);
    for _ in 0..count {
        g.next_u32();
        rand_s(last_rnd);
    }
    g
}

/// The three generators main's memory holds, lent together to whatever
/// draws from them in place (the battle's tasks, the menus, the staff
/// roll): power-on leaves `rand()` at 1, `lastRnd` 0 and `ccRand` unseeded.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gens {
    /// newlib's `rand()` (`*_impure_ptr + 168`).
    pub rand: Rand,
    /// `ccRandS`'s `lastRnd` (INF main 0x00378aec, MUT 0x0038ba6c, OUT
    /// 0x00386e34, QUA 0x00279734).
    pub rand_s: u16,
    /// `ccRand`'s `mt` and `mti` (INF main 0x003ff400, 0x00377fd0).
    pub cc: Genrand,
}

impl Gens {
    /// `ccInitRand` in a set-up ([`init_rand`]): `ccRand` anew and
    /// `lastRnd` moved on by `count` frames.
    pub fn init_rand(&mut self, count: u32) {
        self.cc = init_rand(count, &mut self.rand_s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newlib_sequence() {
        // srand(1) then rand(): newlib's first values.
        let mut r = Rand::default();
        let v: Vec<i32> = (0..3).map(|_| r.rand()).collect();
        assert_eq!(v, [1_481_765_933, 1_085_377_743, 1_270_216_262]);
    }

    #[test]
    fn closures_forward() {
        let mut inner = Rand(5);
        let mut copy = inner;
        let mut f = || inner.rand();
        let a = Rng::rand(&mut f);
        assert_eq!(a, copy.rand());
    }

    #[test]
    fn genrand_seeds_on_first_use() {
        // An unseeded generator seeds with 4352 before its first word.
        let mut a = Genrand::default();
        let mut b = Genrand::seeded(4352);
        let x: Vec<u32> = (0..700).map(|_| a.next_u32()).collect();
        let y: Vec<u32> = (0..700).map(|_| b.next_u32()).collect();
        assert_eq!(x, y);
        assert_eq!(a.mti, 700 - 624);
    }

    #[test]
    fn init_rand_draws_the_frames_since_power_on() {
        // ccInitRand with ccSys+0x358 at 1000, then ccRand (eemu): and
        // lastRnd moved on 1000 ccRandS draws from where it stood.
        let mut s = 0;
        let mut g = init_rand(1000, &mut s);
        let v: Vec<u32> = (0..3).map(|_| g.next_u32()).collect();
        assert_eq!(v, [0x3bc0_7e1f, 0xa399_9e24, 0x2620_455c]);
        let mut t = 0;
        (0..1000).for_each(|_| _ = rand_s(&mut t));
        assert_eq!(s, t);
    }

    #[test]
    fn genrand_first_words() {
        // The game's genrand from the executable's state (eemu).
        let mut g = Genrand::default();
        let v: Vec<u32> = (0..3).map(|_| g.next_u32()).collect();
        assert_eq!(v, [2_291_955_689, 3_368_091_737, 1_325_483_369]);
        assert_eq!(g.mti, 3);
    }
}
