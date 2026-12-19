// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! JSON, as RFC 8259 defines it: a strict reader, a tree of values, and two printers.
//!
//! ```
//! let value = json::parse(r#"{"name": "rattle", "stars": [1596, 2400]}"#).unwrap();
//! assert_eq!(value.get("name").and_then(json::Value::as_str), Some("rattle"));
//! assert_eq!(value.pointer("/stars/1").and_then(json::Value::as_u64), Some(2400));
//! assert_eq!(json::to_string(&value), r#"{"name":"rattle","stars":[1596,2400]}"#);
//! ```
//!
//! The reader accepts exactly the RFC's grammar and reports the byte where a text leaves it. Whole
//! numbers from -2^63 to 2^64 - 1 are kept exactly, objects keep their members in order, and nesting
//! is limited so that a hostile text can't overflow the stack. Printing a value and reading it back
//! gives the same value.
//!
//! The crate has no dependency but the standard library, does no IO and has no unsafe code. It is
//! written in Rattle's Rust dialect, with loops over bytes in place of iterators.

mod error;
mod number;
mod parse;
mod print;
mod value;

#[cfg(test)]
mod tests;

pub use error::{Error, ErrorKind};
pub use number::Number;
pub use parse::{DEFAULT_MAX_DEPTH, parse, parse_with_depth};
pub use print::{to_string, to_string_pretty};
pub use value::Value;
