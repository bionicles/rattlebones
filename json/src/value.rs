// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! A JSON value as a tree, and the ways to look inside one.

use crate::{Error, Number};
use std::fmt;
use std::str::FromStr;

/// Any JSON value.
///
/// An object keeps its members in the order that they were written, repeated names included, so
/// printing a value that was read gives back the same members. [`Value::get`] finds a name by a scan,
/// which suits the small objects of configuration and messages.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn is_null(&self) -> bool {
        match self {
            Value::Null => true,
            _ => false,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<Number> {
        match self {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// The number, if this is a whole number that isn't negative.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Number(number) => number.as_u64(),
            _ => None,
        }
    }

    /// The number, if this is a whole number that fits.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(number) => number.as_i64(),
            _ => None,
        }
    }

    /// The number as a float, if this is any number.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(number) => Some(number.as_f64()),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// The members of an object, in the order that they were written.
    pub fn as_object(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Object(members) => Some(members.as_slice()),
            _ => None,
        }
    }

    /// The member of an object with this name. If the name is repeated, this is the last one, as in
    /// JavaScript. It is `None` if there is none, or if this isn't an object.
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => member(members, name.as_bytes()),
            _ => None,
        }
    }

    /// The element of an array at this index, or `None` if there is none or this isn't an array.
    pub fn at(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => {
                if index < items.len() {
                    Some(&items[index])
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Follows a JSON Pointer (RFC 6901), such as `/users/0/name`. The empty pointer is this value.
    /// In a name, `~1` stands for `/` and `~0` for `~`. An array's index is written in decimal with
    /// no leading zero.
    pub fn pointer(&self, pointer: &str) -> Option<&Value> {
        let bytes = pointer.as_bytes();
        if bytes.is_empty() {
            return Some(self);
        }
        if bytes[0] != b'/' {
            return None;
        }

        let mut current = self;
        let mut start = 1;
        loop {
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'/' {
                end += 1;
            }
            current = match current {
                Value::Object(members) => {
                    member(members, unescaped(bytes, start, end)?.as_slice())?
                }
                Value::Array(items) => {
                    let index = array_index(bytes, start, end)?;
                    if index >= items.len() {
                        return None;
                    }
                    &items[index]
                }
                _ => return None,
            };
            if end == bytes.len() {
                return Some(current);
            }
            start = end + 1;
        }
    }
}

/// The last member with this name.
fn member<'a>(members: &'a [(String, Value)], name: &[u8]) -> Option<&'a Value> {
    let mut index = members.len();
    while index > 0 {
        index -= 1;
        if same_bytes(members[index].0.as_bytes(), name) {
            return Some(&members[index].1);
        }
    }
    None
}

fn same_bytes(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// A pointer's token with its two escapes undone, or `None` if a `~` isn't part of one.
fn unescaped(bytes: &[u8], start: usize, end: usize) -> Option<Vec<u8>> {
    let mut name = Vec::new();
    let mut at = start;
    while at < end {
        if bytes[at] != b'~' {
            name.push(bytes[at]);
            at += 1;
        } else if at + 1 < end && bytes[at + 1] == b'0' {
            name.push(b'~');
            at += 2;
        } else if at + 1 < end && bytes[at + 1] == b'1' {
            name.push(b'/');
            at += 2;
        } else {
            return None;
        }
    }
    Some(name)
}

/// A pointer's token as an index: `0`, or digits that don't start with a zero.
fn array_index(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
    if start == end {
        return None;
    }
    if bytes[start] == b'0' && end - start > 1 {
        return None;
    }
    let mut index: usize = 0;
    let mut at = start;
    while at < end {
        if bytes[at] < b'0' || bytes[at] > b'9' {
            return None;
        }
        let digit = (bytes[at] - b'0') as usize;
        if index > (usize::MAX - digit) / 10 {
            return None;
        }
        index = index * 10 + digit;
        at += 1;
    }
    Some(index)
}

impl fmt::Display for Value {
    /// Writes the value as [`to_string`](crate::to_string) does, with no white space.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", crate::to_string(self))
    }
}

impl FromStr for Value {
    type Err = Error;

    fn from_str(text: &str) -> Result<Value, Error> {
        crate::parse(text)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Value {
        Value::Bool(value)
    }
}

impl From<u64> for Value {
    fn from(value: u64) -> Value {
        Value::Number(Number::from_u64(value))
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Value {
        Value::Number(Number::from_i64(value))
    }
}

impl From<f64> for Value {
    /// A float, or `null` for an infinity or a NaN, as JavaScript prints them.
    fn from(value: f64) -> Value {
        match Number::from_f64(value) {
            Some(number) => Value::Number(number),
            None => Value::Null,
        }
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Value {
        Value::String(String::from(value))
    }
}

impl From<String> for Value {
    fn from(value: String) -> Value {
        Value::String(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(value: Vec<Value>) -> Value {
        Value::Array(value)
    }
}
