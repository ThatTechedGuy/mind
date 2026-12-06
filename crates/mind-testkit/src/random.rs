//! The seeded random source of all generators.

use std::ops::RangeInclusive;

/// The seed of a generator. The same seed gives the same data on each platform and in each run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Seed(u64);

impl Seed {
    /// Makes a seed from a number.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the number of the seed.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A random source. It uses the SplitMix64 algorithm: it is fast, it needs no library, and its
/// output does not change between Rust versions.
#[derive(Debug, Clone)]
pub(crate) struct Random {
    state: u64,
}

impl Random {
    /// Makes a random source from a seed.
    pub(crate) fn new(seed: Seed) -> Self {
        Self { state: seed.get() }
    }

    /// Returns the next 64 random bits.
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Returns a seed for a part of the data that a caller can make again alone.
    pub(crate) fn next_seed(&mut self) -> Seed {
        Seed::new(self.next_u64())
    }

    /// Returns a number in `bounds`, for example `between(1..=6)`.
    ///
    /// # Panics
    ///
    /// Panics if `bounds` is empty.
    pub(crate) fn between(&mut self, bounds: RangeInclusive<usize>) -> usize {
        let (low, high) = bounds.into_inner();
        assert!(low <= high, "the range must not be empty");
        let width = u64::try_from(high - low).expect("a usize fits in a u64") + 1;
        low + usize::try_from(self.next_u64() % width).expect("the value is less than a usize")
    }

    /// Returns true with a chance of `percent` in 100.
    pub(crate) fn chance(&mut self, percent: usize) -> bool {
        self.between(0..=99) < percent
    }

    /// Returns one item of a list.
    ///
    /// # Panics
    ///
    /// Panics if the list is empty.
    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.between(0..=items.len() - 1)]
    }

    /// Returns one item of a list of `(item, weight)` pairs. An item with weight 6 occurs
    /// 2 times as often as an item with weight 3.
    ///
    /// # Panics
    ///
    /// Panics if the sum of the weights is 0.
    pub(crate) fn pick_weighted<T: Copy>(&mut self, items: &[(T, usize)]) -> T {
        let total: usize = items.iter().map(|(_, weight)| weight).sum();
        let mut roll = self.between(0..=total - 1);
        for &(item, weight) in items {
            if roll < weight {
                return item;
            }
            roll -= weight;
        }
        unreachable!("the roll is less than the sum of the weights")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_numbers() {
        let mut first = Random::new(Seed::new(7));
        let mut second = Random::new(Seed::new(7));
        for _ in 0..100 {
            assert_eq!(first.next_u64(), second.next_u64());
        }
    }

    #[test]
    fn first_value_is_the_reference_value() {
        // The reference value of SplitMix64 for seed 0. Speed tests compare runs,
        // thus a change to the algorithm must fail this test.
        assert_eq!(Random::new(Seed::new(0)).next_u64(), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn between_stays_inside_its_bounds_and_reaches_them() {
        let mut random = Random::new(Seed::new(1));
        let values: Vec<usize> = (0..1000).map(|_| random.between(3..=5)).collect();
        assert!(values.iter().all(|value| (3..=5).contains(value)));
        assert!(values.contains(&3) && values.contains(&5));
    }
}
