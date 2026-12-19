// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! What every generator can do, given only its next 64 bits.

/// A source of random bits. An impl gives [`next_u64`](Rng::next_u64), and gets the rest.
///
/// Every provided method spends whole draws of `next_u64`, so a seeded generator gives the same
/// answers on every machine. The floating-point methods also call `ln`, whose last bit can differ
/// between libraries, so [`standard_normal`](Rng::standard_normal), [`normal`](Rng::normal) and
/// [`exponential`](Rng::exponential) are repeatable only to within that.
pub trait Rng {
    /// The next 64 bits, each as likely to be set as not.
    fn next_u64(&mut self) -> u64;

    /// The high half of a draw, since some generators' low bits are weaker.
    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// The top bit of a draw.
    fn next_bool(&mut self) -> bool {
        self.next_u64() >> 63 == 1
    }

    /// A number from 0 up to but not 1: one of the 2^53 multiples of 2^-53, each as likely.
    fn next_f64(&mut self) -> f64 {
        // Both the 53-bit integer and the product are exact.
        (self.next_u64() >> 11) as f64 * (1.0 / 9007199254740992.0)
    }

    /// Fills the slice, a draw for each eight bytes or part of them, low byte first.
    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        let mut at = 0;
        while at < bytes.len() {
            let mut word = self.next_u64();
            let mut taken = 0;
            while taken < 8 && at < bytes.len() {
                bytes[at] = (word & 0xff) as u8;
                word >>= 8;
                at += 1;
                taken += 1;
            }
        }
    }

    /// A number from 0 up to but not `bound`, each as likely. Panics if the bound is zero.
    ///
    /// This is Lemire's method: the high half of `draw * bound` is the answer, and a draw is redone
    /// if its low half falls among the first `2^64 mod bound` values, which is what makes each
    /// answer come from the same number of draws.
    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            panic!("a bound of zero");
        }
        let (mut high, mut low) = multiply_wide(self.next_u64(), bound);
        if low < bound {
            // 2^64 - bound has the same remainder as 2^64, and fits.
            let uneven = (u64::MAX - bound + 1) % bound;
            while low < uneven {
                let (next_high, next_low) = multiply_wide(self.next_u64(), bound);
                high = next_high;
                low = next_low;
            }
        }
        high
    }

    /// An index into a slice of this length. Panics if the length is zero.
    fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// A number from `low` up to but not `high`. Panics unless `low < high`.
    fn range_u64(&mut self, low: u64, high: u64) -> u64 {
        if low >= high {
            panic!("an empty range");
        }
        low + self.below(high - low)
    }

    /// A number from `low` up to but not `high`. Panics unless `low < high`.
    fn range_i64(&mut self, low: i64, high: i64) -> i64 {
        if low >= high {
            panic!("an empty range");
        }
        // The distance fits in 64 bits without a sign, even from the least i64 to the greatest.
        let span = (high as u64).wrapping_sub(low as u64);
        (low as u64).wrapping_add(self.below(span)) as i64
    }

    /// A number from `low` up to but not `high`. Panics unless `low < high` and `high - low` is finite.
    fn range_f64(&mut self, low: f64, high: f64) -> f64 {
        if !(low < high) {
            panic!("an empty range");
        }
        let span = high - low;
        if !span.is_finite() {
            panic!("a range that is too wide");
        }
        let value = low + span * self.next_f64();
        // The sum can round up to `high` itself, which isn't in the range.
        if value < high { value } else { low }
    }

    /// True with this probability: never at zero or below, always at one or above.
    fn chance(&mut self, probability: f64) -> bool {
        self.next_f64() < probability
    }

    /// Puts the items in a random order, each order as likely (Fisher and Yates's shuffle).
    fn shuffle<T>(&mut self, items: &mut [T]) {
        let mut unplaced = items.len();
        while unplaced > 1 {
            let chosen = self.index(unplaced);
            unplaced -= 1;
            items.swap(unplaced, chosen);
        }
    }

    /// One of the items, each as likely, or `None` if there are none.
    fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }
        Some(&items[self.index(items.len())])
    }

    /// `count` different indices below `len`, in a random order. Each set of that size is as likely,
    /// and so is each order of it. Panics if `count` is more than `len`. It takes memory for `len` indices.
    fn sample_indices(&mut self, len: usize, count: usize) -> Vec<usize> {
        if count > len {
            panic!("a sample larger than its source");
        }
        let mut indices = Vec::with_capacity(len);
        let mut index = 0;
        while index < len {
            indices.push(index);
            index += 1;
        }

        // The first `count` steps of a shuffle.
        let mut placed = 0;
        while placed < count {
            let chosen = placed + self.index(len - placed);
            let held = indices[placed];
            indices[placed] = indices[chosen];
            indices[chosen] = held;
            placed += 1;
        }
        indices.truncate(count);
        indices
    }

    /// A draw from the normal distribution with mean 0 and variance 1 (Marsaglia's polar method).
    fn standard_normal(&mut self) -> f64 {
        loop {
            let x = 2.0 * self.next_f64() - 1.0;
            let y = 2.0 * self.next_f64() - 1.0;
            let square = x * x + y * y;
            // A point in the unit disc, but not its center. About 79% of the tries are.
            if square > 0.0 && square < 1.0 {
                return x * (-2.0 * square.ln() / square).sqrt();
            }
        }
    }

    /// A draw from the normal distribution with this mean and standard deviation. Panics if the
    /// deviation is negative or a NaN.
    fn normal(&mut self, mean: f64, deviation: f64) -> f64 {
        if !(deviation >= 0.0) {
            panic!("a negative deviation");
        }
        mean + deviation * self.standard_normal()
    }

    /// A draw from the exponential distribution, whose mean is `1 / rate`. Panics unless the rate is
    /// positive.
    fn exponential(&mut self, rate: f64) -> f64 {
        if !(rate > 0.0) {
            panic!("a rate that isn't positive");
        }
        // 1 - draw is above zero and at most one, so its logarithm is finite and not positive.
        (0.0 - (1.0 - self.next_f64()).ln()) / rate
    }
}

/// The product of two 64-bit numbers in full, as its high and low halves.
///
/// It uses only 64-bit arithmetic, on halves of 32 bits, and no step of it can overflow.
pub fn multiply_wide(left: u64, right: u64) -> (u64, u64) {
    const HALF: u64 = 0xffff_ffff;
    let (left_high, left_low) = (left >> 32, left & HALF);
    let (right_high, right_low) = (right >> 32, right & HALF);

    let low_low = left_low * right_low;
    let low_high = left_low * right_high;
    let high_low = left_high * right_low;
    let high_high = left_high * right_high;

    // Three numbers below 2^32, so their sum fits with room to spare.
    let middle = (low_low >> 32) + (low_high & HALF) + (high_low & HALF);
    // The true high half is below 2^64, and this is that half, so it doesn't overflow.
    let high = high_high + (low_high >> 32) + (high_low >> 32) + (middle >> 32);
    let low = (middle << 32) | (low_low & HALF);
    (high, low)
}
