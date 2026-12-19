// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! A number, kept as exactly as 64 bits allow.

use std::fmt;

/// A JSON number. A whole number from -2^63 to 2^64 - 1 is kept exactly, and anything else is the
/// nearest 64-bit float.
///
/// Each number has one form, so `==` is the same as comparing what was written, except that a float
/// isn't equal to the whole number of the same value: `1.0` is not `1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Number {
    pub(crate) kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    /// Any whole number from 0 up.
    Unsigned(u64),
    /// Always below zero.
    Negative(i64),
    /// Always finite.
    Float(f64),
}

impl Number {
    pub fn from_u64(value: u64) -> Number {
        Number {
            kind: Kind::Unsigned(value),
        }
    }

    pub fn from_i64(value: i64) -> Number {
        if value < 0 {
            Number {
                kind: Kind::Negative(value),
            }
        } else {
            Number {
                kind: Kind::Unsigned(value as u64),
            }
        }
    }

    /// A float, or `None` for an infinity or a NaN, which JSON can't write.
    pub fn from_f64(value: f64) -> Option<Number> {
        if value.is_finite() {
            Some(Number {
                kind: Kind::Float(value),
            })
        } else {
            None
        }
    }

    /// Whether it was written with a fraction or an exponent, or was too large to keep exactly.
    pub fn is_float(&self) -> bool {
        match self.kind {
            Kind::Float(_) => true,
            Kind::Unsigned(_) => false,
            Kind::Negative(_) => false,
        }
    }

    /// The number, if it is a whole number that isn't negative.
    pub fn as_u64(&self) -> Option<u64> {
        match self.kind {
            Kind::Unsigned(value) => Some(value),
            Kind::Negative(_) => None,
            Kind::Float(_) => None,
        }
    }

    /// The number, if it is a whole number from -2^63 to 2^63 - 1.
    pub fn as_i64(&self) -> Option<i64> {
        match self.kind {
            Kind::Unsigned(value) => {
                if value <= i64::MAX as u64 {
                    Some(value as i64)
                } else {
                    None
                }
            }
            Kind::Negative(value) => Some(value),
            Kind::Float(_) => None,
        }
    }

    /// The number as a float, rounded to the nearest one if it is a whole number above 2^53.
    pub fn as_f64(&self) -> f64 {
        match self.kind {
            Kind::Unsigned(value) => value as f64,
            Kind::Negative(value) => value as f64,
            Kind::Float(value) => value,
        }
    }
}

impl fmt::Display for Number {
    /// Writes it as JSON does: a float always has a point or an exponent.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = String::new();
        crate::print::push_number(&mut text, *self);
        write!(f, "{}", text)
    }
}
