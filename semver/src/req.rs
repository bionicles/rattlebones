// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Requirements on a version, such as `>=1.2.3, <2`, with the meaning that Cargo gives them.

use crate::version::numbers;
use crate::{Error, ErrorKind, Version, order, scan};
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// The most comparators that one requirement can have.
pub const MAX_COMPARATORS: usize = 32;

/// How a comparator's version limits the versions that match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `=1.2.3` is that version, `=1.2` any patch of it, and `=1` any minor.
    Exact,
    /// `>1.2.3`. With parts left out, `>1.2` is `>=1.3.0` and `>1` is `>=2.0.0`.
    Greater,
    /// `>=1.2.3`, with zero for the parts that are left out.
    GreaterEq,
    /// `<1.2.3`, with zero for the parts that are left out.
    Less,
    /// `<=1.2.3`. With parts left out, `<=1.2` is `<1.3.0` and `<=1` is `<2.0.0`.
    LessEq,
    /// `~1.2.3` is `>=1.2.3, <1.3.0`. `~1.2` is `=1.2`, and `~1` is `=1`.
    Tilde,
    /// `^1.2.3` allows what doesn't change the leftmost number that isn't zero: `>=1.2.3, <2.0.0`,
    /// but `^0.2.3` is `>=0.2.3, <0.3.0` and `^0.0.3` is `=0.0.3`. A version with no operator is this.
    Caret,
    /// `1.2.*` is `=1.2`, and `1.*` is `=1`.
    Wildcard,
}

/// One operator and the version that it is about, which may leave out its minor or its patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparator {
    pub op: Op,
    pub major: u64,
    pub minor: Option<u64>,
    /// `None` if the minor is.
    pub patch: Option<u64>,
    /// Empty unless there is a patch.
    pre: String,
}

/// Comparators that all have to hold. With none, as for `*`, every release matches.
///
/// A pre-release such as `1.3.0-rc.1` matches only if some comparator names a pre-release of the same
/// major, minor and patch. So `>=1.2.0` never selects one, and `>=1.3.0-rc.0` selects those of 1.3.0 alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionReq {
    comparators: Vec<Comparator>,
}

impl Comparator {
    /// Reads one comparator, which may have spaces around it and after its operator.
    pub fn parse(text: &str) -> Result<Comparator, Error> {
        let bytes = text.as_bytes();
        let start = scan::skip_spaces(bytes, 0);
        if start == bytes.len() {
            return Err(Error::new(ErrorKind::Empty, start));
        }
        let (comparator, end) = comparator(text, start)?;
        if end != bytes.len() {
            return Err(Error::new(ErrorKind::UnexpectedCharacter, end));
        }
        Ok(comparator)
    }

    /// The pre-release that it names, or the empty text.
    pub fn pre(&self) -> &str {
        &self.pre
    }

    /// Whether the version is within this comparator's limits. This doesn't apply the rule that keeps
    /// pre-releases out, which is about a whole requirement: see [`VersionReq::matches`].
    pub fn matches(&self, version: &Version) -> bool {
        match self.op {
            Op::Exact => self.is_exactly(version),
            Op::Wildcard => self.is_exactly(version),
            Op::Greater => self.is_below(version),
            Op::GreaterEq => self.is_exactly(version) || self.is_below(version),
            Op::Less => self.is_above(version),
            Op::LessEq => self.is_exactly(version) || self.is_above(version),
            Op::Tilde => self.allows_by_tilde(version),
            Op::Caret => self.allows_by_caret(version),
        }
    }

    /// The version has each part that is written here.
    fn is_exactly(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        if let Some(minor) = self.minor {
            if version.minor != minor {
                return false;
            }
        }
        if let Some(patch) = self.patch {
            if version.patch != patch {
                return false;
            }
        }
        version.pre() == self.pre.as_str()
    }

    /// The version is greater in the first written part where the two differ.
    fn is_below(&self, version: &Version) -> bool {
        self.differs_by(version) == Ordering::Greater
    }

    /// The version is less in the first written part where the two differ.
    fn is_above(&self, version: &Version) -> bool {
        self.differs_by(version) == Ordering::Less
    }

    /// The version against this comparator, over the parts that are written here. They are equal if
    /// those all agree, even if the version has more.
    fn differs_by(&self, version: &Version) -> Ordering {
        if version.major != self.major {
            return numbers(version.major, self.major);
        }
        let minor = match self.minor {
            Some(minor) => minor,
            None => return Ordering::Equal,
        };
        if version.minor != minor {
            return numbers(version.minor, minor);
        }
        let patch = match self.patch {
            Some(patch) => patch,
            None => return Ordering::Equal,
        };
        if version.patch != patch {
            return numbers(version.patch, patch);
        }
        order::prereleases(version.pre(), &self.pre)
    }

    fn allows_by_tilde(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        if let Some(minor) = self.minor {
            if version.minor != minor {
                return false;
            }
        }
        if let Some(patch) = self.patch {
            if version.patch != patch {
                return version.patch > patch;
            }
        }
        order::prereleases(version.pre(), &self.pre) != Ordering::Less
    }

    fn allows_by_caret(&self, version: &Version) -> bool {
        if version.major != self.major {
            return false;
        }
        let minor = match self.minor {
            Some(minor) => minor,
            None => return true,
        };
        let patch = match self.patch {
            Some(patch) => patch,
            None => {
                return if self.major > 0 {
                    version.minor >= minor
                } else {
                    version.minor == minor
                };
            }
        };

        if self.major > 0 {
            if version.minor != minor {
                return version.minor > minor;
            }
            if version.patch != patch {
                return version.patch > patch;
            }
        } else if minor > 0 {
            if version.minor != minor {
                return false;
            }
            if version.patch != patch {
                return version.patch > patch;
            }
        } else if version.minor != minor || version.patch != patch {
            return false;
        }
        order::prereleases(version.pre(), &self.pre) != Ordering::Less
    }

    /// Whether it names a pre-release of the version's own major, minor and patch.
    fn admits_prerelease_of(&self, version: &Version) -> bool {
        self.major == version.major
            && self.minor == Some(version.minor)
            && self.patch == Some(version.patch)
            && !self.pre.is_empty()
    }
}

impl VersionReq {
    /// The requirement `*`, which every release meets.
    pub fn any() -> VersionReq {
        VersionReq {
            comparators: Vec::new(),
        }
    }

    /// Reads comparators with commas between them, or a lone `*`.
    pub fn parse(text: &str) -> Result<VersionReq, Error> {
        let bytes = text.as_bytes();
        let start = scan::skip_spaces(bytes, 0);
        if start == bytes.len() {
            return Err(Error::new(ErrorKind::Empty, start));
        }
        if scan::is_wildcard(bytes[start]) {
            if scan::skip_spaces(bytes, start + 1) == bytes.len() {
                return Ok(VersionReq::any());
            }
            return Err(Error::new(ErrorKind::MisplacedWildcard, start));
        }

        let mut comparators = Vec::new();
        let mut at = start;
        loop {
            if comparators.len() == MAX_COMPARATORS {
                return Err(Error::new(ErrorKind::TooManyComparators, at));
            }
            let (next, end) = comparator(text, at)?;
            comparators.push(next);

            if end == bytes.len() {
                return Ok(VersionReq { comparators });
            }
            if bytes[end] != b',' {
                return Err(Error::new(ErrorKind::UnexpectedCharacter, end));
            }
            at = scan::skip_spaces(bytes, end + 1);
        }
    }

    /// The comparators, in the order that they were written. `*` has none.
    pub fn comparators(&self) -> &[Comparator] {
        &self.comparators
    }

    /// Whether the version meets every comparator and, if it is a pre-release, one of them asks for
    /// pre-releases of its own major, minor and patch.
    pub fn matches(&self, version: &Version) -> bool {
        let mut index = 0;
        while index < self.comparators.len() {
            if !self.comparators[index].matches(version) {
                return false;
            }
            index += 1;
        }
        if !version.is_prerelease() {
            return true;
        }

        let mut index = 0;
        while index < self.comparators.len() {
            if self.comparators[index].admits_prerelease_of(version) {
                return true;
            }
            index += 1;
        }
        false
    }
}

/// Reads a comparator at `start`, where there is no space, and the spaces after it.
fn comparator(text: &str, start: usize) -> Result<(Comparator, usize), Error> {
    let bytes = text.as_bytes();
    let (written_op, after_op) = operator(bytes, start);
    let mut op = match written_op {
        Some(op) => op,
        None => Op::Caret,
    };

    let mut at = scan::skip_spaces(bytes, after_op);
    if at < bytes.len() && scan::is_wildcard(bytes[at]) {
        return Err(Error::new(ErrorKind::MisplacedWildcard, at));
    }
    let (major, after_major) = scan::number(bytes, at)?;
    at = after_major;

    let mut minor = None;
    let mut minor_is_wildcard = false;
    if at < bytes.len() && bytes[at] == b'.' {
        if at + 1 < bytes.len() && scan::is_wildcard(bytes[at + 1]) {
            minor_is_wildcard = true;
            at += 2;
        } else {
            let (number, end) = scan::number(bytes, at + 1)?;
            minor = Some(number);
            at = end;
        }
    }

    let mut patch = None;
    let mut patch_is_wildcard = false;
    if (minor.is_some() || minor_is_wildcard) && at < bytes.len() && bytes[at] == b'.' {
        if at + 1 < bytes.len() && scan::is_wildcard(bytes[at + 1]) {
            patch_is_wildcard = true;
            at += 2;
        } else if minor_is_wildcard {
            return Err(Error::new(ErrorKind::MisplacedWildcard, at + 1));
        } else {
            let (number, end) = scan::number(bytes, at + 1)?;
            patch = Some(number);
            at = end;
        }
    }
    if written_op.is_none() && (minor_is_wildcard || patch_is_wildcard) {
        op = Op::Wildcard;
    }

    let mut pre = String::new();
    if patch.is_some() {
        if at < bytes.len() && bytes[at] == b'-' {
            let end = scan::identifiers(bytes, at + 1, true)?;
            pre.push_str(&text[at + 1..end]);
            at = end;
        }
        // A build is read and dropped, since no version is told apart by it here.
        if at < bytes.len() && bytes[at] == b'+' {
            at = scan::identifiers(bytes, at + 1, false)?;
        }
    }

    Ok((
        Comparator {
            op,
            major,
            minor,
            patch,
            pre,
        },
        scan::skip_spaces(bytes, at),
    ))
}

/// Reads an operator, if one is written at `start`.
fn operator(bytes: &[u8], start: usize) -> (Option<Op>, usize) {
    if start >= bytes.len() {
        return (None, start);
    }
    let has_equals = start + 1 < bytes.len() && bytes[start + 1] == b'=';
    match bytes[start] {
        b'=' => (Some(Op::Exact), start + 1),
        b'~' => (Some(Op::Tilde), start + 1),
        b'^' => (Some(Op::Caret), start + 1),
        b'>' => {
            if has_equals {
                (Some(Op::GreaterEq), start + 2)
            } else {
                (Some(Op::Greater), start + 1)
            }
        }
        b'<' => {
            if has_equals {
                (Some(Op::LessEq), start + 2)
            } else {
                (Some(Op::Less), start + 1)
            }
        }
        _ => (None, start),
    }
}

impl fmt::Display for Comparator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = match self.op {
            Op::Exact => "=",
            Op::Greater => ">",
            Op::GreaterEq => ">=",
            Op::Less => "<",
            Op::LessEq => "<=",
            Op::Tilde => "~",
            Op::Caret => "^",
            Op::Wildcard => "",
        };
        write!(f, "{}{}", op, self.major)?;
        if let Some(minor) = self.minor {
            write!(f, ".{}", minor)?;
            if let Some(patch) = self.patch {
                write!(f, ".{}", patch)?;
                if !self.pre.is_empty() {
                    write!(f, "-{}", self.pre)?;
                }
                return Ok(());
            }
        }
        if self.op == Op::Wildcard {
            write!(f, ".*")?;
        }
        Ok(())
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.comparators.is_empty() {
            return write!(f, "*");
        }
        let mut index = 0;
        while index < self.comparators.len() {
            if index > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", self.comparators[index])?;
            index += 1;
        }
        Ok(())
    }
}

impl FromStr for Comparator {
    type Err = Error;

    fn from_str(text: &str) -> Result<Comparator, Error> {
        Comparator::parse(text)
    }
}

impl FromStr for VersionReq {
    type Err = Error;

    fn from_str(text: &str) -> Result<VersionReq, Error> {
        VersionReq::parse(text)
    }
}
