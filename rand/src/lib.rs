// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Seeded random numbers: generators, even integers and floats in a range, shuffles, samples, and
//! draws from the normal and exponential distributions.
//!
//! ```
//! use rand::{Rng, Xoshiro256PlusPlus};
//!
//! let mut rng = Xoshiro256PlusPlus::seed_from_u64(2026);
//! let die = rng.range_u64(1, 7);
//! assert!(die >= 1 && die <= 6);
//!
//! let mut deck: Vec<u8> = (0..52).collect();
//! rng.shuffle(&mut deck);
//! ```
//!
//! Every generator here is seeded by its caller, so a run can be repeated, and the crate does no IO.
//! None of them is for secrets. The crate has no dependency but the standard library and no unsafe
//! code, and is written in Rattle's Rust dialect.

mod generators;
mod rng;

#[cfg(test)]
mod tests;

pub use generators::{SplitMix64, Xoshiro256PlusPlus};
pub use rng::{Rng, multiply_wide};
