/// A small, deterministic xorshift64 pseudo-random number generator.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a generator from a seed, substituting a non-zero state for seed zero.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// Returns the next pseudo-random 32-bit unsigned integer.
    #[must_use]
    pub fn next_u32(&mut self) -> u32 {
        let mut state = self.state;
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        self.state = state;
        (state >> 32) as u32
    }

    /// Returns a float in `lo..hi`, or `lo` when both bounds are equal.
    #[must_use]
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit_f32()
    }

    /// Returns true with probability `p`; zero is always false and one is always true.
    #[must_use]
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit_f32() < p
    }

    fn unit_f32(&mut self) -> f32 {
        const SCALE: f32 = 1.0 / 16_777_216.0;
        ((self.next_u32() >> 8) as f32) * SCALE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_produces_the_same_sequence() {
        let mut first = Rng::new(42);
        let mut second = Rng::new(42);

        for _ in 0..32 {
            assert_eq!(first.next_u32(), second.next_u32());
        }
    }

    #[test]
    fn zero_seed_does_not_lock_the_generator() {
        let mut rng = Rng::new(0);

        let first = rng.next_u32();
        let second = rng.next_u32();

        assert_ne!(first, second);
        assert_ne!(first, 0);
    }

    #[test]
    fn ranged_floats_stay_within_the_requested_bounds() {
        let mut rng = Rng::new(42);

        for _ in 0..1_000 {
            let value = rng.range_f32(-5.0, 5.0);
            assert!((-5.0..5.0).contains(&value), "value out of range: {value}");
        }

        assert_eq!(rng.range_f32(3.0, 3.0), 3.0);
    }

    #[test]
    fn chance_honours_certain_and_impossible_probabilities() {
        let mut rng = Rng::new(42);

        assert!(!rng.chance(0.0));
        assert!(rng.chance(1.0));
    }
}
