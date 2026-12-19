// Copyright 2026 The rattlebones authors
// SPDX-License-Identifier: Apache-2.0

//! The orders of section 11 of the specification, on text that was already checked.

use crate::scan::is_digit;
use std::cmp::Ordering;

/// Compares two texts byte by byte, with a prefix before what it is a prefix of.
pub(crate) fn bytes(left: &[u8], right: &[u8]) -> Ordering {
    let mut at = 0;
    while at < left.len() && at < right.len() {
        if left[at] < right[at] {
            return Ordering::Less;
        }
        if left[at] > right[at] {
            return Ordering::Greater;
        }
        at += 1;
    }
    lengths(left.len(), right.len())
}

fn lengths(left: usize, right: usize) -> Ordering {
    if left < right {
        Ordering::Less
    } else if left > right {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Compares two pre-releases. An empty one is a release, which comes after every pre-release.
pub(crate) fn prereleases(left: &str, right: &str) -> Ordering {
    if left.is_empty() && right.is_empty() {
        return Ordering::Equal;
    }
    if left.is_empty() {
        return Ordering::Greater;
    }
    if right.is_empty() {
        return Ordering::Less;
    }

    let (left, right) = (left.as_bytes(), right.as_bytes());
    let (mut left_from, mut right_from) = (0, 0);
    loop {
        let (left_end, right_end) = (
            identifier_end(left, left_from),
            identifier_end(right, right_from),
        );
        let order = identifiers(&left[left_from..left_end], &right[right_from..right_end]);
        if order != Ordering::Equal {
            return order;
        }

        // The identifiers so far are equal, so the one with more of them comes later.
        if left_end == left.len() || right_end == right.len() {
            return lengths(left.len() - left_end, right.len() - right_end);
        }
        left_from = left_end + 1;
        right_from = right_end + 1;
    }
}

fn identifier_end(text: &[u8], from: usize) -> usize {
    let mut end = from;
    while end < text.len() && text[end] != b'.' {
        end += 1;
    }
    end
}

/// Numbers come before words. Two numbers compare by value, and two words byte by byte.
fn identifiers(left: &[u8], right: &[u8]) -> Ordering {
    let (left_is_number, right_is_number) = (all_digits(left), all_digits(right));
    if left_is_number && right_is_number {
        // Neither has a leading zero, so the longer one is the larger, whatever its size.
        let by_length = lengths(left.len(), right.len());
        if by_length != Ordering::Equal {
            return by_length;
        }
        return bytes(left, right);
    }
    if left_is_number {
        return Ordering::Less;
    }
    if right_is_number {
        return Ordering::Greater;
    }
    bytes(left, right)
}

fn all_digits(text: &[u8]) -> bool {
    let mut at = 0;
    while at < text.len() {
        if !is_digit(text[at]) {
            return false;
        }
        at += 1;
    }
    true
}
