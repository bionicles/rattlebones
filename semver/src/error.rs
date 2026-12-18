// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Why a version or a requirement was refused.

use std::fmt;

/// What was wrong with the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The text was empty, or only spaces.
    Empty,
    /// A number was expected, as for the major, minor or patch version.
    ExpectedNumber,
    /// A number, or a numeric pre-release identifier, started with a needless zero.
    LeadingZero,
    /// A major, minor or patch version didn't fit in 64 bits.
    NumberTooLarge,
    /// A dot was expected between two parts of the version.
    ExpectedDot,
    /// A pre-release or a build had an identifier with no characters, as in `1.0.0-a..b`.
    EmptyIdentifier,
    /// A character that no version has at this place.
    UnexpectedCharacter,
    /// A requirement had `*` beside other comparators, or a number after a wildcard.
    MisplacedWildcard,
    /// A requirement had more than [`MAX_COMPARATORS`](crate::MAX_COMPARATORS) comparators.
    TooManyComparators,
}

/// A refusal, and the byte of the text where it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    /// The offset in bytes of the first character that couldn't be read.
    pub at: usize,
}

impl Error {
    pub fn new(kind: ErrorKind, at: usize) -> Error {
        Error { kind, at }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ErrorKind::Empty => "empty text",
            ErrorKind::ExpectedNumber => "expected a number",
            ErrorKind::LeadingZero => "a number has a leading zero",
            ErrorKind::NumberTooLarge => "a number doesn't fit in 64 bits",
            ErrorKind::ExpectedDot => "expected a dot",
            ErrorKind::EmptyIdentifier => "an identifier is empty",
            ErrorKind::UnexpectedCharacter => "unexpected character",
            ErrorKind::MisplacedWildcard => "a wildcard is out of place",
            ErrorKind::TooManyComparators => "too many comparators",
        };
        write!(f, "{} at byte {}", what, self.at)
    }
}

impl std::error::Error for Error {}
