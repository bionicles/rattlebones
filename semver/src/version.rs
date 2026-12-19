// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! A version: three numbers, then an optional pre-release and an optional build.

use crate::{Error, ErrorKind, order, scan};
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// A version of Semantic Versioning 2.0.0, such as `1.4.0-rc.1+build.5`.
///
/// `==` and [`Ord`] tell apart every two versions that are written differently, so that the order is
/// total. The specification's precedence, which ignores the build, is [`Version::cmp_precedence`].
/// The two agree wherever the precedence isn't equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Empty, or identifiers that [`scan::identifiers`] accepts with strict numbers.
    pre: String,
    /// Empty, or identifiers that it accepts without them.
    build: String,
}

impl Version {
    /// A release, with no pre-release and no build.
    pub fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
            pre: String::new(),
            build: String::new(),
        }
    }

    /// Reads a version. The whole text has to be one, with no space or `v` around it.
    pub fn parse(text: &str) -> Result<Version, Error> {
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return Err(Error::new(ErrorKind::Empty, 0));
        }

        let (major, after_major) = scan::number(bytes, 0)?;
        let (minor, after_minor) = scan::number(bytes, dot(bytes, after_major)?)?;
        let (patch, after_patch) = scan::number(bytes, dot(bytes, after_minor)?)?;

        let mut at = after_patch;
        let mut pre = String::new();
        if at < bytes.len() && bytes[at] == b'-' {
            let end = scan::identifiers(bytes, at + 1, true)?;
            pre.push_str(&text[at + 1..end]);
            at = end;
        }
        let mut build = String::new();
        if at < bytes.len() && bytes[at] == b'+' {
            let end = scan::identifiers(bytes, at + 1, false)?;
            build.push_str(&text[at + 1..end]);
            at = end;
        }
        if at != bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, at));
        }
        Ok(Version {
            major,
            minor,
            patch,
            pre,
            build,
        })
    }

    /// The pre-release without its hyphen, as `rc.1`, or the empty text for a release.
    pub fn pre(&self) -> &str {
        &self.pre
    }

    /// The build without its plus sign, or the empty text.
    pub fn build(&self) -> &str {
        &self.build
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    /// The specification's precedence: the three numbers, then the pre-release. The build is ignored.
    pub fn cmp_precedence(&self, other: &Version) -> Ordering {
        let by_numbers = numbers(self.major, other.major);
        if by_numbers != Ordering::Equal {
            return by_numbers;
        }
        let by_numbers = numbers(self.minor, other.minor);
        if by_numbers != Ordering::Equal {
            return by_numbers;
        }
        let by_numbers = numbers(self.patch, other.patch);
        if by_numbers != Ordering::Equal {
            return by_numbers;
        }
        order::prereleases(&self.pre, &other.pre)
    }

    /// The next major release, or `None` if that number is the largest there is.
    pub fn bump_major(&self) -> Option<Version> {
        if self.major == u64::MAX {
            return None;
        }
        Some(Version::new(self.major + 1, 0, 0))
    }

    /// The next minor release, with no pre-release or build.
    pub fn bump_minor(&self) -> Option<Version> {
        if self.minor == u64::MAX {
            return None;
        }
        Some(Version::new(self.major, self.minor + 1, 0))
    }

    /// The next patch release, with no pre-release or build.
    pub fn bump_patch(&self) -> Option<Version> {
        if self.patch == u64::MAX {
            return None;
        }
        Some(Version::new(self.major, self.minor, self.patch + 1))
    }
}

/// Reads the dot between two numbers.
fn dot(bytes: &[u8], at: usize) -> Result<usize, Error> {
    if at < bytes.len() && bytes[at] == b'.' {
        Ok(at + 1)
    } else {
        Err(Error::new(ErrorKind::ExpectedDot, at))
    }
}

pub(crate) fn numbers(left: u64, right: u64) -> Ordering {
    if left < right {
        Ordering::Less
    } else if left > right {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

impl Ord for Version {
    /// The precedence, and then the builds byte by byte, so that only equal versions compare equal.
    fn cmp(&self, other: &Version) -> Ordering {
        let by_precedence = self.cmp_precedence(other);
        if by_precedence != Ordering::Equal {
            return by_precedence;
        }
        order::bytes(self.build.as_bytes(), other.build.as_bytes())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Version) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre)?;
        }
        if !self.build.is_empty() {
            write!(f, "+{}", self.build)?;
        }
        Ok(())
    }
}

impl FromStr for Version {
    type Err = Error;

    fn from_str(text: &str) -> Result<Version, Error> {
        Version::parse(text)
    }
}
