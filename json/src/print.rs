// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Writing a value as text that [`parse`](crate::parse) reads back as the same value.

use crate::Value;
use crate::number::{Kind, Number};

/// The value with no white space, as `{"a":[1,2]}`.
pub fn to_string(value: &Value) -> String {
    let mut out = String::new();
    push_value(&mut out, value, false, 0);
    out
}

/// The value with a line for each element and member, indented by two spaces for each level.
/// An empty array or object stays on one line.
pub fn to_string_pretty(value: &Value) -> String {
    let mut out = String::new();
    push_value(&mut out, value, true, 0);
    out
}

fn push_value(out: &mut String, value: &Value, indented: bool, level: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(number) => push_number(out, *number),
        Value::String(text) => push_text(out, text),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            let mut index = 0;
            while index < items.len() {
                if index > 0 {
                    out.push(',');
                }
                if indented {
                    push_line(out, level + 1);
                }
                push_value(out, &items[index], indented, level + 1);
                index += 1;
            }
            if indented {
                push_line(out, level);
            }
            out.push(']');
        }
        Value::Object(members) => {
            if members.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            let mut index = 0;
            while index < members.len() {
                if index > 0 {
                    out.push(',');
                }
                if indented {
                    push_line(out, level + 1);
                }
                push_text(out, &members[index].0);
                out.push(':');
                if indented {
                    out.push(' ');
                }
                push_value(out, &members[index].1, indented, level + 1);
                index += 1;
            }
            if indented {
                push_line(out, level);
            }
            out.push('}');
        }
    }
}

/// Starts a line at this level.
fn push_line(out: &mut String, level: usize) {
    out.push('\n');
    let mut index = 0;
    while index < level {
        out.push_str("  ");
        index += 1;
    }
}

/// Writes a text in quotes. Only a quote, a backslash and the characters below U+0020 are escaped,
/// since those are all that the grammar forbids.
fn push_text(out: &mut String, text: &str) {
    let bytes = text.as_bytes();
    out.push('"');
    // What is copied as it is. It ends only before an ASCII character, so between two characters.
    let mut run = 0;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'"' || byte == b'\\' || byte < 0x20 {
            out.push_str(&text[run..at]);
            if byte == b'"' {
                out.push_str("\\\"");
            } else if byte == b'\\' {
                out.push_str("\\\\");
            } else if byte == 0x08 {
                out.push_str("\\b");
            } else if byte == 0x0c {
                out.push_str("\\f");
            } else if byte == b'\n' {
                out.push_str("\\n");
            } else if byte == b'\r' {
                out.push_str("\\r");
            } else if byte == b'\t' {
                out.push_str("\\t");
            } else {
                out.push_str("\\u00");
                out.push(hex_digit(byte >> 4));
                out.push(hex_digit(byte & 0xf));
            }
            run = at + 1;
        }
        at += 1;
    }
    out.push_str(&text[run..bytes.len()]);
    out.push('"');
}

fn hex_digit(value: u8) -> char {
    if value < 10 {
        (b'0' + value) as char
    } else {
        (b'a' + value - 10) as char
    }
}

pub(crate) fn push_number(out: &mut String, number: Number) {
    match number.kind {
        Kind::Unsigned(value) => push_unsigned(out, value),
        Kind::Negative(value) => {
            out.push('-');
            // The distance from zero, which fits without a sign even for the least i64.
            push_unsigned(out, 0u64.wrapping_sub(value as u64));
        }
        Kind::Float(value) => push_float(out, value),
    }
}

fn push_unsigned(out: &mut String, value: u64) {
    // 2^64 has 20 digits. They are found from the last to the first.
    let mut digits = [0u8; 20];
    let mut count = 0;
    let mut rest = value;
    loop {
        digits[count] = (rest % 10) as u8;
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    while count > 0 {
        count -= 1;
        out.push((b'0' + digits[count]) as char);
    }
}

/// Writes the shortest digits that read back as this float. It always has a point or an exponent,
/// so that it reads back as a float and not as a whole number.
fn push_float(out: &mut String, value: f64) {
    let size = value.abs();
    // The limits are JavaScript's, past which plain digits would be mostly zeros.
    let text = if size != 0.0 && (size >= 1e21 || size < 1e-6) {
        format!("{:e}", value)
    } else {
        format!("{}", value)
    };
    out.push_str(&text);

    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'.' || bytes[index] == b'e' || bytes[index] == b'E' {
            return;
        }
        index += 1;
    }
    out.push_str(".0");
}
