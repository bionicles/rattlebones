// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Versions and requirements against the `semver` crate, which is what Cargo uses.

use ours_rand::{Rng, Xoshiro256PlusPlus};
use std::cmp::Ordering;

const NUMBERS: [&str; 9] = [
    "0",
    "1",
    "2",
    "3",
    "9",
    "10",
    "11",
    "99",
    "18446744073709551615",
];
const IDENTIFIERS: [&str; 17] = [
    "alpha",
    "beta",
    "rc",
    "0",
    "1",
    "2",
    "10",
    "a-b",
    "x",
    "0a",
    "-",
    "A",
    "a1",
    "99999999999999999999999",
    "Z",
    "zZ9",
    "AZaz09",
];

fn pick<'a>(rng: &mut Xoshiro256PlusPlus, from: &[&'a str]) -> &'a str {
    rng.choose(from).unwrap()
}

fn identifiers(rng: &mut Xoshiro256PlusPlus) -> String {
    let mut text = String::from(pick(rng, &IDENTIFIERS));
    for _ in 0..rng.below(3) {
        text.push('.');
        text.push_str(pick(rng, &IDENTIFIERS));
    }
    text
}

/// A well-formed version, with a pre-release half of the time and a build a quarter of it.
fn version_text(rng: &mut Xoshiro256PlusPlus) -> String {
    // The largest number is rare, so that most versions are near each other.
    let numbers = if rng.chance(0.02) {
        &NUMBERS[..]
    } else {
        &NUMBERS[..6]
    };
    let mut text = format!(
        "{}.{}.{}",
        pick(rng, numbers),
        pick(rng, numbers),
        pick(rng, numbers)
    );
    if rng.chance(0.5) {
        text.push('-');
        text.push_str(&identifiers(rng));
    }
    if rng.chance(0.25) {
        text.push('+');
        text.push_str(&identifiers(rng));
    }
    text
}

/// A well-formed requirement of one to three comparators.
fn req_text(rng: &mut Xoshiro256PlusPlus) -> String {
    if rng.chance(0.03) {
        return String::from(pick(rng, &["*", "x", "X", " * "]));
    }
    let mut text = String::new();
    for index in 0..1 + rng.below(3) {
        if index > 0 {
            text.push_str(pick(rng, &[",", ", ", " , "]));
        }
        text.push_str(pick(rng, &["", "", "=", ">", ">=", "<", "<=", "~", "^"]));
        text.push_str(pick(rng, &["", "", " "]));
        let numbers = &NUMBERS[..6];
        text.push_str(pick(rng, numbers));
        match rng.below(8) {
            0 => {}
            1 => text.push_str(pick(rng, &[".*", ".x", ".X", ".*.*"])),
            2 => text.push_str(&format!(".{}", pick(rng, numbers))),
            3 => text.push_str(&format!(
                ".{}{}",
                pick(rng, numbers),
                pick(rng, &[".*", ".x"])
            )),
            _ => {
                text.push_str(&format!(".{}.{}", pick(rng, numbers), pick(rng, numbers)));
                if rng.chance(0.4) {
                    text.push('-');
                    text.push_str(&identifiers(rng));
                }
                if rng.chance(0.1) {
                    text.push('+');
                    text.push_str(&identifiers(rng));
                }
            }
        }
    }
    text
}

/// A text with a few characters changed, dropped or added, which is usually no longer well formed.
fn damaged(rng: &mut Xoshiro256PlusPlus, text: &str) -> String {
    let noise = [
        '.', '-', '+', '0', '1', '9', 'a', 'x', '*', ' ', ',', '=', '>', '<', '~', '^', 'é', '_',
        'v',
    ];
    let mut out = String::new();
    for character in text.chars() {
        match rng.below(12) {
            0 => out.push(*rng.choose(&noise).unwrap()),
            1 => {}
            2 => {
                out.push(character);
                out.push(*rng.choose(&noise).unwrap());
            }
            _ => out.push(character),
        }
    }
    out
}

#[test]
fn versions_read_the_same() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
    for _ in 0..50_000 {
        let text = version_text(&mut rng);
        let ours = ours_semver::Version::parse(&text)
            .unwrap_or_else(|error| panic!("{}: {}", text, error));
        let theirs =
            ref_semver::Version::parse(&text).unwrap_or_else(|error| panic!("{}: {}", text, error));
        assert_eq!(
            (ours.major, ours.minor, ours.patch),
            (theirs.major, theirs.minor, theirs.patch),
            "{}",
            text
        );
        assert_eq!(ours.pre(), theirs.pre.as_str(), "{}", text);
        assert_eq!(ours.build(), theirs.build.as_str(), "{}", text);
        assert_eq!(ours.to_string(), theirs.to_string(), "{}", text);
    }
}

#[test]
fn damaged_versions_are_refused_alike() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(2);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..200_000 {
        let whole = version_text(&mut rng);
        let text = damaged(&mut rng, &whole);
        let ours = ours_semver::Version::parse(&text);
        let theirs = ref_semver::Version::parse(&text);
        assert_eq!(
            ours.is_ok(),
            theirs.is_ok(),
            "{:?}: ours {:?}, theirs {:?}",
            text,
            ours,
            theirs
        );
        if let (Ok(ours), Ok(theirs)) = (&ours, &theirs) {
            assert_eq!(ours.to_string(), theirs.to_string(), "{:?}", text);
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    // The damage has to give plenty of both, or this compares nothing.
    assert!(
        accepted > 20_000 && refused > 20_000,
        "{} accepted, {} refused",
        accepted,
        refused
    );
}

#[test]
fn precedence_is_the_same() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(3);
    let (mut less, mut equal, mut greater) = (0, 0, 0);
    for _ in 0..200_000 {
        let (left, right) = (version_text(&mut rng), version_text(&mut rng));
        let ours = ours_semver::Version::parse(&left)
            .unwrap()
            .cmp_precedence(&ours_semver::Version::parse(&right).unwrap());
        let theirs = ref_semver::Version::parse(&left)
            .unwrap()
            .cmp_precedence(&ref_semver::Version::parse(&right).unwrap());
        assert_eq!(ours, theirs, "{} against {}", left, right);
        match ours {
            Ordering::Less => less += 1,
            Ordering::Equal => equal += 1,
            Ordering::Greater => greater += 1,
        }
    }
    assert!(
        less > 10_000 && equal > 100 && greater > 10_000,
        "{} {} {}",
        less,
        equal,
        greater
    );
}

/// Their `Ord` breaks ties between builds in its own way, so the two are compared where no build
/// decides: there, both orders are the precedence.
#[test]
fn the_total_order_is_the_same_where_no_build_decides() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(4);
    for _ in 0..100_000 {
        let (left, right) = (version_text(&mut rng), version_text(&mut rng));
        let (our_left, our_right) = (
            ours_semver::Version::parse(&left).unwrap(),
            ours_semver::Version::parse(&right).unwrap(),
        );
        let (their_left, their_right) = (
            ref_semver::Version::parse(&left).unwrap(),
            ref_semver::Version::parse(&right).unwrap(),
        );
        if our_left.build() == our_right.build()
            || our_left.cmp_precedence(&our_right) != Ordering::Equal
        {
            assert_eq!(
                our_left.cmp(&our_right),
                their_left.cmp(&their_right),
                "{} against {}",
                left,
                right
            );
        }
        assert_eq!(
            our_left == our_right,
            their_left == their_right,
            "{} against {}",
            left,
            right
        );
    }
}

fn same_op(ours: ours_semver::Op, theirs: ref_semver::Op) -> bool {
    match (ours, theirs) {
        (ours_semver::Op::Exact, ref_semver::Op::Exact) => true,
        (ours_semver::Op::Greater, ref_semver::Op::Greater) => true,
        (ours_semver::Op::GreaterEq, ref_semver::Op::GreaterEq) => true,
        (ours_semver::Op::Less, ref_semver::Op::Less) => true,
        (ours_semver::Op::LessEq, ref_semver::Op::LessEq) => true,
        (ours_semver::Op::Tilde, ref_semver::Op::Tilde) => true,
        (ours_semver::Op::Caret, ref_semver::Op::Caret) => true,
        (ours_semver::Op::Wildcard, ref_semver::Op::Wildcard) => true,
        _ => false,
    }
}

#[test]
fn requirements_read_and_print_the_same() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
    for _ in 0..50_000 {
        let text = req_text(&mut rng);
        let ours = ours_semver::VersionReq::parse(&text)
            .unwrap_or_else(|error| panic!("{:?}: {}", text, error));
        let theirs = ref_semver::VersionReq::parse(&text)
            .unwrap_or_else(|error| panic!("{:?}: {}", text, error));
        assert_eq!(
            ours.comparators().len(),
            theirs.comparators.len(),
            "{:?}",
            text
        );
        for (ours, theirs) in ours.comparators().iter().zip(theirs.comparators.iter()) {
            assert!(
                same_op(ours.op, theirs.op),
                "{:?}: {:?} and {:?}",
                text,
                ours.op,
                theirs.op
            );
            assert_eq!(
                (ours.major, ours.minor, ours.patch),
                (theirs.major, theirs.minor, theirs.patch),
                "{:?}",
                text
            );
            assert_eq!(ours.pre(), theirs.pre.as_str(), "{:?}", text);
        }
        assert_eq!(ours.to_string(), theirs.to_string(), "{:?}", text);
    }
}

#[test]
fn requirements_match_the_same_versions() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(6);
    let (mut matched, mut unmatched) = (0, 0);
    for _ in 0..20_000 {
        let text = req_text(&mut rng);
        let ours = ours_semver::VersionReq::parse(&text).unwrap();
        let theirs = ref_semver::VersionReq::parse(&text).unwrap();
        for _ in 0..25 {
            let version = version_text(&mut rng);
            let our_answer = ours.matches(&ours_semver::Version::parse(&version).unwrap());
            let their_answer = theirs.matches(&ref_semver::Version::parse(&version).unwrap());
            assert_eq!(our_answer, their_answer, "{:?} on {}", text, version);
            if our_answer {
                matched += 1;
            } else {
                unmatched += 1;
            }
        }
    }
    assert!(
        matched > 20_000 && unmatched > 20_000,
        "{} matched, {} didn't",
        matched,
        unmatched
    );
}

#[test]
fn damaged_requirements_are_refused_alike() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(7);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..200_000 {
        let whole = req_text(&mut rng);
        let text = damaged(&mut rng, &whole);
        let ours = ours_semver::VersionReq::parse(&text);
        let theirs = ref_semver::VersionReq::parse(&text);
        assert_eq!(
            ours.is_ok(),
            theirs.is_ok(),
            "{:?}: ours {:?}, theirs {:?}",
            text,
            ours,
            theirs
        );
        if let (Ok(ours), Ok(theirs)) = (&ours, &theirs) {
            assert_eq!(ours.to_string(), theirs.to_string(), "{:?}", text);
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    assert!(
        accepted > 20_000 && refused > 20_000,
        "{} accepted, {} refused",
        accepted,
        refused
    );
}

/// Both stop at 32 comparators, which is Cargo's limit.
#[test]
fn the_limit_of_comparators_is_the_same() {
    for count in [1, 2, 31, 32, 33, 34, 100] {
        let text = vec![">=1.2.3"; count].join(", ");
        let ours = ours_semver::VersionReq::parse(&text);
        let theirs = ref_semver::VersionReq::parse(&text);
        assert_eq!(ours.is_ok(), theirs.is_ok(), "{} comparators", count);
        assert_eq!(
            ours.is_ok(),
            count <= ours_semver::MAX_COMPARATORS,
            "{} comparators",
            count
        );
    }
}
