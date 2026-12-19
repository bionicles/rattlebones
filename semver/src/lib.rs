// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! Semantic Versioning 2.0.0 (<https://semver.org>): versions, their precedence, and requirements such
//! as `^1.2.3` or `>=1.2, <2`, with the meaning that Cargo gives them.
//!
//! ```
//! use semver::{Version, VersionReq};
//!
//! let wanted = VersionReq::parse(">=1.2.3, <1.8").unwrap();
//! let found = Version::parse("1.4.0").unwrap();
//! assert!(wanted.matches(&found));
//! assert!(found < Version::parse("1.4.1-rc.1").unwrap());
//! ```
//!
//! The crate has no dependency but the standard library, does no IO and has no unsafe code. It is
//! written in Rattle's Rust dialect, with loops over bytes in place of iterators, so that contracts
//! can be added to it.

mod error;
mod order;
mod req;
mod scan;
mod version;

#[cfg(test)]
mod tests;

pub use error::{Error, ErrorKind};
pub use req::{Comparator, MAX_COMPARATORS, Op, VersionReq};
pub use version::Version;
