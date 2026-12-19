// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! RFC 8259's grammar, case by case, and then that printing and reading undo each other.

use crate::{
    DEFAULT_MAX_DEPTH, ErrorKind, Number, Value, parse, parse_with_depth, to_string,
    to_string_pretty,
};
use rand::{Rng, Xoshiro256PlusPlus};

fn read(text: &str) -> Value {
    match parse(text) {
        Ok(value) => value,
        Err(error) => panic!("{:?} should be JSON, but: {}", text, error),
    }
}

fn refuse(text: &str, kind: ErrorKind, at: usize) {
    match parse(text) {
        Ok(value) => panic!("{:?} was read as {}", text, value),
        Err(error) => assert_eq!((error.kind, error.at), (kind, at), "for {:?}", text),
    }
}

fn unsigned(value: u64) -> Value {
    Value::Number(Number::from_u64(value))
}

fn float(value: f64) -> Value {
    Value::Number(Number::from_f64(value).unwrap())
}

fn text(value: &str) -> Value {
    Value::String(String::from(value))
}

fn entry(key: &str, value: Value) -> (String, Value) {
    (String::from(key), value)
}

// Reading.

#[test]
fn reads_the_three_names() {
    assert_eq!(read("null"), Value::Null);
    assert_eq!(read("true"), Value::Bool(true));
    assert_eq!(read("false"), Value::Bool(false));
    assert_eq!(read(" \t\r\n null \n"), Value::Null);
}

#[test]
fn refuses_names_that_are_cut_short_or_misspelled() {
    refuse("nul", ErrorKind::UnexpectedEnd, 3);
    refuse("nulL", ErrorKind::UnexpectedCharacter, 3);
    refuse("truee", ErrorKind::TrailingCharacters, 4);
    refuse("True", ErrorKind::UnexpectedCharacter, 0);
    refuse("fals", ErrorKind::UnexpectedEnd, 4);
    refuse("NaN", ErrorKind::UnexpectedCharacter, 0);
    refuse("Infinity", ErrorKind::UnexpectedCharacter, 0);
    refuse("undefined", ErrorKind::UnexpectedCharacter, 0);
}

#[test]
fn reads_whole_numbers_exactly() {
    assert_eq!(read("0"), unsigned(0));
    assert_eq!(read("7"), unsigned(7));
    assert_eq!(read("12345678901234567890"), unsigned(12345678901234567890));
    assert_eq!(read("18446744073709551615"), unsigned(u64::MAX));
    assert_eq!(read("-1"), Value::Number(Number::from_i64(-1)));
    assert_eq!(
        read("-9223372036854775808"),
        Value::Number(Number::from_i64(i64::MIN))
    );

    assert_eq!(read("42").as_u64(), Some(42));
    assert_eq!(read("42").as_i64(), Some(42));
    assert_eq!(read("42").as_f64(), Some(42.0));
    assert_eq!(read("-42").as_u64(), None);
    assert_eq!(read("-42").as_i64(), Some(-42));
    assert_eq!(read("18446744073709551615").as_i64(), None);
    assert_eq!(read("9223372036854775807").as_i64(), Some(i64::MAX));
}

#[test]
fn reads_what_isn_t_a_whole_number_as_a_float() {
    assert_eq!(read("1.5"), float(1.5));
    assert_eq!(read("-1.5e3"), float(-1500.0));
    assert_eq!(read("1E2"), float(100.0));
    assert_eq!(read("1e+2"), float(100.0));
    assert_eq!(read("1e-2"), float(0.01));
    assert_eq!(read("0.1"), float(0.1));
    assert_eq!(read("1.0"), float(1.0));
    assert_eq!(read("0e0"), float(0.0));
    assert_eq!(read("123e-10000"), float(0.0));
    assert_eq!(read("1.7976931348623157e308"), float(f64::MAX));
    assert_eq!(read("5e-324").as_f64().unwrap().to_bits(), 1);

    // A whole number with a point is still a float, and so 1 and 1.0 differ.
    assert_ne!(read("1.0"), read("1"));
    assert_eq!(read("1.0").as_u64(), None);
    assert!(read("1.0").as_number().unwrap().is_float());
    assert!(!read("1").as_number().unwrap().is_float());
}

#[test]
fn reads_whole_numbers_that_don_t_fit_as_floats() {
    assert_eq!(read("18446744073709551616"), float(18446744073709551616.0));
    assert_eq!(read("-9223372036854775809"), float(-9223372036854775809.0));
    assert_eq!(read("100000000000000000000000000000"), float(1e29));
}

#[test]
fn keeps_the_sign_of_a_negative_zero() {
    let zero = read("-0");
    assert!(zero.as_number().unwrap().is_float());
    assert!(zero.as_f64().unwrap().is_sign_negative());
    assert!(read("-0.0").as_f64().unwrap().is_sign_negative());
    assert!(!read("0.0").as_f64().unwrap().is_sign_negative());
}

#[test]
fn refuses_numbers_outside_the_grammar() {
    refuse("01", ErrorKind::InvalidNumber, 1);
    refuse("-01", ErrorKind::InvalidNumber, 2);
    refuse("-", ErrorKind::InvalidNumber, 1);
    refuse("1.", ErrorKind::InvalidNumber, 2);
    refuse("1.e3", ErrorKind::InvalidNumber, 2);
    refuse("-.5", ErrorKind::InvalidNumber, 1);
    refuse("1e", ErrorKind::InvalidNumber, 2);
    refuse("1e+", ErrorKind::InvalidNumber, 3);
    refuse("1e+-2", ErrorKind::InvalidNumber, 3);
    refuse("--1", ErrorKind::InvalidNumber, 1);
    refuse("-a", ErrorKind::InvalidNumber, 1);
    refuse(".1", ErrorKind::UnexpectedCharacter, 0);
    refuse("+1", ErrorKind::UnexpectedCharacter, 0);
    refuse("0x10", ErrorKind::TrailingCharacters, 1);
    refuse("1_000", ErrorKind::TrailingCharacters, 1);
    refuse("1.2.3", ErrorKind::TrailingCharacters, 3);
    refuse("1e400", ErrorKind::NumberOutOfRange, 0);
    refuse("-1e400", ErrorKind::NumberOutOfRange, 0);
    refuse("[1, 2e999]", ErrorKind::NumberOutOfRange, 4);
}

#[test]
fn reads_text_and_its_escapes() {
    assert_eq!(read(r#""""#), text(""));
    assert_eq!(read(r#""hello""#), text("hello"));
    assert_eq!(read(r#""a\"b\\c\/d""#), text("a\"b\\c/d"));
    assert_eq!(read(r#""\b\f\n\r\t""#), text("\u{8}\u{c}\n\r\t"));
    assert_eq!(read(r#""\u0041\u00e9\u4e2d""#), text("Aé中"));
    assert_eq!(read(r#""\u00E9""#), text("é"));
    assert_eq!(read(r#""\u0000""#), text("\u{0}"));
    assert_eq!(read(r#""\ud83d\ude00""#), text("😀"));
    assert_eq!(read(r#""\uD834\uDD1E clef""#), text("𝄞 clef"));
    assert_eq!(read("\"é中😀\""), text("é中😀"));
    assert_eq!(read("\"\u{7f}\""), text("\u{7f}"));
    assert_eq!(read(r#""a\u0062c\n""#).as_str(), Some("abc\n"));
}

#[test]
fn refuses_text_that_is_cut_short_or_badly_escaped() {
    refuse(r#""abc"#, ErrorKind::UnexpectedEnd, 4);
    refuse(r#"""#, ErrorKind::UnexpectedEnd, 1);
    refuse(r#""\"#, ErrorKind::UnexpectedEnd, 2);
    refuse(r#""\x41""#, ErrorKind::InvalidEscape, 2);
    refuse(r#""\a""#, ErrorKind::InvalidEscape, 2);
    refuse(r#""\'""#, ErrorKind::InvalidEscape, 2);
    refuse(r#""\u12G4""#, ErrorKind::InvalidEscape, 5);
    refuse(r#""\u12""#, ErrorKind::InvalidEscape, 5);
    refuse(r#""\u12"#, ErrorKind::UnexpectedEnd, 5);
    refuse(r#""\U0041""#, ErrorKind::InvalidEscape, 2);
    refuse("\"a\nb\"", ErrorKind::ControlCharacter, 2);
    refuse("\"\t\"", ErrorKind::ControlCharacter, 1);
    refuse("\"\u{0}\"", ErrorKind::ControlCharacter, 1);
    refuse("'single'", ErrorKind::UnexpectedCharacter, 0);
}

#[test]
fn refuses_half_of_a_surrogate_pair() {
    refuse(r#""\ud800""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\udc00""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud800\u0041""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud800x""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud800\n""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""ab\ude00\ud83d""#, ErrorKind::LoneSurrogate, 3);
    refuse(r#""\ud800\ud800""#, ErrorKind::LoneSurrogate, 1);
}

#[test]
fn reads_arrays() {
    assert_eq!(read("[]"), Value::Array(Vec::new()));
    assert_eq!(read("[ ]"), Value::Array(Vec::new()));
    assert_eq!(read("[1]"), Value::Array(vec![unsigned(1)]));
    assert_eq!(
        read(" [ 1 , true , null , \"x\" ] "),
        Value::Array(vec![unsigned(1), Value::Bool(true), Value::Null, text("x")])
    );
    assert_eq!(
        read("[[],[[]]]"),
        Value::Array(vec![
            Value::Array(Vec::new()),
            Value::Array(vec![Value::Array(Vec::new())])
        ])
    );
}

#[test]
fn refuses_arrays_with_a_comma_too_many_or_too_few() {
    refuse("[1,]", ErrorKind::UnexpectedCharacter, 3);
    refuse("[,1]", ErrorKind::UnexpectedCharacter, 1);
    refuse("[1 2]", ErrorKind::UnexpectedCharacter, 3);
    refuse("[1,,2]", ErrorKind::UnexpectedCharacter, 3);
    refuse("[", ErrorKind::UnexpectedEnd, 1);
    refuse("[1", ErrorKind::UnexpectedEnd, 2);
    refuse("[1,", ErrorKind::UnexpectedEnd, 3);
    refuse("]", ErrorKind::UnexpectedCharacter, 0);
    refuse("[1}", ErrorKind::UnexpectedCharacter, 2);
    refuse("[] []", ErrorKind::TrailingCharacters, 3);
    refuse("[]]", ErrorKind::TrailingCharacters, 2);
}

#[test]
fn reads_objects_in_the_order_that_they_were_written() {
    assert_eq!(read("{}"), Value::Object(Vec::new()));
    assert_eq!(read("{ }"), Value::Object(Vec::new()));
    assert_eq!(
        read(r#"{"a":1}"#),
        Value::Object(vec![entry("a", unsigned(1))])
    );
    assert_eq!(
        read(r#" { "b" : [ ] , "a" : { "c" : null } , "" : "" } "#),
        Value::Object(vec![
            entry("b", Value::Array(Vec::new())),
            entry("a", Value::Object(vec![entry("c", Value::Null)])),
            entry("", text("")),
        ])
    );
}

#[test]
fn refuses_objects_that_miss_a_part() {
    refuse(r#"{"a":1,}"#, ErrorKind::UnexpectedCharacter, 7);
    refuse(r#"{"a" 1}"#, ErrorKind::UnexpectedCharacter, 5);
    refuse(r#"{a:1}"#, ErrorKind::UnexpectedCharacter, 1);
    refuse(r#"{"a":}"#, ErrorKind::UnexpectedCharacter, 5);
    refuse(r#"{"a":1 "b":2}"#, ErrorKind::UnexpectedCharacter, 7);
    refuse(r#"{1:2}"#, ErrorKind::UnexpectedCharacter, 1);
    refuse(r#"{,}"#, ErrorKind::UnexpectedCharacter, 1);
    refuse(r#"{"a":1]"#, ErrorKind::UnexpectedCharacter, 6);
    refuse("{", ErrorKind::UnexpectedEnd, 1);
    refuse(r#"{"a""#, ErrorKind::UnexpectedEnd, 4);
    refuse(r#"{"a":"#, ErrorKind::UnexpectedEnd, 5);
    refuse(r#"{"a":1"#, ErrorKind::UnexpectedEnd, 6);
    refuse(r#"{"a":1,"#, ErrorKind::UnexpectedEnd, 7);
}

#[test]
fn refuses_what_isn_t_one_value() {
    refuse("", ErrorKind::UnexpectedEnd, 0);
    refuse("   ", ErrorKind::UnexpectedEnd, 3);
    refuse("1 2", ErrorKind::TrailingCharacters, 2);
    refuse("null,", ErrorKind::TrailingCharacters, 4);
    refuse("\u{feff}1", ErrorKind::UnexpectedCharacter, 0);
    refuse("// note\n1", ErrorKind::UnexpectedCharacter, 0);
    refuse("\u{a0}1", ErrorKind::UnexpectedCharacter, 0);
}

#[test]
fn stops_at_the_depth_limit() {
    let mut deepest = String::new();
    for _ in 0..DEFAULT_MAX_DEPTH {
        deepest.push('[');
    }
    for _ in 0..DEFAULT_MAX_DEPTH {
        deepest.push(']');
    }
    assert!(parse(&deepest).is_ok());

    let mut too_deep = String::from("[");
    too_deep.push_str(&deepest);
    too_deep.push(']');
    refuse(&too_deep, ErrorKind::TooDeep, DEFAULT_MAX_DEPTH);

    assert!(parse_with_depth("[[1]]", 2).is_ok());
    assert!(parse_with_depth("{\"a\":[1]}", 2).is_ok());
    assert_eq!(
        parse_with_depth("[[[1]]]", 2).unwrap_err().kind,
        ErrorKind::TooDeep
    );
    assert_eq!(
        parse_with_depth("{\"a\":{\"b\":{}}}", 2).unwrap_err().at,
        10
    );
    assert!(parse_with_depth("1", 0).is_ok());
    assert_eq!(
        parse_with_depth("[]", 0).unwrap_err().kind,
        ErrorKind::TooDeep
    );

    // A limit stops the stack from overflowing on a long run of brackets.
    let mut hostile = String::new();
    for _ in 0..100_000 {
        hostile.push('[');
    }
    refuse(&hostile, ErrorKind::TooDeep, DEFAULT_MAX_DEPTH);
}

#[test]
fn says_where_an_error_is_by_line_and_column() {
    let source = "{\n  \"a\": [1, 2,\n  é ]\n}";
    let error = parse(source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::UnexpectedCharacter);
    assert_eq!(error.line_column(source), (3, 3));
    assert_eq!(parse("?").unwrap_err().line_column("?"), (1, 1));
    assert_eq!(parse("[1,\n").unwrap_err().line_column("[1,\n"), (2, 1));
    assert_eq!(
        parse("[\"é\", x]").unwrap_err().line_column("[\"é\", x]"),
        (1, 7)
    );
    assert_eq!(error.to_string(), "unexpected character at byte 18");
}

// Looking inside.

#[test]
fn looks_up_members_and_elements() {
    let value =
        read(r#"{"name":"rattle","tags":["a","b"],"stars":2400,"ok":true,"none":null,"pi":3.5}"#);
    assert_eq!(value.get("name").and_then(Value::as_str), Some("rattle"));
    assert_eq!(value.get("stars").and_then(Value::as_u64), Some(2400));
    assert_eq!(value.get("ok").and_then(Value::as_bool), Some(true));
    assert_eq!(value.get("pi").and_then(Value::as_f64), Some(3.5));
    assert!(value.get("none").unwrap().is_null());
    assert!(value.get("missing").is_none());
    assert_eq!(
        value.get("tags").and_then(|tags| tags.at(1)),
        Some(&text("b"))
    );
    assert!(value.get("tags").unwrap().at(2).is_none());
    assert_eq!(
        value
            .get("tags")
            .and_then(Value::as_array)
            .map(|tags| tags.len()),
        Some(2)
    );
    assert_eq!(value.as_object().map(|members| members.len()), Some(6));

    // The wrong kind of value gives nothing, and never panics.
    assert!(value.at(0).is_none());
    assert!(value.get("name").unwrap().get("x").is_none());
    assert!(value.as_str().is_none() && value.as_array().is_none() && value.as_bool().is_none());
    assert!(value.as_u64().is_none() && value.as_i64().is_none() && value.as_f64().is_none());
    assert!(text("x").as_object().is_none() && text("x").as_number().is_none());
    assert!(!value.is_null());
}

#[test]
fn the_last_of_two_equal_names_wins() {
    let value = read(r#"{"a":1,"b":2,"a":3}"#);
    assert_eq!(value.get("a"), Some(&unsigned(3)));
    assert_eq!(value.as_object().unwrap().len(), 3);
    assert_eq!(to_string(&value), r#"{"a":1,"b":2,"a":3}"#);
}

#[test]
fn follows_a_pointer_of_rfc_6901() {
    // The RFC's own example.
    let value = read(
        r#"{"foo":["bar","baz"],"":0,"a/b":1,"c%d":2,"e^f":3,"g|h":4,"i\\j":5,"k\"l":6," ":7,"m~n":8}"#,
    );
    assert_eq!(value.pointer(""), Some(&value));
    assert_eq!(
        value.pointer("/foo"),
        Some(&Value::Array(vec![text("bar"), text("baz")]))
    );
    assert_eq!(value.pointer("/foo/0"), Some(&text("bar")));
    assert_eq!(value.pointer("/"), Some(&unsigned(0)));
    assert_eq!(value.pointer("/a~1b"), Some(&unsigned(1)));
    assert_eq!(value.pointer("/c%d"), Some(&unsigned(2)));
    assert_eq!(value.pointer("/e^f"), Some(&unsigned(3)));
    assert_eq!(value.pointer("/g|h"), Some(&unsigned(4)));
    assert_eq!(value.pointer("/i\\j"), Some(&unsigned(5)));
    assert_eq!(value.pointer("/k\"l"), Some(&unsigned(6)));
    assert_eq!(value.pointer("/ "), Some(&unsigned(7)));
    assert_eq!(value.pointer("/m~0n"), Some(&unsigned(8)));

    assert_eq!(value.pointer("/foo/2"), None);
    assert_eq!(value.pointer("/foo/01"), None);
    assert_eq!(value.pointer("/foo/-"), None);
    assert_eq!(value.pointer("/foo/1x"), None);
    assert_eq!(value.pointer("/foo/"), None);
    assert_eq!(value.pointer("/foo/99999999999999999999999"), None);
    assert_eq!(value.pointer("foo"), None);
    assert_eq!(value.pointer("/nope"), None);
    assert_eq!(value.pointer("/foo/0/deeper"), None);
    assert_eq!(value.pointer("/m~2n"), None);
    assert_eq!(value.pointer("/m~"), None);
    assert_eq!(
        read(r#"{"a":{"b":[10,{"c":true}]}}"#).pointer("/a/b/1/c"),
        Some(&Value::Bool(true))
    );
}

#[test]
fn builds_values_from_plain_ones() {
    assert_eq!(Value::from(true), Value::Bool(true));
    assert_eq!(Value::from(7u64), unsigned(7));
    assert_eq!(Value::from(-7i64), read("-7"));
    assert_eq!(Value::from(7i64), unsigned(7));
    assert_eq!(Value::from(1.5), float(1.5));
    assert_eq!(Value::from(f64::NAN), Value::Null);
    assert_eq!(Value::from(f64::INFINITY), Value::Null);
    assert_eq!(Value::from("x"), text("x"));
    assert_eq!(Value::from(String::from("x")), text("x"));
    assert_eq!(
        Value::from(vec![Value::Null]),
        Value::Array(vec![Value::Null])
    );

    assert!(Number::from_f64(f64::NAN).is_none());
    assert!(Number::from_f64(f64::NEG_INFINITY).is_none());
    assert_eq!(Number::from_i64(5), Number::from_u64(5));
    assert_eq!(Number::from_i64(-5).as_i64(), Some(-5));
    assert_eq!(Number::from_i64(-5).as_u64(), None);
    assert_eq!(Number::from_u64(u64::MAX).as_f64(), 18446744073709551615.0);
    assert_eq!(Number::from_f64(2.5).unwrap().as_f64(), 2.5);
    assert_eq!(Number::from_f64(2.0).unwrap().as_u64(), None);
}

// Printing.

#[test]
fn prints_with_no_space_to_spare() {
    assert_eq!(to_string(&Value::Null), "null");
    assert_eq!(to_string(&Value::Bool(true)), "true");
    assert_eq!(to_string(&Value::Bool(false)), "false");
    assert_eq!(to_string(&unsigned(0)), "0");
    assert_eq!(to_string(&unsigned(u64::MAX)), "18446744073709551615");
    assert_eq!(to_string(&Value::from(-1i64)), "-1");
    assert_eq!(to_string(&Value::from(i64::MIN)), "-9223372036854775808");
    assert_eq!(to_string(&Value::Array(Vec::new())), "[]");
    assert_eq!(to_string(&Value::Object(Vec::new())), "{}");
    let value = read(r#" { "a" : [ 1 , 2.5 , "x" ] , "b" : { "c" : null } } "#);
    assert_eq!(to_string(&value), r#"{"a":[1,2.5,"x"],"b":{"c":null}}"#);
    assert_eq!(value.to_string(), to_string(&value));
    assert_eq!(format!("{}", value), to_string(&value));
}

#[test]
fn prints_a_float_so_that_it_reads_back_as_one() {
    assert_eq!(to_string(&float(1.5)), "1.5");
    assert_eq!(to_string(&float(1.0)), "1.0");
    assert_eq!(to_string(&float(100.0)), "100.0");
    assert_eq!(to_string(&float(-0.0)), "-0.0");
    assert_eq!(to_string(&float(0.1)), "0.1");
    assert_eq!(to_string(&float(-2.5e-3)), "-0.0025");
    assert_eq!(to_string(&float(1e300)), "1e300");
    assert_eq!(to_string(&float(1.5e-10)), "1.5e-10");
    assert_eq!(to_string(&float(f64::MAX)), "1.7976931348623157e308");
    assert_eq!(to_string(&float(5e-324)), "5e-324");
    assert_eq!(
        to_string(&float(123456789012345680000.0)),
        "123456789012345680000.0"
    );
    assert_eq!(to_string(&float(1e21)), "1e21");

    let tricky = [
        0.1,
        0.2,
        0.30000000000000004,
        1e15,
        1e16,
        1e21,
        1e22,
        9007199254740993.0,
        2.2250738585072014e-308,
        4.9e-324,
        1.0 / 3.0,
        -1e-7,
        123456.789e3,
    ];
    for value in tricky {
        let printed = to_string(&float(value));
        let back = read(&printed);
        assert!(
            back.as_number().unwrap().is_float(),
            "{} lost its point",
            printed
        );
        assert_eq!(
            back.as_f64().unwrap().to_bits(),
            value.to_bits(),
            "{}",
            printed
        );
    }
}

#[test]
fn escapes_only_what_it_has_to() {
    assert_eq!(to_string(&text("")), r#""""#);
    assert_eq!(to_string(&text("plain")), r#""plain""#);
    assert_eq!(to_string(&text("a\"b\\c/d")), r#""a\"b\\c/d""#);
    assert_eq!(to_string(&text("\u{8}\u{c}\n\r\t")), r#""\b\f\n\r\t""#);
    assert_eq!(
        to_string(&text("\u{0}\u{1}\u{1f}")),
        r#""\u0000\u0001\u001f""#
    );
    assert_eq!(to_string(&text("é中😀\u{7f}")), "\"é中😀\u{7f}\"");
    assert_eq!(
        to_string(&Value::Object(vec![entry("k\"ey\n", Value::Null)])),
        r#"{"k\"ey\n":null}"#
    );
}

#[test]
fn prints_with_two_spaces_for_each_level() {
    let value = read(r#"{"a":1,"b":[1,2,[]],"c":{},"d":{"e":[{"f":null}]},"g":"x"}"#);
    let expected = "{
  \"a\": 1,
  \"b\": [
    1,
    2,
    []
  ],
  \"c\": {},
  \"d\": {
    \"e\": [
      {
        \"f\": null
      }
    ]
  },
  \"g\": \"x\"
}";
    assert_eq!(to_string_pretty(&value), expected);
    assert_eq!(read(&to_string_pretty(&value)), value);
    assert_eq!(to_string_pretty(&Value::Null), "null");
    assert_eq!(to_string_pretty(&Value::Array(Vec::new())), "[]");
    assert_eq!(
        to_string_pretty(&Value::Array(vec![unsigned(1)])),
        "[\n  1\n]"
    );
}

#[test]
fn reads_through_from_str() {
    let value: Value = "[1,2]".parse().unwrap();
    assert_eq!(value, read("[1,2]"));
    assert!("[1,".parse::<Value>().is_err());
}

// Printing and reading undo each other.

const SAMPLES: [&str; 12] = [
    "null",
    "[]",
    "{}",
    r#"{"":""}"#,
    r#"[0,-1,1.5,-0.0,1e300,18446744073709551615,-9223372036854775808]"#,
    r#"["\"\\\/\b\f\n\r\t\u0000\u001f\u007f","é中😀"]"#,
    r#"{"a":{"b":{"c":{"d":[[[[]]]]}}}}"#,
    r#"{"Image":{"Width":800,"Height":600,"Title":"View from 15th Floor","Thumbnail":{"Url":"http://www.example.com/image/481989943","Height":125,"Width":100},"Animated":false,"IDs":[116,943,234,38793]}}"#,
    r#"[{"precision":"zip","Latitude":37.7668,"Longitude":-122.3959,"Address":"","City":"SAN FRANCISCO","State":"CA","Zip":"94107","Country":"US"},{"precision":"zip","Latitude":37.371991,"Longitude":-122.02602,"Address":"","City":"SUNNYVALE","State":"CA","Zip":"94085","Country":"US"}]"#,
    r#""Hello world!""#,
    "42",
    "true",
];

#[test]
fn printing_then_reading_gives_the_value_back() {
    for sample in SAMPLES {
        let value = read(sample);
        assert_eq!(read(&to_string(&value)), value, "{}", sample);
        assert_eq!(read(&to_string_pretty(&value)), value, "{}", sample);
        // Printing is a fixed point after one round.
        assert_eq!(to_string(&read(&to_string(&value))), to_string(&value));
    }
}

/// A value that is built at random, with the deepest level holding no container.
fn random_value(rng: &mut Xoshiro256PlusPlus, depth: usize) -> Value {
    let kinds = if depth == 0 { 5 } else { 7 };
    match rng.below(kinds) {
        0 => Value::Null,
        1 => Value::Bool(rng.next_bool()),
        2 => {
            // Small and huge whole numbers, of both signs.
            let bits = rng.next_u64() >> rng.below(64);
            if rng.next_bool() {
                Value::from(bits)
            } else {
                Value::from(bits as i64)
            }
        }
        3 => loop {
            // Any bits at all, so every exponent turns up. Those that aren't finite have no JSON.
            let value = f64::from_bits(rng.next_u64());
            if value.is_finite() {
                break float(value);
            }
        },
        4 => Value::String(random_text(rng)),
        5 => {
            let mut items = Vec::new();
            for _ in 0..rng.below(4) {
                items.push(random_value(rng, depth - 1));
            }
            Value::Array(items)
        }
        _ => {
            let mut members = Vec::new();
            for _ in 0..rng.below(4) {
                members.push((random_text(rng), random_value(rng, depth - 1)));
            }
            Value::Object(members)
        }
    }
}

fn random_text(rng: &mut Xoshiro256PlusPlus) -> String {
    let palette = [
        'a',
        'Z',
        '0',
        ' ',
        '"',
        '\\',
        '/',
        '\n',
        '\t',
        '\u{0}',
        '\u{1f}',
        '\u{7f}',
        'é',
        '中',
        '😀',
        '\u{2028}',
        '\u{fffd}',
        '\u{10ffff}',
    ];
    let mut text = String::new();
    for _ in 0..rng.below(8) {
        text.push(*rng.choose(&palette).unwrap());
    }
    text
}

/// Floats are compared by their bits, so that a lost sign of zero would show.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => {
            left == right
                && left.is_float() == right.is_float()
                && left.as_f64().to_bits() == right.as_f64().to_bits()
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(left, right)| same(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(left, right)| left.0 == right.0 && same(&left.1, &right.1))
        }
        _ => left == right,
    }
}

#[test]
fn printing_then_reading_gives_any_value_back() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(8259);
    for _ in 0..3_000 {
        let value = random_value(&mut rng, 4);
        let compact = to_string(&value);
        let back = match parse(&compact) {
            Ok(back) => back,
            Err(error) => panic!("{} doesn't read back: {}", compact, error),
        };
        assert!(same(&back, &value), "{}", compact);
        assert!(
            same(&read(&to_string_pretty(&value)), &value),
            "{}",
            compact
        );
    }
}

#[test]
fn never_panics_on_text_that_is_cut_or_changed() {
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(6901);
    let noise = [
        '"', '\\', '{', '}', '[', ']', ',', ':', 'u', 'e', '-', '.', '0', '9', ' ', '\n', 'é', 't',
        'n',
    ];
    for _ in 0..2_000 {
        let original: Vec<char> = to_string(&random_value(&mut rng, 3)).chars().collect();
        let mut changed = String::new();
        let keep = rng.below(original.len() as u64 + 1) as usize;
        for at in 0..keep {
            if rng.chance(0.05) {
                changed.push(*rng.choose(&noise).unwrap());
            } else {
                changed.push(original[at]);
            }
        }
        // Whatever it says, the answer is a value or an error at a place inside the text.
        match parse(&changed) {
            Ok(value) => assert!(same(&read(&to_string(&value)), &value)),
            Err(error) => assert!(error.at <= changed.len()),
        }
    }
}

// What breaking the code by hand showed to be unguarded (tools/mutate.py).

#[test]
fn reads_the_first_and_the_last_surrogate_pair() {
    assert_eq!(read(r#""\ud800\udc00""#), text("\u{10000}"));
    assert_eq!(read(r#""\udbff\udfff""#), text("\u{10ffff}"));
    assert_eq!(read(r#""\uD800\uDFFF""#), text("\u{103ff}"));
    assert_eq!(read(r#""\uDBFF\uDC00""#), text("\u{10fc00}"));
    // Just outside the surrogates, on each side.
    assert_eq!(read(r#""\ud7ff\ue000""#), text("\u{d7ff}\u{e000}"));
    // The first and the last of the second halves, alone and after something that isn't a first.
    refuse(r#""\udc00""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\udfff""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud7ff\udc00""#, ErrorKind::LoneSurrogate, 7);
    // A first half before each neighbor of the second halves.
    refuse(r#""\ud800\udbff""#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud800\ue000""#, ErrorKind::LoneSurrogate, 1);
}

#[test]
fn reads_every_hex_digit_in_both_cases() {
    assert_eq!(
        read(r#""\u0019\u00af\u00AF\uabcd\uABCD\u09fa\u09FA""#),
        text("\u{19}\u{af}\u{af}\u{abcd}\u{abcd}\u{9fa}\u{9fa}")
    );
    // The characters on each side of the three runs of digits.
    for outsider in ["/", ":", "@", "G", "`", "g"] {
        let escape = format!("\"\\u000{}\"", outsider);
        // The error is at the digit that isn't one.
        refuse(&escape, ErrorKind::InvalidEscape, 6);
    }
}

#[test]
fn a_text_that_stops_inside_a_pair_is_refused_and_not_read_past() {
    refuse(r#""\ud83d"#, ErrorKind::LoneSurrogate, 1);
    refuse("\"\\ud83d\\", ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud83d\u"#, ErrorKind::UnexpectedEnd, 9);
    refuse(r#""\ud83d\ude0"#, ErrorKind::UnexpectedEnd, 12);
    refuse(r#""\ud83d\ude00"#, ErrorKind::UnexpectedEnd, 13);
    refuse(r#""\ud83dx"#, ErrorKind::LoneSurrogate, 1);
    refuse(r#""\ud83d\n"#, ErrorKind::LoneSurrogate, 1);
}

#[test]
fn every_start_of_a_text_is_read_or_refused() {
    // Each of these is cut after each of its characters. Whatever is left has to get an answer.
    let wholes = [
        r#"{"a\ud83d\ude00\u00e9\n": [true, false, null, -1.5e+10, "\\\"/"], "é😀": {}}"#,
        r#"[[], {}, "", 0, -0, 1E-2, 123456789012345678901234567890, "\uD83D\uDE00"]"#,
        "  {\n\t\"key\" : [ 1 , 2 ] ,\r\n \"other\" : \"\\b\\f\\r\\t\" }  ",
    ];
    for whole in wholes {
        assert!(parse(whole).is_ok(), "{:?}", whole);
        let mut end = 0;
        while end < whole.len() {
            if whole.is_char_boundary(end) {
                let start = &whole[..end];
                if let Err(error) = parse(start) {
                    assert!(
                        error.at <= start.len(),
                        "{:?} has an error at {}",
                        start,
                        error.at
                    );
                    error.line_column(start);
                }
            }
            end += 1;
        }
    }
}

#[test]
fn an_error_finds_its_line_in_a_text_that_is_too_short_for_it() {
    let error = parse("[1,\n 2,\n x]").unwrap_err();
    assert_eq!(error.at, 9);
    // The text that was read, and then two that it wasn't read from.
    assert_eq!(error.line_column("[1,\n 2,\n x]"), (3, 2));
    assert_eq!(error.line_column("ab"), (1, 3));
    assert_eq!(error.line_column(""), (1, 1));
}

#[test]
fn a_negative_whole_number_isn_t_a_float() {
    assert!(!Number::from_i64(-5).is_float());
    assert!(!Number::from_i64(i64::MIN).is_float());
    assert!(!Number::from_i64(5).is_float());
    assert!(!Number::from_u64(u64::MAX).is_float());
    assert!(Number::from_f64(-5.0).unwrap().is_float());
    assert!(!read("-5").as_number().unwrap().is_float());
    assert!(read("-5.0").as_number().unwrap().is_float());
}

#[test]
fn the_depth_limit_is_128() {
    assert_eq!(DEFAULT_MAX_DEPTH, 128);
}

#[test]
fn escapes_a_control_character_with_lowercase_hex() {
    assert_eq!(
        to_string(&text("\u{1}\u{9}\u{a}\u{b}\u{c}\u{d}\u{e}\u{f}")),
        r#""\u0001\t\n\u000b\f\r\u000e\u000f""#
    );
    assert_eq!(
        to_string(&text("\u{10}\u{19}\u{1a}\u{1b}\u{1f}")),
        r#""\u0010\u0019\u001a\u001b\u001f""#
    );
    assert_eq!(to_string(&text("\u{0}\u{8}")), r#""\u0000\b""#);
}

#[test]
fn switches_to_an_exponent_at_a_millionth() {
    assert_eq!(to_string(&float(1e-6)), "0.000001");
    assert_eq!(to_string(&float(-1e-6)), "-0.000001");
    assert_eq!(to_string(&float(0.0000015)), "0.0000015");
    assert_eq!(to_string(&float(9.99e-7)), "9.99e-7");
    assert_eq!(to_string(&float(5e-7)), "5e-7");
    assert_eq!(to_string(&float(-5e-7)), "-5e-7");
    assert_eq!(to_string(&float(1e-7)), "1e-7");
}

#[test]
fn a_name_is_matched_at_every_byte() {
    let value = read(r#"{"ab": 1, "cb": 2, "ac": 3, "abc": 4, "": 5, "é": 6}"#);
    assert_eq!(value.get("ab"), Some(&unsigned(1)));
    assert_eq!(value.get("cb"), Some(&unsigned(2)));
    assert_eq!(value.get("ac"), Some(&unsigned(3)));
    assert_eq!(value.get("abc"), Some(&unsigned(4)));
    assert_eq!(value.get(""), Some(&unsigned(5)));
    assert_eq!(value.get("é"), Some(&unsigned(6)));
    for missing in ["xb", "ax", "abx", "xbc", "axc", "a", "b", "abcd", "e", "è"] {
        assert_eq!(value.get(missing), None, "{:?}", missing);
    }
    assert_eq!(value.pointer("/cb"), Some(&unsigned(2)));
    assert_eq!(value.pointer("/xb"), None);
}

#[test]
fn a_pointer_s_escapes_work_anywhere_in_a_name() {
    let value = read(
        r#"{"~": 1, "/": 2, "a~": 3, "a/": 4, "~a": 5, "/a": 6, "m~n": 7, "m/n": 8, "~1": 9}"#,
    );
    assert_eq!(value.pointer("/~0"), Some(&unsigned(1)));
    assert_eq!(value.pointer("/~1"), Some(&unsigned(2)));
    assert_eq!(value.pointer("/a~0"), Some(&unsigned(3)));
    assert_eq!(value.pointer("/a~1"), Some(&unsigned(4)));
    assert_eq!(value.pointer("/~0a"), Some(&unsigned(5)));
    assert_eq!(value.pointer("/~1a"), Some(&unsigned(6)));
    assert_eq!(value.pointer("/m~0n"), Some(&unsigned(7)));
    assert_eq!(value.pointer("/m~1n"), Some(&unsigned(8)));
    // `~01` is a tilde and then a 1, and not a slash.
    assert_eq!(value.pointer("/~01"), Some(&unsigned(9)));
    for broken in ["/~", "/a~", "/~2", "/a~x"] {
        assert_eq!(value.pointer(broken), None, "{:?}", broken);
    }
}

#[test]
fn a_pointer_counts_into_a_long_array() {
    let mut items = Vec::new();
    for index in 0..120u64 {
        items.push(unsigned(index));
    }
    let value = Value::Array(items);
    for index in [0u64, 1, 9, 10, 11, 19, 20, 90, 99, 100, 101, 109, 110, 119] {
        let pointer = format!("/{}", index);
        assert_eq!(
            value.pointer(&pointer),
            Some(&unsigned(index)),
            "{}",
            pointer
        );
    }
    let outside = [
        "/120",
        "/1000",
        "/00",
        "/09",
        "/1a",
        "/a1",
        "/1/",
        "/-",
        "/18446744073709551615",
        "/18446744073709551616",
        "/99999999999999999999999999",
    ];
    for pointer in outside {
        assert_eq!(value.pointer(pointer), None, "{}", pointer);
    }
}

#[test]
fn a_name_is_checked_at_every_letter() {
    for name in ["true", "false", "null"] {
        for at in 0..name.len() {
            let mut misspelled = String::from(&name[..at]);
            misspelled.push('x');
            misspelled.push_str(&name[at + 1..]);
            refuse(&misspelled, ErrorKind::UnexpectedCharacter, at);
            // And inside something else, where the name isn't the whole text.
            refuse(
                &format!("[{}]", misspelled),
                ErrorKind::UnexpectedCharacter,
                at + 1,
            );
        }
    }
}
