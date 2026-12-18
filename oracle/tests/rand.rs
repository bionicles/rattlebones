// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! The generators against rand_xoshiro's, bit for bit.

use ours_rand::Rng;
use rand_core::{RngCore, SeedableRng};

#[test]
fn splitmix64_agrees_from_any_seed() {
    let mut seeds = ours_rand::SplitMix64::new(1);
    for _ in 0..2_000 {
        let seed = seeds.next_u64();
        let mut ours = ours_rand::SplitMix64::new(seed);
        let mut theirs = rand_xoshiro::SplitMix64::seed_from_u64(seed);
        for _ in 0..32 {
            assert_eq!(ours.next_u64(), theirs.next_u64(), "seed {}", seed);
        }
    }
}

#[test]
fn xoshiro256plusplus_agrees_from_any_seed() {
    let mut seeds = ours_rand::SplitMix64::new(2);
    for _ in 0..2_000 {
        let seed = seeds.next_u64();
        let mut ours = ours_rand::Xoshiro256PlusPlus::seed_from_u64(seed);
        let mut theirs = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(seed);
        for _ in 0..64 {
            assert_eq!(ours.next_u64(), theirs.next_u64(), "seed {}", seed);
        }
    }
}

#[test]
fn xoshiro256plusplus_agrees_from_any_state() {
    let mut words = ours_rand::SplitMix64::new(3);
    for _ in 0..2_000 {
        let state = [
            words.next_u64(),
            words.next_u64(),
            words.next_u64(),
            words.next_u64(),
        ];
        let mut bytes = [0u8; 32];
        for word in 0..4 {
            bytes[word * 8..word * 8 + 8].copy_from_slice(&state[word].to_le_bytes());
        }
        let mut ours = ours_rand::Xoshiro256PlusPlus::from_state(state).unwrap();
        let mut theirs = rand_xoshiro::Xoshiro256PlusPlus::from_seed(bytes);
        for _ in 0..64 {
            assert_eq!(ours.next_u64(), theirs.next_u64(), "state {:?}", state);
        }
    }
}

#[test]
fn jumps_agree() {
    let mut seeds = ours_rand::SplitMix64::new(4);
    for _ in 0..200 {
        let seed = seeds.next_u64();
        let mut ours = ours_rand::Xoshiro256PlusPlus::seed_from_u64(seed);
        let mut theirs = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(seed);
        ours.jump();
        theirs.jump();
        for _ in 0..8 {
            assert_eq!(
                ours.next_u64(),
                theirs.next_u64(),
                "after a jump from seed {}",
                seed
            );
        }
        ours.long_jump();
        theirs.long_jump();
        for _ in 0..8 {
            assert_eq!(
                ours.next_u64(),
                theirs.next_u64(),
                "after a long jump from seed {}",
                seed
            );
        }
    }
}

/// Both write whole draws low byte first. They differ, on purpose, only in a last part of one to
/// four bytes: rand_core takes that from `next_u32`, the high half of a draw, and ours takes the low
/// bytes of a draw as everywhere else, which is one rule in place of two.
#[test]
fn fill_bytes_agrees_but_for_a_short_tail() {
    for length in [0usize, 5, 6, 7, 8, 13, 15, 16, 32, 37, 104] {
        let mut ours = ours_rand::Xoshiro256PlusPlus::seed_from_u64(5);
        let mut theirs = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(5);
        let (mut left, mut right) = (vec![0u8; length], vec![0u8; length]);
        ours.fill_bytes(&mut left);
        RngCore::fill_bytes(&mut theirs, &mut right);
        assert_eq!(left, right, "length {}", length);
    }

    for length in [1usize, 4, 9, 12] {
        let mut ours = ours_rand::Xoshiro256PlusPlus::seed_from_u64(5);
        let mut theirs = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(5);
        let (mut left, mut right) = (vec![0u8; length], vec![0u8; length]);
        ours.fill_bytes(&mut left);
        RngCore::fill_bytes(&mut theirs, &mut right);
        let whole = length / 8 * 8;
        assert_eq!(left[..whole], right[..whole], "length {}", length);
        assert_ne!(left[whole..], right[whole..], "length {}", length);
    }
}
