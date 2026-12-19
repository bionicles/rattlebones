// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Why a text was refused.

use std::fmt;

/// What was wrong with the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The text ended inside a value, or had none.
    UnexpectedEnd,
    /// A character that can't start a value here, or isn't the `,`, `:`, `]` or `}` that was due.
    UnexpectedCharacter,
    /// Something other than white space came after the value.
    TrailingCharacters,
    /// A number broke the grammar, as `01`, `1.` and `-` do.
    InvalidNumber,
    /// A number is too large for a 64-bit float, such as `1e400`.
    NumberOutOfRange,
    /// A backslash was followed by a character that it can't escape, or `\u` by fewer than four
    /// hexadecimal digits.
    InvalidEscape,
    /// A `\u` escape gave half of a surrogate pair without the other half, which is no character.
    LoneSurrogate,
    /// A character below U+0020 was written in a text without an escape.
    ControlCharacter,
    /// Arrays and objects were nested more deeply than the limit.
    TooDeep,
}

/// A refusal, and the byte of the text where it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    /// The offset in bytes of what couldn't be read. It is the text's length if more was needed.
    pub at: usize,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, at: usize) -> Error {
        Error { kind, at }
    }

    /// The line and the column of the error in the text that was read, both counted from 1.
    /// A column counts characters, not bytes.
    pub fn line_column(&self, text: &str) -> (usize, usize) {
        let bytes = text.as_bytes();
        let (mut line, mut column) = (1, 1);
        let mut index = 0;
        while index < self.at && index < bytes.len() {
            if bytes[index] == b'\n' {
                line += 1;
                column = 1;
            } else if bytes[index] & 0xc0 != 0x80 {
                // Every byte of a character but its first has these top bits.
                column += 1;
            }
            index += 1;
        }
        (line, column)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ErrorKind::UnexpectedEnd => "the text ends too soon",
            ErrorKind::UnexpectedCharacter => "unexpected character",
            ErrorKind::TrailingCharacters => "characters after the value",
            ErrorKind::InvalidNumber => "a number breaks the grammar",
            ErrorKind::NumberOutOfRange => "a number is too large",
            ErrorKind::InvalidEscape => "an escape isn't one of JSON's",
            ErrorKind::LoneSurrogate => "half of a surrogate pair",
            ErrorKind::ControlCharacter => "a control character in a text",
            ErrorKind::TooDeep => "nested too deeply",
        };
        write!(f, "{} at byte {}", what, self.at)
    }
}

impl std::error::Error for Error {}
