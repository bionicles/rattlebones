// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Reading the pieces that versions and requirements share. Each function takes the text's bytes and
//! an offset, and returns the offset after what it read.

use crate::{Error, ErrorKind};

pub(crate) fn is_digit(byte: u8) -> bool {
    byte >= b'0' && byte <= b'9'
}

/// The characters of an identifier: ASCII letters, digits and the hyphen.
pub(crate) fn is_identifier_byte(byte: u8) -> bool {
    is_digit(byte)
        || (byte >= b'a' && byte <= b'z')
        || (byte >= b'A' && byte <= b'Z')
        || byte == b'-'
}

pub(crate) fn is_wildcard(byte: u8) -> bool {
    byte == b'*' || byte == b'x' || byte == b'X'
}

pub(crate) fn skip_spaces(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len() && bytes[at] == b' ' {
        at += 1;
    }
    at
}

/// Reads a number with no needless zero before it.
pub(crate) fn number(bytes: &[u8], start: usize) -> Result<(u64, usize), Error> {
    if start >= bytes.len() || !is_digit(bytes[start]) {
        return Err(Error::new(ErrorKind::ExpectedNumber, start));
    }
    if bytes[start] == b'0' && start + 1 < bytes.len() && is_digit(bytes[start + 1]) {
        return Err(Error::new(ErrorKind::LeadingZero, start));
    }

    let mut value: u64 = 0;
    let mut end = start;
    while end < bytes.len() && is_digit(bytes[end]) {
        let digit = (bytes[end] - b'0') as u64;
        // value * 10 + digit fits exactly when this holds, so neither step below can overflow.
        if value > (u64::MAX - digit) / 10 {
            return Err(Error::new(ErrorKind::NumberTooLarge, start));
        }
        value = value * 10 + digit;
        end += 1;
    }
    Ok((value, end))
}

/// Reads identifiers with dots between them. With `strict_numbers`, one that is all digits can't
/// start with a needless zero, which is the rule for a pre-release and not for a build.
pub(crate) fn identifiers(
    bytes: &[u8],
    start: usize,
    strict_numbers: bool,
) -> Result<usize, Error> {
    let mut from = start;
    loop {
        let mut end = from;
        let mut all_digits = true;
        while end < bytes.len() && is_identifier_byte(bytes[end]) {
            if !is_digit(bytes[end]) {
                all_digits = false;
            }
            end += 1;
        }

        if end == from {
            let kind = if end == bytes.len() || ends_an_identifier(bytes[end]) {
                ErrorKind::EmptyIdentifier
            } else {
                ErrorKind::UnexpectedCharacter
            };
            return Err(Error::new(kind, from));
        }
        if strict_numbers && all_digits && end - from > 1 && bytes[from] == b'0' {
            return Err(Error::new(ErrorKind::LeadingZero, from));
        }

        if end < bytes.len() && bytes[end] == b'.' {
            from = end + 1;
        } else {
            return Ok(end);
        }
    }
}

/// What may come right after an identifier, in a version or in a requirement.
fn ends_an_identifier(byte: u8) -> bool {
    byte == b'.' || byte == b'+' || byte == b',' || byte == b' '
}
