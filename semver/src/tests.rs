// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! The specification's own examples, then the laws that an order has to keep.

use crate::{Comparator, ErrorKind, Op, Version, VersionReq};
use std::cmp::Ordering;

fn version(text: &str) -> Version {
    match Version::parse(text) {
        Ok(version) => version,
        Err(error) => panic!("{} should be a version, but: {}", text, error),
    }
}

fn req(text: &str) -> VersionReq {
    match VersionReq::parse(text) {
        Ok(req) => req,
        Err(error) => panic!("{} should be a requirement, but: {}", text, error),
    }
}

/// The valid versions of the specification's suggested test corpus, https://semver.org.
const VALID: [&str; 31] = [
    "0.0.4",
    "1.2.3",
    "10.20.30",
    "1.1.2-prerelease+meta",
    "1.1.2+meta",
    "1.1.2+meta-valid",
    "1.0.0-alpha",
    "1.0.0-beta",
    "1.0.0-alpha.beta",
    "1.0.0-alpha.beta.1",
    "1.0.0-alpha.1",
    "1.0.0-alpha0.valid",
    "1.0.0-alpha.0valid",
    "1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay",
    "1.0.0-rc.1+build.1",
    "2.0.0-rc.1+build.123",
    "1.2.3-beta",
    "10.2.3-DEV-SNAPSHOT",
    "1.2.3-SNAPSHOT-123",
    "1.0.0",
    "2.0.0",
    "1.1.7",
    "2.0.0+build.1848",
    "2.0.1-alpha.1227",
    "1.0.0-alpha+beta",
    "1.2.3----RC-SNAPSHOT.12.9.1--.12+788",
    "1.2.3----R-S.12.9.1--.12+meta",
    "1.2.3----RC-SNAPSHOT.12.9.1--.12",
    "1.0.0+0.build.1-rc.10000aaa-kk-0.1",
    "18446744073709551615.18446744073709551615.18446744073709551615",
    "1.0.0-0A.is.legal",
];

#[test]
fn parses_the_three_numbers() {
    let it = version("10.20.30");
    assert_eq!((it.major, it.minor, it.patch), (10, 20, 30));
    assert_eq!(it.pre(), "");
    assert_eq!(it.build(), "");
    assert!(!it.is_prerelease());
    assert_eq!(it, Version::new(10, 20, 30));
}

#[test]
fn parses_a_prerelease_and_a_build() {
    let it = version("1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay");
    assert_eq!((it.major, it.minor, it.patch), (1, 0, 0));
    assert_eq!(it.pre(), "alpha-a.b-c-somethinglong");
    assert_eq!(it.build(), "build.1-aef.1-its-okay");
    assert!(it.is_prerelease());

    let only_build = version("1.1.2+meta-valid");
    assert_eq!(only_build.pre(), "");
    assert_eq!(only_build.build(), "meta-valid");
    assert!(!only_build.is_prerelease());
}

#[test]
fn accepts_every_valid_version_and_prints_it_back() {
    for text in VALID {
        assert_eq!(version(text).to_string(), text);
    }
}

#[test]
fn parses_through_from_str() {
    let it: Version = "1.2.3-rc.1".parse().unwrap();
    assert_eq!(it, version("1.2.3-rc.1"));
}

#[test]
fn refuses_what_the_specification_refuses() {
    let refused = [
        ("", ErrorKind::Empty, 0),
        ("1", ErrorKind::ExpectedDot, 1),
        ("1.2", ErrorKind::ExpectedDot, 3),
        ("1.2.", ErrorKind::ExpectedNumber, 4),
        ("1.2.3-", ErrorKind::EmptyIdentifier, 6),
        ("1.2.3+", ErrorKind::EmptyIdentifier, 6),
        ("1.2.3-0123", ErrorKind::LeadingZero, 6),
        ("1.2.3-0123.0123", ErrorKind::LeadingZero, 6),
        ("1.2.3-a.01", ErrorKind::LeadingZero, 8),
        ("1.1.2+.123", ErrorKind::EmptyIdentifier, 6),
        ("+invalid", ErrorKind::ExpectedNumber, 0),
        ("-invalid", ErrorKind::ExpectedNumber, 0),
        ("-invalid+invalid", ErrorKind::ExpectedNumber, 0),
        ("alpha", ErrorKind::ExpectedNumber, 0),
        ("alpha.beta.1", ErrorKind::ExpectedNumber, 0),
        ("1.0.0-alpha..", ErrorKind::EmptyIdentifier, 12),
        ("1.0.0-alpha..1", ErrorKind::EmptyIdentifier, 12),
        ("1.0.0-alpha.", ErrorKind::EmptyIdentifier, 12),
        ("1.0.0-alpha_beta", ErrorKind::UnexpectedCharacter, 11),
        ("1.0.0+build_1", ErrorKind::UnexpectedCharacter, 11),
        ("01.1.1", ErrorKind::LeadingZero, 0),
        ("1.01.1", ErrorKind::LeadingZero, 2),
        ("1.1.01", ErrorKind::LeadingZero, 4),
        ("1.2.3.DEV", ErrorKind::UnexpectedCharacter, 5),
        ("1.2-SNAPSHOT", ErrorKind::ExpectedDot, 3),
        (
            "1.2.31.2.3----RC-SNAPSHOT.12.09.1--..12+788",
            ErrorKind::UnexpectedCharacter,
            6,
        ),
        ("1.2.3-rc.1+build+again", ErrorKind::UnexpectedCharacter, 16),
        (" 1.2.3", ErrorKind::ExpectedNumber, 0),
        ("1.2.3 ", ErrorKind::UnexpectedCharacter, 5),
        ("v1.2.3", ErrorKind::ExpectedNumber, 0),
        ("1.2.3-é", ErrorKind::UnexpectedCharacter, 6),
        ("18446744073709551616.0.0", ErrorKind::NumberTooLarge, 0),
        ("0.0.99999999999999999999999", ErrorKind::NumberTooLarge, 4),
    ];
    for (text, kind, at) in refused {
        match Version::parse(text) {
            Ok(found) => panic!("{:?} was read as {}", text, found),
            Err(error) => assert_eq!((error.kind, error.at), (kind, at), "for {:?}", text),
        }
    }
}

/// Section 11 of the specification gives this chain, lowest first.
const ASCENDING: [&str; 8] = [
    "1.0.0-alpha",
    "1.0.0-alpha.1",
    "1.0.0-alpha.beta",
    "1.0.0-beta",
    "1.0.0-beta.2",
    "1.0.0-beta.11",
    "1.0.0-rc.1",
    "1.0.0",
];

#[test]
fn orders_the_chain_of_section_11() {
    for low in 0..ASCENDING.len() {
        for high in 0..ASCENDING.len() {
            let (left, right) = (version(ASCENDING[low]), version(ASCENDING[high]));
            assert_eq!(
                left.cmp_precedence(&right),
                low.cmp(&high),
                "{} against {}",
                left,
                right
            );
            assert_eq!(
                left.cmp(&right),
                low.cmp(&high),
                "{} against {}",
                left,
                right
            );
        }
    }
}

#[test]
fn orders_numbers_as_numbers() {
    assert!(version("1.0.0") < version("2.0.0"));
    assert!(version("2.0.0") < version("2.1.0"));
    assert!(version("2.1.0") < version("2.1.1"));
    assert!(version("1.9.0") < version("1.10.0"));
    assert!(version("1.0.0-9") < version("1.0.0-10"));
    assert!(version("1.0.0-2") < version("1.0.0-a"));
    assert!(version("1.0.0-A") < version("1.0.0-a"));
    assert!(
        version("1.0.0-a.99999999999999999999999") < version("1.0.0-a.100000000000000000000000")
    );
    assert!(version("1.0.0-rc") < version("1.0.0-rc.0"));
    assert!(version("1.0.0-rc-1") > version("1.0.0-rc.1"));
}

#[test]
fn precedence_ignores_the_build_but_equality_doesn_t() {
    let (first, second) = (
        version("1.0.0+20130313144700"),
        version("1.0.0+exp.sha.5114f85"),
    );
    assert_eq!(first.cmp_precedence(&second), Ordering::Equal);
    assert_ne!(first, second);
    assert_ne!(first.cmp(&second), Ordering::Equal);
    assert_eq!(first.cmp(&second), second.cmp(&first).reverse());
    assert!(version("1.0.0-alpha+z") < version("1.0.0+a"));
}

/// The laws that Rattle asks a lawful `Ord` to prove, checked here on every pair and triple.
#[test]
fn the_order_is_total_and_agrees_with_equality() {
    let mut corpus: Vec<Version> = Vec::new();
    for text in VALID {
        corpus.push(version(text));
    }
    for text in ASCENDING {
        corpus.push(version(text));
    }
    for text in [
        "1.0.0+a",
        "1.0.0+b",
        "1.0.0-alpha+a",
        "0.0.0",
        "1.0.0-0",
        "1.0.0--",
    ] {
        corpus.push(version(text));
    }

    for a in &corpus {
        assert_eq!(a.cmp(a), Ordering::Equal);
        for b in &corpus {
            assert_eq!(a.cmp(b), b.cmp(a).reverse(), "{} against {}", a, b);
            assert_eq!(a.cmp(b) == Ordering::Equal, a == b, "{} against {}", a, b);
            assert_eq!(a.partial_cmp(b), Some(a.cmp(b)));
            if a.cmp_precedence(b) != Ordering::Equal {
                assert_eq!(a.cmp(b), a.cmp_precedence(b), "{} against {}", a, b);
            }
            for c in &corpus {
                if a.cmp(b) != Ordering::Greater && b.cmp(c) != Ordering::Greater {
                    assert_ne!(a.cmp(c), Ordering::Greater, "{} {} {}", a, b, c);
                }
            }
        }
    }
}

#[test]
fn sorts_with_the_library_s_sort() {
    let mut versions = [
        version("1.0.0"),
        version("1.0.0-rc.1"),
        version("0.9.12"),
        version("1.0.0-alpha"),
    ];
    versions.sort();
    let sorted: Vec<String> = versions.iter().map(|it| it.to_string()).collect();
    assert_eq!(sorted, ["0.9.12", "1.0.0-alpha", "1.0.0-rc.1", "1.0.0"]);
}

#[test]
fn bumps_drop_what_is_below() {
    let it = version("1.2.3-rc.1+build.5");
    assert_eq!(it.bump_patch(), Some(version("1.2.4")));
    assert_eq!(it.bump_minor(), Some(version("1.3.0")));
    assert_eq!(it.bump_major(), Some(version("2.0.0")));
    assert_eq!(Version::new(u64::MAX, 0, 0).bump_major(), None);
    assert_eq!(Version::new(0, u64::MAX, 0).bump_minor(), None);
    assert_eq!(Version::new(0, 0, u64::MAX).bump_patch(), None);
}

fn assert_matches(requirement: &str, yes: &[&str], no: &[&str]) {
    let parsed = req(requirement);
    for text in yes {
        assert!(
            parsed.matches(&version(text)),
            "{} should match {}",
            requirement,
            text
        );
    }
    for text in no {
        assert!(
            !parsed.matches(&version(text)),
            "{} should not match {}",
            requirement,
            text
        );
    }
}

#[test]
fn a_bare_version_is_a_caret() {
    assert_eq!(req("1.2.3"), req("^1.2.3"));
    assert_matches(
        "1.2.3",
        &["1.2.3", "1.2.4", "1.9.0", "1.2.3+build"],
        &["1.2.2", "2.0.0", "0.9.0", "1.2.3-rc.1"],
    );
}

#[test]
fn caret_keeps_the_leftmost_number_that_isn_t_zero() {
    assert_matches(
        "^1.2.3",
        &["1.2.3", "1.2.4", "1.3.0", "1.99.99"],
        &["1.2.2", "1.1.9", "2.0.0", "0.2.3"],
    );
    assert_matches(
        "^0.2.3",
        &["0.2.3", "0.2.9"],
        &["0.2.2", "0.3.0", "1.2.3", "0.1.9"],
    );
    assert_matches("^0.0.3", &["0.0.3"], &["0.0.2", "0.0.4", "0.1.3", "1.0.3"]);
    assert_matches("^1.2", &["1.2.0", "1.2.9", "1.3.0"], &["1.1.9", "2.0.0"]);
    assert_matches("^0.2", &["0.2.0", "0.2.9"], &["0.1.9", "0.3.0"]);
    assert_matches("^0.0", &["0.0.0", "0.0.9"], &["0.1.0", "1.0.0"]);
    assert_matches("^1", &["1.0.0", "1.9.9"], &["0.9.9", "2.0.0"]);
    assert_matches("^0", &["0.0.0", "0.9.9"], &["1.0.0"]);
}

#[test]
fn tilde_keeps_the_minor() {
    assert_matches("~1.2.3", &["1.2.3", "1.2.9"], &["1.2.2", "1.3.0", "2.2.3"]);
    assert_matches("~1.2", &["1.2.0", "1.2.9"], &["1.1.9", "1.3.0"]);
    assert_matches("~1", &["1.0.0", "1.9.9"], &["0.9.9", "2.0.0"]);
    assert_matches("~0.0.1", &["0.0.1", "0.0.9"], &["0.0.0", "0.1.0"]);
}

#[test]
fn exact_and_wildcards_fix_what_is_written() {
    assert_matches(
        "=1.2.3",
        &["1.2.3", "1.2.3+build"],
        &["1.2.4", "1.2.2", "1.2.3-rc.1"],
    );
    assert_matches("=1.2", &["1.2.0", "1.2.9"], &["1.3.0", "1.1.9"]);
    assert_matches("=1", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
    assert_matches("1.2.*", &["1.2.0", "1.2.9"], &["1.3.0", "1.1.9"]);
    assert_matches("1.*", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
    assert_matches("1.*.*", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
    assert_matches("1.x", &["1.0.0", "1.9.9"], &["2.0.0"]);
    assert_matches("1.2.X", &["1.2.0"], &["1.3.0"]);
    assert_matches("*", &["0.0.0", "1.2.3", "99.0.0"], &["1.0.0-rc.1"]);
    assert_matches("x", &["0.0.0"], &["1.0.0-rc.1"]);
    assert_matches(" * ", &["0.0.0"], &[]);
}

#[test]
fn comparisons_fill_in_what_isn_t_written() {
    assert_matches(
        ">1.2.3",
        &["1.2.4", "1.3.0", "2.0.0"],
        &["1.2.3", "1.2.2", "0.9.9"],
    );
    assert_matches(">1.2", &["1.3.0", "2.0.0"], &["1.2.0", "1.2.9", "1.1.0"]);
    assert_matches(">1", &["2.0.0", "3.1.4"], &["1.0.0", "1.9.9", "0.1.0"]);
    assert_matches(">=1.2.3", &["1.2.3", "1.2.4", "2.0.0"], &["1.2.2", "0.9.9"]);
    assert_matches(">=1.2", &["1.2.0", "1.3.0", "2.0.0"], &["1.1.9"]);
    assert_matches(">=1", &["1.0.0", "2.0.0"], &["0.9.9"]);
    assert_matches(
        "<1.2.3",
        &["1.2.2", "1.1.9", "0.0.1"],
        &["1.2.3", "1.2.4", "2.0.0"],
    );
    assert_matches("<1.2", &["1.1.9", "0.9.0"], &["1.2.0", "1.2.9", "2.0.0"]);
    assert_matches("<1", &["0.9.9", "0.0.0"], &["1.0.0", "1.2.3"]);
    assert_matches("<=1.2.3", &["1.2.3", "1.2.2", "0.1.0"], &["1.2.4", "2.0.0"]);
    assert_matches("<=1.2", &["1.2.0", "1.2.9", "1.1.0"], &["1.3.0", "2.0.0"]);
    assert_matches("<=1", &["1.0.0", "1.9.9", "0.5.0"], &["2.0.0"]);
}

#[test]
fn every_comparator_has_to_hold() {
    assert_matches(
        ">=1.2.3, <1.8.0",
        &["1.2.3", "1.5.0", "1.7.99"],
        &["1.2.2", "1.8.0", "2.0.0"],
    );
    assert_matches(">=1.2.3,<1.8.0", &["1.5.0"], &["1.8.0"]);
    assert_matches("  >= 1.2.3 ,  < 1.8.0  ", &["1.5.0"], &["1.8.0"]);
    assert_matches(">1.0.0, <1.0.0", &[], &["0.9.9", "1.0.0", "1.0.1"]);
    assert_eq!(req(">=1.2.3, <1.8.0").comparators().len(), 2);
}

#[test]
fn a_prerelease_matches_only_where_one_is_asked_for() {
    // A comparator opts in only for its own major, minor and patch.
    assert_matches(
        ">=1.2.3-alpha",
        &["1.2.3-alpha", "1.2.3-beta", "1.2.3", "1.3.0"],
        &["1.2.3-0", "1.3.0-alpha", "1.2.4-rc.1"],
    );
    assert_matches(
        "^1.2.3-beta.2",
        &[
            "1.2.3-beta.2",
            "1.2.3-beta.10",
            "1.2.3-rc",
            "1.2.3",
            "1.9.0",
        ],
        &["1.2.3-beta.1", "1.2.3-alpha", "1.2.4-beta.9", "2.0.0-alpha"],
    );
    assert_matches(
        "=1.2.3-rc.1",
        &["1.2.3-rc.1", "1.2.3-rc.1+build"],
        &["1.2.3", "1.2.3-rc.2"],
    );
    assert_matches(
        "~1.2.3-rc.1",
        &["1.2.3-rc.1", "1.2.3-rc.2", "1.2.3", "1.2.9"],
        &["1.2.3-beta", "1.3.0", "1.2.4-rc.1"],
    );
    assert_matches(
        "<1.2.3-rc.1",
        &["1.2.3-alpha", "1.2.2", "0.1.0"],
        &["1.2.3-rc.1", "1.2.3", "1.2.2-rc.5"],
    );
    assert_matches(
        ">1.2.3-rc.1, <2.0.0",
        &["1.2.3-rc.2", "1.2.3", "1.9.9"],
        &["1.2.3-rc.1", "2.0.0", "2.0.0-alpha"],
    );
    assert_matches("<2.0.0", &["1.9.9"], &["2.0.0-alpha"]);
}

#[test]
fn reads_each_part_of_a_comparator() {
    let parsed = req(">=1.2.3-rc.1, <2");
    let comparators = parsed.comparators();
    assert_eq!(comparators.len(), 2);
    assert_eq!(comparators[0].op, Op::GreaterEq);
    assert_eq!(
        (
            comparators[0].major,
            comparators[0].minor,
            comparators[0].patch
        ),
        (1, Some(2), Some(3))
    );
    assert_eq!(comparators[0].pre(), "rc.1");
    assert_eq!(comparators[1].op, Op::Less);
    assert_eq!(
        (
            comparators[1].major,
            comparators[1].minor,
            comparators[1].patch
        ),
        (2, None, None)
    );
    assert_eq!(comparators[1].pre(), "");

    assert_eq!(req("1.2.*").comparators()[0].op, Op::Wildcard);
    assert_eq!(req(">=1.*").comparators()[0].op, Op::GreaterEq);
    assert_eq!(req("~1.2").comparators()[0].op, Op::Tilde);
    assert_eq!(req("=1.2.3+build.7").comparators()[0].op, Op::Exact);
    assert_eq!(req("*").comparators().len(), 0);
    assert_eq!(req("*"), VersionReq::any());
}

#[test]
fn prints_a_requirement_in_one_form() {
    let printed = [
        ("1.2.3", "^1.2.3"),
        ("^1.2", "^1.2"),
        (" >= 1.2.3 ,<2", ">=1.2.3, <2"),
        ("1.2.*", "1.2.*"),
        ("1.*.*", "1.*"),
        ("1.x", "1.*"),
        ("X", "*"),
        ("=1.2.3-rc.1+build", "=1.2.3-rc.1"),
        ("~0.0.1", "~0.0.1"),
        ("<=3", "<=3"),
        (">2.1", ">2.1"),
    ];
    for (text, expected) in printed {
        let parsed = req(text);
        assert_eq!(parsed.to_string(), expected);
        assert_eq!(
            req(expected),
            parsed,
            "printing {} and reading it back",
            text
        );
    }
}

#[test]
fn refuses_requirements_that_say_nothing_clear() {
    let refused = [
        ("", ErrorKind::Empty, 0),
        ("   ", ErrorKind::Empty, 3),
        (">", ErrorKind::ExpectedNumber, 1),
        (">=", ErrorKind::ExpectedNumber, 2),
        ("1.2.3,", ErrorKind::ExpectedNumber, 6),
        (",1.2.3", ErrorKind::ExpectedNumber, 0),
        ("1.2.3 1.2.4", ErrorKind::UnexpectedCharacter, 6),
        ("1.2.3 || 2.0.0", ErrorKind::UnexpectedCharacter, 6),
        ("01.2.3", ErrorKind::LeadingZero, 0),
        ("1.2.3.4", ErrorKind::UnexpectedCharacter, 5),
        ("1.*.3", ErrorKind::MisplacedWildcard, 4),
        ("*, 1.2.3", ErrorKind::MisplacedWildcard, 0),
        ("1.2.3, *", ErrorKind::MisplacedWildcard, 7),
        ("*.1", ErrorKind::MisplacedWildcard, 0),
        ("1.2-rc.1", ErrorKind::UnexpectedCharacter, 3),
        ("1-rc.1", ErrorKind::UnexpectedCharacter, 1),
        ("1.2.3-", ErrorKind::EmptyIdentifier, 6),
        ("1.2.3+", ErrorKind::EmptyIdentifier, 6),
        ("1.2.3-01", ErrorKind::LeadingZero, 6),
        ("==1.2.3", ErrorKind::ExpectedNumber, 1),
        ("!1.2.3", ErrorKind::ExpectedNumber, 0),
        ("18446744073709551616", ErrorKind::NumberTooLarge, 0),
    ];
    for (text, kind, at) in refused {
        match VersionReq::parse(text) {
            Ok(found) => panic!("{:?} was read as {}", text, found),
            Err(error) => assert_eq!((error.kind, error.at), (kind, at), "for {:?}", text),
        }
    }
}

#[test]
fn stops_at_the_limit_of_comparators() {
    let mut text = String::from(">=1");
    for _ in 1..crate::MAX_COMPARATORS {
        text.push_str(", >=1");
    }
    assert_eq!(req(&text).comparators().len(), crate::MAX_COMPARATORS);
    text.push_str(", >=1");
    match VersionReq::parse(&text) {
        Ok(_) => panic!("33 comparators were accepted"),
        Err(error) => assert_eq!(error.kind, ErrorKind::TooManyComparators),
    }
}

#[test]
fn a_comparator_matches_alone() {
    let comparator = Comparator::parse(">=1.2").unwrap();
    assert!(comparator.matches(&version("1.2.0")));
    assert!(!comparator.matches(&version("1.1.0")));
    assert_eq!(comparator.to_string(), ">=1.2");
    assert!(Comparator::parse(">=1.2, <2").is_err());
    assert!(Comparator::parse("*").is_err());
}

// What breaking the code by hand showed to be unguarded (tools/mutate.py).

#[test]
fn identifiers_take_every_letter_and_digit_and_the_hyphen() {
    let both = version("1.0.0-AZaz09-.Z.z+AZaz09-.Z.z");
    assert_eq!(both.pre(), "AZaz09-.Z.z");
    assert_eq!(both.build(), "AZaz09-.Z.z");

    // The characters on each side of the three runs.
    for outsider in ["@", "[", "`", "{", "/", ":", "_", "~", "é"] {
        let text = format!("1.0.0-a{}", outsider);
        match Version::parse(&text) {
            Ok(found) => panic!("{:?} was read as {}", text, found),
            Err(error) => assert_eq!(
                (error.kind, error.at),
                (ErrorKind::UnexpectedCharacter, 7),
                "for {:?}",
                text
            ),
        }
    }
}

#[test]
fn an_empty_identifier_is_named_as_one_before_whatever_ends_it() {
    let cases = [
        ("1.2.3-+build", 6),
        ("1.2.3-.1", 6),
        ("1.2.3-a.+build", 8),
        ("1.2.3+.", 6),
    ];
    for (text, at) in cases {
        let error = Version::parse(text).unwrap_err();
        assert_eq!(
            (error.kind, error.at),
            (ErrorKind::EmptyIdentifier, at),
            "for {:?}",
            text
        );
    }
    let cases = [(">=1.2.3-, <2", 8), ("1.2.3- ", 6), ("1.2.3+,1", 6)];
    for (text, at) in cases {
        let error = VersionReq::parse(text).unwrap_err();
        assert_eq!(
            (error.kind, error.at),
            (ErrorKind::EmptyIdentifier, at),
            "for {:?}",
            text
        );
    }
    // Anything else there is a character that doesn't belong.
    let error = Version::parse("1.2.3-?").unwrap_err();
    assert_eq!((error.kind, error.at), (ErrorKind::UnexpectedCharacter, 6));
}

#[test]
fn a_build_may_have_numbers_with_leading_zeros() {
    let built = version("1.2.3+001.0.00");
    assert_eq!(built.build(), "001.0.00");
    assert_eq!(built.to_string(), "1.2.3+001.0.00");
    assert_eq!(version("1.2.3-rc.1+007").build(), "007");
    assert!(req("=1.2.3+001").matches(&version("1.2.3")));
    // A pre-release may not.
    assert_eq!(
        Version::parse("1.2.3-001").unwrap_err().kind,
        ErrorKind::LeadingZero
    );
    assert_eq!(
        VersionReq::parse("=1.2.3-001").unwrap_err().kind,
        ErrorKind::LeadingZero
    );
}

#[test]
fn a_word_is_compared_at_every_letter() {
    let chain = [
        "1.0.0-aa",
        "1.0.0-ab",
        "1.0.0-ac",
        "1.0.0-ba",
        "1.0.0-bab",
        "1.0.0-bac",
        "1.0.0-bb",
    ];
    for index in 1..chain.len() {
        let (lower, higher) = (version(chain[index - 1]), version(chain[index]));
        assert_eq!(
            lower.cmp_precedence(&higher),
            Ordering::Less,
            "{} {}",
            lower,
            higher
        );
        assert_eq!(
            higher.cmp_precedence(&lower),
            Ordering::Greater,
            "{} {}",
            higher,
            lower
        );
    }
}

#[test]
fn a_number_comes_before_a_word_of_any_length() {
    let pairs = [
        ("1.0.0-9", "1.0.0-a"),
        ("1.0.0-10", "1.0.0-a"),
        ("1.0.0-99999", "1.0.0-a"),
        ("1.0.0-22", "1.0.0-1a"),
        ("1.0.0-22", "1.0.0-a1"),
        ("1.0.0-100", "1.0.0-1-0"),
        ("1.0.0-2", "1.0.0-10a"),
    ];
    for (lower, higher) in pairs {
        let (lower, higher) = (version(lower), version(higher));
        assert_eq!(
            lower.cmp_precedence(&higher),
            Ordering::Less,
            "{} {}",
            lower,
            higher
        );
        assert_eq!(
            higher.cmp_precedence(&lower),
            Ordering::Greater,
            "{} {}",
            higher,
            lower
        );
    }
}

#[test]
fn a_caret_below_one_keeps_the_minor_whatever_it_is() {
    assert_matches(
        "^0.1.2",
        &["0.1.2", "0.1.3", "0.1.99"],
        &["0.1.1", "0.2.0", "0.0.2", "1.1.2"],
    );
    assert_matches("^0.2.3", &["0.2.3", "0.2.4"], &["0.2.2", "0.3.0", "0.1.3"]);
    assert_matches("^0.0.3", &["0.0.3"], &["0.0.2", "0.0.4", "0.1.3"]);
    assert_matches(
        "^0.1.2-rc.1",
        &["0.1.2-rc.1", "0.1.2-rc.2", "0.1.2", "0.1.3"],
        &["0.1.2-beta"],
    );
}

#[test]
fn any_comparator_can_be_the_one_that_admits_a_prerelease() {
    assert_matches(
        ">=1.0.0, <2.0.0-rc.1",
        &["1.0.0", "1.5.0", "2.0.0-beta", "2.0.0-rc.0"],
        &["2.0.0-rc.1", "2.0.0-rc.2", "2.0.0", "1.5.0-beta"],
    );
    assert_matches(
        ">=1.0.0-rc.1, <2.0.0, <3.0.0-beta",
        &["1.0.0-rc.1", "1.0.0-rc.2", "1.0.0", "1.9.9"],
        &["1.0.0-beta", "2.0.0-rc.1", "2.0.0", "3.0.0-alpha"],
    );
}

#[test]
fn a_requirement_that_ends_at_a_dot_is_refused() {
    let cases = [
        ("1.", 2),
        ("1.2.", 4),
        (">=1.", 4),
        ("~1.2.", 5),
        ("1.2.3, 2.", 9),
    ];
    for (text, at) in cases {
        let error = VersionReq::parse(text).unwrap_err();
        assert_eq!(
            (error.kind, error.at),
            (ErrorKind::ExpectedNumber, at),
            "for {:?}",
            text
        );
    }
}

#[test]
fn the_limit_of_comparators_is_cargo_s() {
    assert_eq!(crate::MAX_COMPARATORS, 32);
}
