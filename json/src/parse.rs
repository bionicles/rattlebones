// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Reading RFC 8259, and nothing more: no comments, no trailing commas, no NaN.
//!
//! Each function takes the text and the offset where its part starts, and returns what it read with
//! the offset after it.

use crate::{Error, ErrorKind, Number, Value};

/// How deeply arrays and objects may nest by default. Reading uses the stack for each level, so a
/// limit keeps a text of nothing but `[` from overflowing it.
pub const DEFAULT_MAX_DEPTH: usize = 128;

/// Reads one value, which has to be the whole text but for white space around it.
pub fn parse(text: &str) -> Result<Value, Error> {
    parse_with_depth(text, DEFAULT_MAX_DEPTH)
}

/// Reads one value whose arrays and objects nest to at most `max_depth` levels. At 0, only a value
/// that is neither is accepted.
pub fn parse_with_depth(text: &str, max_depth: usize) -> Result<Value, Error> {
    let bytes = text.as_bytes();
    let (read, end) = value(text, skip_white_space(bytes, 0), max_depth)?;
    let end = skip_white_space(bytes, end);
    if end != bytes.len() {
        return Err(Error::new(ErrorKind::TrailingCharacters, end));
    }
    Ok(read)
}

fn skip_white_space(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len()
        && (bytes[at] == b' ' || bytes[at] == b'\n' || bytes[at] == b'\r' || bytes[at] == b'\t')
    {
        at += 1;
    }
    at
}

fn is_digit(byte: u8) -> bool {
    byte >= b'0' && byte <= b'9'
}

/// Reads the value that starts at `at`, where there is no white space.
fn value(text: &str, at: usize, depth_left: usize) -> Result<(Value, usize), Error> {
    let bytes = text.as_bytes();
    if at >= bytes.len() {
        return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
    }
    let first = bytes[at];
    if first == b'"' {
        let (read, end) = string(text, at)?;
        Ok((Value::String(read), end))
    } else if first == b'{' {
        object(text, at, depth_left)
    } else if first == b'[' {
        array(text, at, depth_left)
    } else if first == b'-' || is_digit(first) {
        number(text, at)
    } else if first == b't' {
        Ok((Value::Bool(true), name(bytes, at, b"true")?))
    } else if first == b'f' {
        Ok((Value::Bool(false), name(bytes, at, b"false")?))
    } else if first == b'n' {
        Ok((Value::Null, name(bytes, at, b"null")?))
    } else {
        Err(Error::new(ErrorKind::UnexpectedCharacter, at))
    }
}

/// Reads the rest of `true`, `false` or `null`, letter by letter. Its first letter is what led
/// here, so that one is known.
fn name(bytes: &[u8], start: usize, expected: &[u8]) -> Result<usize, Error> {
    let mut index = 1;
    while index < expected.len() {
        let at = start + index;
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        if bytes[at] != expected[index] {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }
        index += 1;
    }
    Ok(start + expected.len())
}

fn array(text: &str, start: usize, depth_left: usize) -> Result<(Value, usize), Error> {
    if depth_left == 0 {
        return Err(Error::new(ErrorKind::TooDeep, start));
    }
    let bytes = text.as_bytes();
    let mut items = Vec::new();
    let mut at = skip_white_space(bytes, start + 1);
    if at < bytes.len() && bytes[at] == b']' {
        return Ok((Value::Array(items), at + 1));
    }

    loop {
        let (item, end) = value(text, at, depth_left - 1)?;
        items.push(item);

        at = skip_white_space(bytes, end);
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        if bytes[at] == b']' {
            return Ok((Value::Array(items), at + 1));
        }
        if bytes[at] != b',' {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }
        at = skip_white_space(bytes, at + 1);
    }
}

fn object(text: &str, start: usize, depth_left: usize) -> Result<(Value, usize), Error> {
    if depth_left == 0 {
        return Err(Error::new(ErrorKind::TooDeep, start));
    }
    let bytes = text.as_bytes();
    let mut members = Vec::new();
    let mut at = skip_white_space(bytes, start + 1);
    if at < bytes.len() && bytes[at] == b'}' {
        return Ok((Value::Object(members), at + 1));
    }

    loop {
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        if bytes[at] != b'"' {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }
        let (member_name, after_name) = string(text, at)?;

        at = skip_white_space(bytes, after_name);
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        if bytes[at] != b':' {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }

        let (member, end) = value(text, skip_white_space(bytes, at + 1), depth_left - 1)?;
        members.push((member_name, member));

        at = skip_white_space(bytes, end);
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        if bytes[at] == b'}' {
            return Ok((Value::Object(members), at + 1));
        }
        if bytes[at] != b',' {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }
        at = skip_white_space(bytes, at + 1);
    }
}

/// Reads a number: an optional minus, digits with no needless zero, then an optional fraction and
/// an optional exponent.
fn number(text: &str, start: usize) -> Result<(Value, usize), Error> {
    let bytes = text.as_bytes();
    let negative = bytes[start] == b'-';
    let digits_start = if negative { start + 1 } else { start };

    let mut at = digits_start;
    if at >= bytes.len() || !is_digit(bytes[at]) {
        return Err(Error::new(ErrorKind::InvalidNumber, at));
    }
    if bytes[at] == b'0' {
        at += 1;
        if at < bytes.len() && is_digit(bytes[at]) {
            return Err(Error::new(ErrorKind::InvalidNumber, at));
        }
    } else {
        at = digits_end(bytes, at);
    }
    let digits_end_at = at;

    let mut is_whole = true;
    if at < bytes.len() && bytes[at] == b'.' {
        is_whole = false;
        at = digits(bytes, at + 1)?;
    }
    if at < bytes.len() && (bytes[at] == b'e' || bytes[at] == b'E') {
        is_whole = false;
        at += 1;
        if at < bytes.len() && (bytes[at] == b'+' || bytes[at] == b'-') {
            at += 1;
        }
        at = digits(bytes, at)?;
    }

    if is_whole {
        if let Some(size) = whole(bytes, digits_start, digits_end_at) {
            if !negative {
                return Ok((Value::Number(Number::from_u64(size)), at));
            }
            // -2^63 is the least that fits. A zero with a minus is a float, which has one.
            if size > 0 && size <= 1 << 63 {
                let value = 0u64.wrapping_sub(size) as i64;
                return Ok((Value::Number(Number::from_i64(value)), at));
            }
        }
    }

    // The grammar above is a part of what the float reader takes, so it doesn't refuse this.
    let value: f64 = match text[start..at].parse() {
        Ok(value) => value,
        Err(_) => return Err(Error::new(ErrorKind::InvalidNumber, start)),
    };
    match Number::from_f64(value) {
        Some(number) => Ok((Value::Number(number), at)),
        None => Err(Error::new(ErrorKind::NumberOutOfRange, start)),
    }
}

/// Reads one digit or more.
fn digits(bytes: &[u8], start: usize) -> Result<usize, Error> {
    if start >= bytes.len() || !is_digit(bytes[start]) {
        return Err(Error::new(ErrorKind::InvalidNumber, start));
    }
    Ok(digits_end(bytes, start))
}

fn digits_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len() && is_digit(bytes[at]) {
        at += 1;
    }
    at
}

/// The value of these digits, or `None` if it doesn't fit in 64 bits.
fn whole(bytes: &[u8], start: usize, end: usize) -> Option<u64> {
    let mut value: u64 = 0;
    let mut at = start;
    while at < end {
        let digit = (bytes[at] - b'0') as u64;
        // value * 10 + digit fits exactly when this holds.
        if value > (u64::MAX - digit) / 10 {
            return None;
        }
        value = value * 10 + digit;
        at += 1;
    }
    Some(value)
}

/// Reads a text from its opening quote to its closing one, and undoes its escapes.
fn string(text: &str, start: usize) -> Result<(String, usize), Error> {
    let bytes = text.as_bytes();
    let mut read = String::new();
    let mut at = start + 1;
    // What is copied as it is, from here to `at`. Both are always between two characters, since
    // each stops only at a quote or a backslash, which no longer character's bytes can be.
    let mut run = at;
    loop {
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        let byte = bytes[at];
        if byte == b'"' {
            read.push_str(&text[run..at]);
            return Ok((read, at + 1));
        }
        if byte == b'\\' {
            read.push_str(&text[run..at]);
            let (character, end) = escape(bytes, at)?;
            read.push(character);
            at = end;
            run = end;
        } else if byte < 0x20 {
            return Err(Error::new(ErrorKind::ControlCharacter, at));
        } else {
            at += 1;
        }
    }
}

/// Reads an escape from its backslash, and returns the character that it stands for.
fn escape(bytes: &[u8], start: usize) -> Result<(char, usize), Error> {
    let at = start + 1;
    if at >= bytes.len() {
        return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
    }
    let character = match bytes[at] {
        b'"' => '"',
        b'\\' => '\\',
        b'/' => '/',
        b'b' => '\u{8}',
        b'f' => '\u{c}',
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'u' => return unicode_escape(bytes, start),
        _ => return Err(Error::new(ErrorKind::InvalidEscape, at)),
    };
    Ok((character, at + 1))
}

/// Reads `\uXXXX`, or two of them that make a surrogate pair, from the first backslash.
fn unicode_escape(bytes: &[u8], start: usize) -> Result<(char, usize), Error> {
    let (first, after_first) = four_hex_digits(bytes, start + 2)?;
    let mut code = first;
    let mut end = after_first;

    if first >= 0xd800 && first <= 0xdbff {
        let has_second = end + 1 < bytes.len() && bytes[end] == b'\\' && bytes[end + 1] == b'u';
        if !has_second {
            return Err(Error::new(ErrorKind::LoneSurrogate, start));
        }
        let (second, after_second) = four_hex_digits(bytes, end + 2)?;
        if second < 0xdc00 || second > 0xdfff {
            return Err(Error::new(ErrorKind::LoneSurrogate, start));
        }
        code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
        end = after_second;
    }

    match char::from_u32(code) {
        Some(character) => Ok((character, end)),
        // The second half of a pair, with no first half before it, is all that isn't one.
        None => Err(Error::new(ErrorKind::LoneSurrogate, start)),
    }
}

fn four_hex_digits(bytes: &[u8], start: usize) -> Result<(u32, usize), Error> {
    let mut value: u32 = 0;
    let mut index = 0;
    while index < 4 {
        let at = start + index;
        if at >= bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedEnd, bytes.len()));
        }
        let byte = bytes[at];
        let digit = if is_digit(byte) {
            byte - b'0'
        } else if byte >= b'a' && byte <= b'f' {
            byte - b'a' + 10
        } else if byte >= b'A' && byte <= b'F' {
            byte - b'A' + 10
        } else {
            return Err(Error::new(ErrorKind::InvalidEscape, at));
        };
        value = value * 16 + digit as u32;
        index += 1;
    }
    Ok((value, start + 4))
}
