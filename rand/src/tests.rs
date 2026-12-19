// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Known answers from the generators' reference code, then what each method promises.
//!
//! The statistical tests have fixed seeds, so they are deterministic. Each allows five standard
//! deviations or more, so another correct generator would pass them too.

use crate::{Rng, SplitMix64, Xoshiro256PlusPlus, multiply_wide};

/// Replays a list of values, to steer a method down one path.
struct Script {
    values: Vec<u64>,
    next: usize,
}

impl Script {
    fn of(values: &[u64]) -> Script {
        Script {
            values: values.to_vec(),
            next: 0,
        }
    }
}

impl Rng for Script {
    fn next_u64(&mut self) -> u64 {
        let value = self.values[self.next];
        self.next += 1;
        value
    }
}

fn seeded(seed: u64) -> Xoshiro256PlusPlus {
    Xoshiro256PlusPlus::seed_from_u64(seed)
}

// The generators.

#[test]
fn splitmix64_gives_its_reference_s_answers() {
    let mut rng = SplitMix64::new(1234567);
    let expected: [u64; 5] = [
        6457827717110365317,
        3203168211198807973,
        9817491932198370423,
        4593380528125082431,
        16408922859458223821,
    ];
    for value in expected {
        assert_eq!(rng.next_u64(), value);
    }

    let mut from_zero = SplitMix64::new(0);
    assert_eq!(from_zero.next_u64(), 16294208416658607535);
    assert_eq!(from_zero.next_u64(), 7960286522194355700);
    assert_eq!(from_zero.next_u64(), 487617019471545679);
}

#[test]
fn xoshiro256plusplus_gives_its_reference_s_answers() {
    let mut rng = Xoshiro256PlusPlus::from_state([1, 2, 3, 4]).unwrap();
    let expected: [u64; 10] = [
        41943041,
        58720359,
        3588806011781223,
        3591011842654386,
        9228616714210784205,
        9973669472204895162,
        14011001112246962877,
        12406186145184390807,
        15849039046786891736,
        10450023813501588000,
    ];
    for value in expected {
        assert_eq!(rng.next_u64(), value);
    }
}

#[test]
fn a_seed_is_spread_by_splitmix64() {
    let mut rng = seeded(42);
    assert_eq!(
        rng.state(),
        [
            13679457532755275413,
            2949826092126892291,
            5139283748462763858,
            6349198060258255764
        ]
    );
    assert_eq!(rng.next_u64(), 15021278609987233951);
    assert_eq!(rng.next_u64(), 5881210131331364753);
    assert_eq!(rng.next_u64(), 18149643915985481100);
    assert_eq!(rng.next_u64(), 12933668939759105464);
}

#[test]
fn the_state_of_all_zeros_is_refused() {
    assert!(Xoshiro256PlusPlus::from_state([0, 0, 0, 0]).is_none());
    assert!(Xoshiro256PlusPlus::from_state([0, 0, 0, 1]).is_some());
    // No seed leads to it, since SplitMix64 never gives four zeros in a row.
    assert_ne!(seeded(0).state(), [0, 0, 0, 0]);
}

#[test]
fn jumps_land_where_the_reference_lands() {
    let mut rng = Xoshiro256PlusPlus::from_state([1, 2, 3, 4]).unwrap();
    rng.jump();
    assert_eq!(
        rng.state(),
        [
            10122426448480695249,
            8079205330032121950,
            7289065458748526725,
            9477464255293849680
        ]
    );
    assert_eq!(rng.next_u64(), 17043750140134683703);

    let mut rng = Xoshiro256PlusPlus::from_state([1, 2, 3, 4]).unwrap();
    rng.long_jump();
    assert_eq!(
        rng.state(),
        [
            678511610814637056,
            15850499779492529430,
            6002989639035333134,
            3559352929785830385
        ]
    );
    assert_eq!(rng.next_u64(), 13097851138432240629);
}

#[test]
fn the_same_seed_gives_the_same_stream() {
    let (mut first, mut second, mut other) = (seeded(7), seeded(7), seeded(8));
    let mut differs = false;
    for _ in 0..100 {
        let value = first.next_u64();
        assert_eq!(value, second.next_u64());
        if value != other.next_u64() {
            differs = true;
        }
    }
    assert!(differs);
    assert_eq!(first.clone().next_u64(), first.next_u64());
}

// What every generator gets from `next_u64`.

#[test]
fn next_u32_is_the_high_half() {
    let mut rng = Script::of(&[0x0123_4567_89ab_cdef, u64::MAX, 0]);
    assert_eq!(rng.next_u32(), 0x0123_4567);
    assert_eq!(rng.next_u32(), u32::MAX);
    assert_eq!(rng.next_u32(), 0);
}

#[test]
fn next_bool_is_the_top_bit() {
    let mut rng = Script::of(&[1 << 63, (1 << 63) - 1]);
    assert!(rng.next_bool());
    assert!(!rng.next_bool());
}

#[test]
fn next_f64_covers_zero_up_to_but_not_one() {
    let mut rng = Script::of(&[0, u64::MAX, 1 << 63, 1 << 11, (1 << 11) - 1]);
    assert_eq!(rng.next_f64(), 0.0);
    assert_eq!(rng.next_f64(), 1.0 - 1.0 / 9007199254740992.0);
    assert_eq!(rng.next_f64(), 0.5);
    assert_eq!(rng.next_f64(), 1.0 / 9007199254740992.0);
    assert_eq!(rng.next_f64(), 0.0);

    let mut rng = seeded(1);
    for _ in 0..10_000 {
        let value = rng.next_f64();
        assert!(value >= 0.0 && value < 1.0);
    }
}

#[test]
fn multiply_wide_is_the_full_product() {
    let cases: [(u64, u64); 9] = [
        (0, 0),
        (1, 1),
        (u64::MAX, u64::MAX),
        (u64::MAX, 1),
        (u64::MAX, 2),
        (1 << 32, 1 << 32),
        (0xffff_ffff, 0xffff_ffff),
        (0x1234_5678_9abc_def0, 0x0fed_cba9_8765_4321),
        ((1 << 63) + 1, 3),
    ];
    for (left, right) in cases {
        let product = left as u128 * right as u128;
        assert_eq!(
            multiply_wide(left, right),
            ((product >> 64) as u64, product as u64)
        );
    }

    let mut rng = seeded(2);
    for _ in 0..10_000 {
        let (left, right) = (rng.next_u64(), rng.next_u64());
        let product = left as u128 * right as u128;
        assert_eq!(
            multiply_wide(left, right),
            ((product >> 64) as u64, product as u64)
        );
    }
}

#[test]
fn below_scales_a_draw_into_the_bound() {
    // The result is the high half of draw * bound, so these draws give 0, 1, 2 and 5 of 6.
    // A sixth of 2^64 isn't whole: `sixth` is rounded up, and `sixth` itself is a draw that is redone.
    let sixth = u64::MAX / 6 + 1;
    let mut rng = Script::of(&[1, sixth + 1, 2 * sixth, u64::MAX]);
    assert_eq!(rng.below(6), 0);
    assert_eq!(rng.below(6), 1);
    assert_eq!(rng.below(6), 2);
    assert_eq!(rng.below(6), 5);
}

#[test]
fn below_draws_again_where_the_scale_is_uneven() {
    // 2^64 is 1 more than a multiple of 3, so one draw in 2^64 has to be thrown away: zero.
    let mut rng = Script::of(&[0, 0, u64::MAX]);
    assert_eq!(rng.below(3), 2);
    assert_eq!(rng.next, 3);

    // With a bound of 1 nothing is thrown away, and with a power of two nothing is either.
    let mut rng = Script::of(&[0, 0]);
    assert_eq!(rng.below(1), 0);
    assert_eq!(rng.below(1 << 40), 0);
    assert_eq!(rng.next, 2);
}

#[test]
fn below_stays_below_a_bound_of_any_size() {
    let mut rng = seeded(3);
    let bounds: [u64; 8] = [1, 2, 3, 10, 1000, (1 << 63) + 1, u64::MAX - 1, u64::MAX];
    for bound in bounds {
        for _ in 0..2_000 {
            assert!(rng.below(bound) < bound);
        }
    }
}

#[test]
#[should_panic(expected = "a bound of zero")]
fn below_zero_has_no_answer() {
    seeded(4).below(0);
}

#[test]
fn below_is_even_over_a_small_bound() {
    let mut rng = seeded(5);
    let mut counts = [0u32; 6];
    for _ in 0..60_000 {
        counts[rng.below(6) as usize] += 1;
    }
    // Each face expects 10,000 with a standard deviation of 91.
    for count in counts {
        assert!(count > 9_500 && count < 10_500, "{:?}", counts);
    }
}

#[test]
fn ranges_keep_their_ends() {
    let mut rng = seeded(6);
    for _ in 0..5_000 {
        let value = rng.range_u64(10, 20);
        assert!(value >= 10 && value < 20);
        let value = rng.range_i64(-5, 5);
        assert!(value >= -5 && value < 5);
        let value = rng.range_i64(i64::MIN, i64::MAX);
        assert!(value < i64::MAX);
        let value = rng.range_f64(-2.5, 7.5);
        assert!(value >= -2.5 && value < 7.5);
        let index = rng.index(3);
        assert!(index < 3);
    }
    assert_eq!(rng.range_u64(5, 6), 5);
    assert_eq!(rng.range_i64(-1, 0), -1);
    assert_eq!(rng.range_u64(u64::MAX - 1, u64::MAX), u64::MAX - 1);
    assert_eq!(rng.index(1), 0);
}

#[test]
fn ranges_reach_both_ends() {
    let mut rng = seeded(7);
    let (mut lowest, mut highest) = (i64::MAX, i64::MIN);
    for _ in 0..1_000 {
        let value = rng.range_i64(-3, 4);
        if value < lowest {
            lowest = value;
        }
        if value > highest {
            highest = value;
        }
    }
    assert_eq!((lowest, highest), (-3, 3));
}

#[test]
fn range_f64_never_rounds_up_to_its_end() {
    // The largest draw would round to the end of this narrow range, so the start is given.
    let mut rng = Script::of(&[u64::MAX, 0]);
    let (low, high) = (1.0, 1.0 + f64::EPSILON);
    assert_eq!(rng.range_f64(low, high), low);
    assert_eq!(rng.range_f64(low, high), low);
}

#[test]
#[should_panic(expected = "an empty range")]
fn an_empty_range_has_no_answer() {
    seeded(8).range_u64(5, 5);
}

#[test]
#[should_panic(expected = "an empty range")]
fn a_backwards_range_has_no_answer() {
    seeded(8).range_i64(1, -1);
}

#[test]
#[should_panic(expected = "an empty range")]
fn a_range_of_nan_has_no_answer() {
    seeded(8).range_f64(0.0, f64::NAN);
}

#[test]
fn chance_follows_its_probability() {
    let mut rng = seeded(9);
    let mut hits = 0;
    for _ in 0..40_000 {
        assert!(!rng.chance(0.0));
        assert!(rng.chance(1.0));
        assert!(!rng.chance(-1.0));
        assert!(rng.chance(2.0));
        assert!(!rng.chance(f64::NAN));
        if rng.chance(0.25) {
            hits += 1;
        }
    }
    // 10,000 expected, with a standard deviation of 87.
    assert!(hits > 9_500 && hits < 10_500, "{}", hits);
}

#[test]
fn fill_bytes_writes_each_word_low_byte_first() {
    let words: [u64; 3] = [
        0x0807_0605_0403_0201,
        0x100f_0e0d_0c0b_0a09,
        0x1817_1615_1413_1211,
    ];
    let lengths: [usize; 7] = [0, 1, 7, 8, 9, 16, 20];
    for length in lengths {
        let mut rng = Script::of(&words);
        let mut bytes = vec![0u8; length];
        rng.fill_bytes(&mut bytes);
        for at in 0..length {
            assert_eq!(bytes[at], at as u8 + 1, "byte {} of {}", at, length);
        }
        // A word that is only partly used is still spent.
        assert_eq!(rng.next, (length + 7) / 8);
    }
}

// Sequences.

#[test]
fn shuffle_keeps_every_item() {
    let mut rng = seeded(10);
    let mut items: Vec<u32> = (0..100).collect();
    rng.shuffle(&mut items);
    let mut moved = false;
    for at in 0..items.len() {
        if items[at] != at as u32 {
            moved = true;
        }
    }
    assert!(moved);
    items.sort();
    let original: Vec<u32> = (0..100).collect();
    assert_eq!(items, original);

    let mut none: [u8; 0] = [];
    rng.shuffle(&mut none);
    let mut one = [9u8];
    rng.shuffle(&mut one);
    assert_eq!(one, [9]);
}

#[test]
fn shuffle_gives_each_order_as_often() {
    let mut rng = seeded(11);
    let orders: [[u8; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut counts = [0u32; 6];
    for _ in 0..60_000 {
        let mut items = [0u8, 1, 2];
        rng.shuffle(&mut items);
        for order in 0..6 {
            if items == orders[order] {
                counts[order] += 1;
            }
        }
    }
    for count in counts {
        assert!(count > 9_500 && count < 10_500, "{:?}", counts);
    }
}

#[test]
fn choose_picks_from_the_slice() {
    let mut rng = seeded(12);
    let none: [u8; 0] = [];
    assert_eq!(rng.choose(&none), None);
    assert_eq!(rng.choose(&[7u8]), Some(&7));

    let items = ['a', 'b', 'c', 'd'];
    let mut seen = [false; 4];
    for _ in 0..200 {
        let picked = *rng.choose(&items).unwrap();
        for at in 0..4 {
            if items[at] == picked {
                seen[at] = true;
            }
        }
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn sample_indices_are_distinct_and_in_range() {
    let mut rng = seeded(13);
    for _ in 0..200 {
        let picked = rng.sample_indices(10, 4);
        assert_eq!(picked.len(), 4);
        for first in 0..4 {
            assert!(picked[first] < 10);
            for second in 0..first {
                assert_ne!(picked[first], picked[second]);
            }
        }
    }
    assert_eq!(rng.sample_indices(10, 0), Vec::<usize>::new());
    assert_eq!(rng.sample_indices(0, 0), Vec::<usize>::new());

    let mut all = rng.sample_indices(5, 5);
    all.sort();
    assert_eq!(all, [0, 1, 2, 3, 4]);
}

#[test]
fn sample_indices_pick_each_index_as_often() {
    let mut rng = seeded(14);
    let mut counts = [0u32; 5];
    for _ in 0..50_000 {
        let picked = rng.sample_indices(5, 2);
        counts[picked[0]] += 1;
        counts[picked[1]] += 1;
    }
    // Each index is in two fifths of the samples: 20,000, with a standard deviation of 110.
    for count in counts {
        assert!(count > 19_400 && count < 20_600, "{:?}", counts);
    }
}

#[test]
#[should_panic(expected = "a sample larger than its source")]
fn a_sample_can_t_be_larger_than_its_source() {
    seeded(15).sample_indices(3, 4);
}

// Distributions.

fn mean_and_variance(samples: &[f64]) -> (f64, f64) {
    let mut sum = 0.0;
    for sample in samples {
        sum += *sample;
    }
    let mean = sum / samples.len() as f64;
    let mut squares = 0.0;
    for sample in samples {
        squares += (*sample - mean) * (*sample - mean);
    }
    (mean, squares / samples.len() as f64)
}

#[test]
fn the_standard_normal_has_mean_zero_and_variance_one() {
    let mut rng = seeded(16);
    let mut samples = Vec::new();
    let mut within_one = 0;
    for _ in 0..200_000 {
        let value = rng.standard_normal();
        assert!(value.is_finite());
        if value > -1.0 && value < 1.0 {
            within_one += 1;
        }
        samples.push(value);
    }
    let (mean, variance) = mean_and_variance(&samples);
    assert!(mean > -0.012 && mean < 0.012, "{}", mean);
    assert!(variance > 0.98 && variance < 1.02, "{}", variance);
    // 68.27% of the mass is within one standard deviation.
    assert!(
        within_one > 135_500 && within_one < 137_600,
        "{}",
        within_one
    );
}

#[test]
fn normal_moves_and_scales_it() {
    let mut rng = seeded(17);
    let mut samples = Vec::new();
    for _ in 0..100_000 {
        samples.push(rng.normal(10.0, 3.0));
    }
    let (mean, variance) = mean_and_variance(&samples);
    assert!(mean > 9.95 && mean < 10.05, "{}", mean);
    assert!(variance > 8.8 && variance < 9.2, "{}", variance);
    assert_eq!(rng.normal(4.0, 0.0), 4.0);
}

#[test]
fn exponential_has_the_mean_of_its_rate() {
    let mut rng = seeded(18);
    let mut samples = Vec::new();
    for _ in 0..100_000 {
        let value = rng.exponential(4.0);
        assert!(value >= 0.0 && value.is_finite());
        samples.push(value);
    }
    let (mean, variance) = mean_and_variance(&samples);
    assert!(mean > 0.245 && mean < 0.255, "{}", mean);
    assert!(variance > 0.059 && variance < 0.066, "{}", variance);

    // The draw closest to one is the largest answer, and it is finite.
    let mut rng = Script::of(&[u64::MAX, 0]);
    assert!(rng.exponential(1.0) < 40.0);
    assert_eq!(rng.exponential(1.0), 0.0);
}

#[test]
#[should_panic(expected = "a rate that isn't positive")]
fn exponential_needs_a_positive_rate() {
    seeded(19).exponential(0.0);
}

#[test]
#[should_panic(expected = "a negative deviation")]
fn normal_needs_a_deviation_that_isn_t_negative() {
    seeded(19).normal(0.0, -1.0);
}

#[test]
fn works_through_a_mutable_reference() {
    fn roll<R: Rng>(rng: &mut R) -> u64 {
        rng.below(6) + 1
    }
    let mut rng = seeded(20);
    let value = roll(&mut rng);
    assert!(value >= 1 && value <= 6);
}

#[test]
#[should_panic(expected = "a range that is too wide")]
fn a_range_wider_than_any_float_has_no_answer() {
    seeded(8).range_f64(-f64::MAX, f64::MAX);
}

// What breaking the code by hand showed to be unguarded (tools/mutate.py).

#[test]
fn a_state_with_any_one_word_set_is_taken() {
    for word in 0..4 {
        let mut state = [0u64; 4];
        state[word] = 1;
        let rng = Xoshiro256PlusPlus::from_state(state);
        assert!(rng.is_some(), "word {}", word);
        assert_eq!(rng.unwrap().state(), state);
    }
}

#[test]
#[should_panic(expected = "an empty range")]
fn an_empty_range_of_signed_numbers_has_no_answer() {
    seeded(8).range_i64(3, 3);
}

#[test]
#[should_panic(expected = "an empty range")]
fn an_empty_range_of_floats_has_no_answer() {
    seeded(8).range_f64(1.5, 1.5);
}

#[test]
fn range_f64_scales_a_draw_into_the_range() {
    // A half, a quarter and nothing, as `next_f64` reads the top bits.
    let mut rng = Script::of(&[1 << 63, 1 << 62, 0]);
    assert_eq!(rng.range_f64(2.0, 6.0), 4.0);
    assert_eq!(rng.range_f64(2.0, 6.0), 3.0);
    assert_eq!(rng.range_f64(2.0, 6.0), 2.0);
}

#[test]
fn range_f64_is_even_over_its_range() {
    let mut rng = seeded(20);
    let mut samples = Vec::new();
    for _ in 0..50_000 {
        samples.push(rng.range_f64(-1.0, 3.0));
    }
    // An even spread over a width of 4 has the middle for its mean, and 16/12 for its variance.
    let (mean, variance) = mean_and_variance(&samples);
    assert!(mean > 0.97 && mean < 1.03, "{}", mean);
    assert!(variance > 1.30 && variance < 1.37, "{}", variance);
}

#[test]
fn chance_is_never_at_zero_and_always_at_one() {
    // The least draw there is, and the greatest.
    let mut rng = Script::of(&[0, u64::MAX, 0, u64::MAX]);
    assert!(!rng.chance(0.0));
    assert!(!rng.chance(0.0));
    assert!(rng.chance(1.0));
    assert!(rng.chance(1.0));
}

#[test]
fn shuffle_takes_one_draw_for_each_item_but_the_last() {
    // Each draw is a half, which picks the middle of what is left. A fifth draw would run off the
    // end of the script.
    let mut rng = Script::of(&[1 << 63, 1 << 63, 1 << 63, 1 << 63]);
    let mut items = [0, 1, 2, 3, 4];
    rng.shuffle(&mut items);
    assert_eq!(items, [0, 3, 1, 4, 2]);
    assert_eq!(rng.next, 4);

    // One item or none needs no draw at all.
    let mut rng = Script::of(&[]);
    let mut one = [7];
    rng.shuffle(&mut one);
    let mut none: [u8; 0] = [];
    rng.shuffle(&mut none);
    assert_eq!(one, [7]);
}

#[test]
fn sample_indices_take_one_draw_for_each_index() {
    // A half picks the middle of what is left, and no bound here throws that draw back.
    let mut rng = Script::of(&[1 << 63, 1 << 63, 1 << 63]);
    assert_eq!(rng.sample_indices(5, 3), [2, 3, 1]);
    assert_eq!(rng.next, 3);
    assert_eq!(Script::of(&[]).sample_indices(5, 0), []);
}

#[test]
fn the_normal_throws_back_the_center_and_the_rim() {
    let (half, three_quarters) = (1u64 << 63, 3u64 << 62);
    // The center of the disc, where the logarithm has no value. Then a point on its rim, which
    // would give zero. Then a point inside it.
    let mut rng = Script::of(&[half, half, 0, half, three_quarters, half]);
    let value = rng.standard_normal();
    assert_eq!(value, 0.5 * (-2.0 * 0.25f64.ln() / 0.25).sqrt());
    assert_eq!(rng.next, 6);
}

#[test]
fn normal_is_the_standard_draw_scaled_and_then_moved() {
    let (mut one, mut other) = (seeded(21), seeded(21));
    for _ in 0..100 {
        assert_eq!(one.normal(10.0, 3.0), 10.0 + 3.0 * other.standard_normal());
    }
}
