// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! The JSON reader and printers against `serde_json`.
//!
//! `serde_json` is built with `float_roundtrip`, so that it rounds a number's text correctly, and
//! with `preserve_order`, so that its objects keep their members in order as ours do.

use ours_rand::{Rng, Xoshiro256PlusPlus};

type Ours = ours_json::Value;
type Theirs = serde_json::Value;

/// Our value as one of theirs. A repeated name keeps its last value, as their reader has it.
fn convert(value: &Ours) -> Theirs {
    match value {
        Ours::Null => Theirs::Null,
        Ours::Bool(value) => Theirs::Bool(*value),
        Ours::Number(number) => {
            if number.is_float() {
                Theirs::Number(serde_json::Number::from_f64(number.as_f64()).unwrap())
            } else if let Some(value) = number.as_u64() {
                Theirs::from(value)
            } else {
                Theirs::from(number.as_i64().unwrap())
            }
        }
        Ours::String(value) => Theirs::String(value.clone()),
        Ours::Array(items) => Theirs::Array(items.iter().map(convert).collect()),
        Ours::Object(members) => {
            let mut map = serde_json::Map::new();
            for (name, member) in members {
                map.insert(name.clone(), convert(member));
            }
            Theirs::Object(map)
        }
    }
}

/// Equality that tells a whole number from a fraction and 0.0 from -0.0, which `==` doesn't.
fn same(left: &Theirs, right: &Theirs) -> bool {
    match (left, right) {
        (Theirs::Number(left), Theirs::Number(right)) => {
            if left.is_f64() || right.is_f64() {
                left.is_f64()
                    && right.is_f64()
                    && left.as_f64().unwrap().to_bits() == right.as_f64().unwrap().to_bits()
            } else {
                left == right
            }
        }
        (Theirs::Array(left), Theirs::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| same(left, right))
        }
        (Theirs::Object(left), Theirs::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|((left_name, left), (right_name, right))| {
                        left_name == right_name && same(left, right)
                    })
        }
        (Theirs::Null, Theirs::Null) => true,
        (Theirs::Bool(left), Theirs::Bool(right)) => left == right,
        (Theirs::String(left), Theirs::String(right)) => left == right,
        _ => false,
    }
}

/// Reads a text with both and checks that they agree. Returns whether the text was accepted.
fn agree(text: &str) -> bool {
    let ours = ours_json::parse(text);
    let theirs = serde_json::from_str::<Theirs>(text);
    match (&ours, &theirs) {
        (Ok(ours), Ok(theirs)) => {
            assert!(
                same(&convert(ours), theirs),
                "{:?}: ours {:?}, theirs {:?}",
                text,
                ours,
                theirs
            );
            true
        }
        (Err(_), Err(_)) => false,
        _ => panic!("{:?}: ours {:?}, theirs {:?}", text, ours, theirs),
    }
}

fn pick<'a>(rng: &mut Xoshiro256PlusPlus, from: &[&'a str]) -> &'a str {
    rng.choose(from).unwrap()
}

fn digits(rng: &mut Xoshiro256PlusPlus, count: u64, out: &mut String) {
    for _ in 0..count {
        out.push((b'0' + rng.below(10) as u8) as char);
    }
}

/// A well-formed number. With `in_range`, its value is a finite `f64` too.
fn number_text(rng: &mut Xoshiro256PlusPlus, in_range: bool, out: &mut String) {
    if rng.chance(0.3) {
        out.push('-');
    }
    match rng.below(10) {
        0 => out.push('0'),
        // The edges of the whole numbers that are kept exactly, and of those an f64 holds.
        1 => out.push_str(pick(
            rng,
            &[
                "18446744073709551615",
                "18446744073709551616",
                "9223372036854775807",
                "9223372036854775808",
                "9223372036854775809",
                "9007199254740992",
                "9007199254740993",
                "4294967296",
            ],
        )),
        _ => {
            out.push((b'1' + rng.below(9) as u8) as char);
            let more = rng.below(23);
            digits(rng, more, out);
        }
    }
    if rng.chance(0.3) {
        out.push('.');
        let count = 1 + rng.below(18);
        digits(rng, count, out);
    }
    if rng.chance(0.25) {
        out.push_str(pick(rng, &["e", "E"]));
        let negative = rng.chance(0.4);
        out.push_str(if negative { "-" } else { pick(rng, &["", "+"]) });
        let limit = if negative || !in_range { 420 } else { 250 };
        out.push_str(&rng.below(limit).to_string());
    }
}

fn hex4(rng: &mut Xoshiro256PlusPlus, code: u32, out: &mut String) {
    let text = if rng.next_bool() {
        format!("\\u{:04x}", code)
    } else {
        format!("\\u{:04X}", code)
    };
    out.push_str(&text);
}

/// A well-formed string, quotes included, that uses every kind of escape.
fn string_text(rng: &mut Xoshiro256PlusPlus, out: &mut String) {
    out.push('"');
    for _ in 0..rng.below(8) {
        match rng.below(12) {
            0 => out.push_str(pick(
                rng,
                &["\\n", "\\t", "\\r", "\\b", "\\f", "\\\"", "\\\\", "\\/"],
            )),
            1 => {
                let code = match rng.below(3) {
                    0 => *rng
                        .choose(&[
                            0x0000, 0x001f, 0x0041, 0x00e9, 0x2028, 0xd7ff, 0xe000, 0xffff,
                        ])
                        .unwrap(),
                    1 => rng.below(0xd800) as u32,
                    _ => 0xe000 + rng.below(0x2000) as u32,
                };
                hex4(rng, code, out);
            }
            2 => {
                let high = 0xd800 + rng.below(0x400) as u32;
                let low = 0xdc00 + rng.below(0x400) as u32;
                hex4(rng, high, out);
                hex4(rng, low, out);
            }
            3 => out.push(
                *rng.choose(&[
                    'é',
                    'ß',
                    '中',
                    '😀',
                    '\u{2028}',
                    '\u{7f}',
                    '\u{80}',
                    '\u{10ffff}',
                    '\u{feff}',
                ])
                .unwrap(),
            ),
            _ => out.push(
                *rng.choose(&[
                    'a', 'b', 'z', 'A', '0', '9', ' ', '/', '\'', ':', ',', '{', ']', 'u', 'n',
                ])
                .unwrap(),
            ),
        }
    }
    out.push('"');
}

fn white_space(rng: &mut Xoshiro256PlusPlus, out: &mut String) {
    if rng.chance(0.25) {
        for _ in 0..1 + rng.below(2) {
            out.push(*rng.choose(&[' ', '\n', '\t', '\r']).unwrap());
        }
    }
}

/// A well-formed value, which nests to at most `depth` more levels.
fn value_text(rng: &mut Xoshiro256PlusPlus, depth: u32, out: &mut String) {
    match rng.below(if depth == 0 { 6 } else { 9 }) {
        0 => out.push_str("null"),
        1 => out.push_str(pick(rng, &["true", "false"])),
        2 | 3 => number_text(rng, true, out),
        4 | 5 => string_text(rng, out),
        6 | 7 => {
            out.push('[');
            white_space(rng, out);
            for index in 0..rng.below(5) {
                if index > 0 {
                    out.push(',');
                    white_space(rng, out);
                }
                value_text(rng, depth - 1, out);
                white_space(rng, out);
            }
            out.push(']');
        }
        _ => {
            out.push('{');
            white_space(rng, out);
            for index in 0..rng.below(5) {
                if index > 0 {
                    out.push(',');
                    white_space(rng, out);
                }
                // A few names turn up again and again, so that some objects repeat a name.
                if rng.chance(0.3) {
                    out.push_str(pick(rng, &["\"a\"", "\"b\"", "\"\"", "\"\\u0061\""]));
                } else {
                    string_text(rng, out);
                }
                white_space(rng, out);
                out.push(':');
                white_space(rng, out);
                value_text(rng, depth - 1, out);
                white_space(rng, out);
            }
            out.push('}');
        }
    }
}

fn document_text(rng: &mut Xoshiro256PlusPlus) -> String {
    let mut out = String::new();
    white_space(rng, &mut out);
    value_text(rng, 5, &mut out);
    white_space(rng, &mut out);
    out
}

/// A text with up to `changes` characters changed, dropped or added.
fn damaged(rng: &mut Xoshiro256PlusPlus, text: &str, changes: u64) -> String {
    let noise = [
        '{', '}', '[', ']', ',', ':', '"', '\\', '0', '1', '9', '-', '+', '.', 'e', 'E', 't', 'n',
        'u', 'f', 'a', ' ', '\n', '\u{0}', '\u{1f}', 'é', '\u{feff}', 'd', '8', 'D', 'c',
    ];
    let mut characters: Vec<char> = text.chars().collect();
    for _ in 0..changes {
        let other = *rng.choose(&noise).unwrap();
        let at = rng.below(characters.len() as u64 + 1) as usize;
        match rng.below(3) {
            0 if at < characters.len() => characters[at] = other,
            1 if at < characters.len() => {
                characters.remove(at);
            }
            _ => characters.insert(at, other),
        }
    }
    characters.into_iter().collect()
}

#[test]
fn well_formed_texts_read_the_same() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
    for _ in 0..100_000 {
        let text = document_text(&mut rng);
        assert!(agree(&text), "{:?} was refused", text);
    }
}

#[test]
fn damaged_texts_are_refused_alike() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(2);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..400_000 {
        let whole = document_text(&mut rng);
        let changes = 1 + rng.below(2);
        let text = damaged(&mut rng, &whole, changes);
        if agree(&text) {
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    // The damage has to give plenty of both, or this compares nothing.
    assert!(
        accepted > 40_000 && refused > 40_000,
        "{} accepted, {} refused",
        accepted,
        refused
    );
}

#[test]
fn numbers_read_the_same() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(3);
    let (mut whole, mut fractions, mut refused) = (0, 0, 0);
    for _ in 0..400_000 {
        let mut text = String::new();
        number_text(&mut rng, false, &mut text);
        if rng.chance(0.2) {
            text = damaged(&mut rng, &text, 1);
        }
        if !agree(&text) {
            refused += 1;
        } else if ours_json::parse(&text)
            .unwrap()
            .as_number()
            .unwrap()
            .is_float()
        {
            fractions += 1;
        } else {
            whole += 1;
        }
    }
    assert!(
        whole > 40_000 && fractions > 40_000 && refused > 4_000,
        "{} whole, {} fractions, {} refused",
        whole,
        fractions,
        refused
    );
}

#[test]
fn numbers_at_the_edges_read_the_same() {
    let texts = [
        "0",
        "-0",
        "0.0",
        "-0.0",
        "0e0",
        "-0e-0",
        "0e999999999999999999999",
        "0.0e-999999999999999999999",
        "1e999999999999999999999",
        "1e-999999999999999999999",
        "-1e999999999999999999999",
        "1e308",
        "1e309",
        "1.7976931348623157e308",
        "1.7976931348623158e308",
        "1.7976931348623159e308",
        "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497791",
        "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497792",
        "4.9e-324",
        "5e-324",
        "2.4703282292062327e-324",
        "2.4703282292062328e-324",
        "2.2250738585072011e-308",
        "2.2250738585072014e-308",
        "18446744073709551615",
        "18446744073709551616",
        "18446744073709551615.0",
        "-9223372036854775808",
        "-9223372036854775809",
        "-18446744073709551615",
        "9007199254740993",
        "9007199254740993.0",
        "0.1",
        "0.30000000000000004",
        "123456789012345678901234567890",
        "0.000000000000000000000000000000000000000000001",
        "1E+2",
        "1e+",
        "1e",
        "1.",
        ".1",
        "01",
        "-01",
        "+1",
        "-",
        "--1",
        "1.e1",
        "0x10",
        "1_000",
        "NaN",
        "Infinity",
        "-Infinity",
        "1e1.5",
    ];
    for text in texts {
        agree(text);
    }
}

#[test]
fn strings_read_the_same() {
    // Escapes in every arrangement, where a surrogate may or may not find its other half.
    let pieces = [
        "\\ud83d", "\\ude00", "\\uD800", "\\uDFFF", "\\udbff", "\\udc00", "\\u0000", "\\u00e9",
        "\\u12", "\\u", "\\uzzzz", "\\u+123", "\\x41", "\\n", "\\\\", "\\\"", "\\/", "\\a", "\\",
        "a", "é", "😀", "\u{1f}", "\n", "\t", "\u{7f}", "\"", " ",
    ];
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(4);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..300_000 {
        let mut text = String::from("\"");
        for _ in 0..rng.below(5) {
            // The well-formed pieces are likelier, or nearly every string would be refused.
            let index = if rng.chance(0.6) {
                rng.below(8) as usize
            } else {
                rng.index(pieces.len())
            };
            text.push_str(pieces[index]);
        }
        text.push('"');
        if agree(&text) {
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    assert!(
        accepted > 30_000 && refused > 30_000,
        "{} accepted, {} refused",
        accepted,
        refused
    );
}

fn random_string(rng: &mut Xoshiro256PlusPlus) -> String {
    let mut out = String::new();
    for _ in 0..rng.below(10) {
        let character = match rng.below(6) {
            0 => char::from_u32(rng.below(0x20) as u32).unwrap(),
            1 => *rng
                .choose(&[
                    '"',
                    '\\',
                    '/',
                    '\u{7f}',
                    '\u{80}',
                    '\u{2028}',
                    '\u{2029}',
                    '\u{feff}',
                    '\u{10ffff}',
                    'é',
                    '😀',
                ])
                .unwrap(),
            2 => loop {
                if let Some(character) = char::from_u32(rng.below(0x11_0000) as u32) {
                    break character;
                }
            },
            _ => (b' ' + rng.below(95) as u8) as char,
        };
        out.push(character);
    }
    out
}

/// A value built directly, with names that don't repeat within an object.
fn random_value(rng: &mut Xoshiro256PlusPlus, depth: u32, fractions: bool) -> Ours {
    match rng.below(if depth == 0 { 6 } else { 9 }) {
        0 => Ours::Null,
        1 => Ours::Bool(rng.next_bool()),
        2 => {
            let bits = rng.next_u64() >> rng.below(64);
            if rng.next_bool() {
                Ours::from(bits)
            } else {
                Ours::from(bits as i64)
            }
        }
        3 if fractions => loop {
            let value = if rng.next_bool() {
                f64::from_bits(rng.next_u64())
            } else {
                rng.range_i64(-100_000, 100_000) as f64 / [1.0, 10.0, 1e3, 1e9][rng.index(4)]
            };
            if value.is_finite() {
                break Ours::from(value);
            }
        },
        3 => Ours::from(rng.range_i64(i64::MIN, i64::MAX)),
        4 | 5 => Ours::from(random_string(rng)),
        6 | 7 => {
            let mut items = Vec::new();
            for _ in 0..rng.below(5) {
                items.push(random_value(rng, depth - 1, fractions));
            }
            Ours::from(items)
        }
        _ => {
            let mut members = Vec::new();
            for index in 0..rng.below(5) {
                let mut name = random_string(rng);
                name.push_str(&index.to_string());
                members.push((name, random_value(rng, depth - 1, fractions)));
            }
            Ours::Object(members)
        }
    }
}

#[test]
fn each_reads_what_the_other_prints() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
    for _ in 0..50_000 {
        let ours = random_value(&mut rng, 5, true);
        let theirs = convert(&ours);

        for text in [
            ours_json::to_string(&ours),
            ours_json::to_string_pretty(&ours),
        ] {
            let read: Theirs =
                serde_json::from_str(&text).unwrap_or_else(|error| panic!("{:?}: {}", text, error));
            assert!(same(&read, &theirs), "{:?}", text);
        }
        for text in [
            serde_json::to_string(&theirs).unwrap(),
            serde_json::to_string_pretty(&theirs).unwrap(),
        ] {
            let read =
                ours_json::parse(&text).unwrap_or_else(|error| panic!("{:?}: {}", text, error));
            assert_eq!(read, ours, "{:?}", text);
        }
    }
}

/// The two print a fraction differently (`1e16` there is `10000000000000000.0` here), and nothing
/// else.
#[test]
fn the_printers_agree_to_the_byte_where_there_are_no_fractions() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(6);
    for _ in 0..50_000 {
        let ours = random_value(&mut rng, 5, false);
        let theirs = convert(&ours);
        assert_eq!(
            ours_json::to_string(&ours),
            serde_json::to_string(&theirs).unwrap()
        );
        assert_eq!(
            ours_json::to_string_pretty(&ours),
            serde_json::to_string_pretty(&theirs).unwrap()
        );
    }
}

#[test]
fn fractions_survive_both_printers() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(7);
    let mut checked = 0;
    while checked < 300_000 {
        let value = match rng.below(4) {
            0 => {
                rng.range_i64(-1_000_000, 1_000_000) as f64
                    / [1.0, 10.0, 100.0, 1e6, 1e12][rng.index(5)]
            }
            1 => rng.next_f64() * [1e-9, 1e-6, 1.0, 1e15, 1e21, 1e22, 1e300][rng.index(7)],
            _ => f64::from_bits(rng.next_u64()),
        };
        if !value.is_finite() {
            continue;
        }
        checked += 1;

        let ours = ours_json::to_string(&Ours::from(value));
        let read: Theirs =
            serde_json::from_str(&ours).unwrap_or_else(|error| panic!("{:?}: {}", ours, error));
        assert!(
            read.is_f64() && read.as_f64().unwrap().to_bits() == value.to_bits(),
            "{:?} from {:e}",
            ours,
            value
        );

        let theirs = serde_json::to_string(&value).unwrap();
        let read =
            ours_json::parse(&theirs).unwrap_or_else(|error| panic!("{:?}: {}", theirs, error));
        let number = read.as_number().unwrap();
        assert!(
            number.is_float() && number.as_f64().to_bits() == value.to_bits(),
            "{:?} from {:e}",
            theirs,
            value
        );
    }
}

/// How deep a text may nest. The one place where the two differ on what to accept: `serde_json`
/// counts its limit of 128 down to zero before it looks at the innermost value, so it reads 127
/// levels, and we read the 128 that `DEFAULT_MAX_DEPTH` says.
#[test]
fn nesting_stops_one_level_later_than_theirs() {
    assert_eq!(ours_json::DEFAULT_MAX_DEPTH, 128);
    for depth in 1..200 {
        let arrays = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let objects = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        for text in [arrays, objects] {
            assert_eq!(
                ours_json::parse(&text).is_ok(),
                depth <= 128,
                "ours at depth {}",
                depth
            );
            assert_eq!(
                serde_json::from_str::<Theirs>(&text).is_ok(),
                depth <= 127,
                "theirs at depth {}",
                depth
            );
            // Given their limit, we stop where they do.
            assert_eq!(
                ours_json::parse_with_depth(&text, 127).is_ok(),
                depth <= 127,
                "ours at depth {} of 127",
                depth
            );
        }
    }
}
