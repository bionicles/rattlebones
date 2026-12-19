// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! The generators. Both follow the public-domain reference code of Sebastiano Vigna and David
//! Blackman (<https://prng.di.unimi.it>), and give its answers bit for bit.
//!
//! Neither is for secrets: a few outputs are enough to predict the rest.

use crate::Rng;

/// SplitMix64: one word of state, every seed valid, and a period of 2^64.
///
/// It is the usual way to spread a small seed over a larger generator's state, which is what
/// [`Xoshiro256PlusPlus::seed_from_u64`] does with it. It is also a fine generator for tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> SplitMix64 {
        SplitMix64 { state: seed }
    }
}

impl Rng for SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

/// xoshiro256++ 1.0: a fast general-purpose generator with 256 bits of state and a period of
/// 2^256 - 1. This is the one to use unless there is a reason not to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xoshiro256PlusPlus {
    /// Never all zeros, which is the one state that the generator can't leave.
    state: [u64; 4],
}

/// The polynomials of the reference code's `jump` and `long_jump`.
const JUMP: [u64; 4] = [
    0x180e_c6d3_3cfd_0aba,
    0xd5a6_1266_f0c9_392c,
    0xa958_2618_e03f_c9aa,
    0x39ab_dc45_29b1_661c,
];
const LONG_JUMP: [u64; 4] = [
    0x76e1_5d3e_fefd_cbbf,
    0xc500_4e44_1c52_2fb3,
    0x7771_0069_854e_e241,
    0x3910_9bb0_2acb_e635,
];

impl Xoshiro256PlusPlus {
    /// A generator in this exact state, or `None` for the state of all zeros.
    pub fn from_state(state: [u64; 4]) -> Option<Xoshiro256PlusPlus> {
        if state[0] == 0 && state[1] == 0 && state[2] == 0 && state[3] == 0 {
            return None;
        }
        Some(Xoshiro256PlusPlus { state })
    }

    /// A generator whose state is the first four outputs of [`SplitMix64`] from this seed, as the
    /// reference code advises. Every seed is valid, since those four are never all zeros: SplitMix64
    /// gives each 64-bit value once in its period, so no two outputs in a row are equal.
    pub fn seed_from_u64(seed: u64) -> Xoshiro256PlusPlus {
        let mut seeder = SplitMix64::new(seed);
        let first = seeder.next_u64();
        let second = seeder.next_u64();
        let third = seeder.next_u64();
        let fourth = seeder.next_u64();
        Xoshiro256PlusPlus {
            state: [first, second, third, fourth],
        }
    }

    /// The four words of state, which [`from_state`](Xoshiro256PlusPlus::from_state) takes back.
    pub fn state(&self) -> [u64; 4] {
        self.state
    }

    /// Moves ahead by 2^128 draws. Each call starts a stream that doesn't overlap the last, for
    /// 2^128 threads or tasks.
    pub fn jump(&mut self) {
        self.jump_by(JUMP);
    }

    /// Moves ahead by 2^192 draws, for 2^64 starting points from each of which `jump` gives streams.
    pub fn long_jump(&mut self) {
        self.jump_by(LONG_JUMP);
    }

    fn jump_by(&mut self, polynomial: [u64; 4]) {
        let mut sum = [0u64; 4];
        let mut word = 0;
        while word < 4 {
            let mut bit = 0;
            while bit < 64 {
                if (polynomial[word] >> bit) & 1 == 1 {
                    sum[0] ^= self.state[0];
                    sum[1] ^= self.state[1];
                    sum[2] ^= self.state[2];
                    sum[3] ^= self.state[3];
                }
                self.next_u64();
                bit += 1;
            }
            word += 1;
        }
        self.state = sum;
    }
}

impl Rng for Xoshiro256PlusPlus {
    fn next_u64(&mut self) -> u64 {
        let result = self.state[0]
            .wrapping_add(self.state[3])
            .rotate_left(23)
            .wrapping_add(self.state[0]);

        let shifted = self.state[1] << 17;
        self.state[2] ^= self.state[0];
        self.state[3] ^= self.state[1];
        self.state[1] ^= self.state[2];
        self.state[0] ^= self.state[3];
        self.state[2] ^= shifted;
        self.state[3] = self.state[3].rotate_left(45);

        result
    }
}
