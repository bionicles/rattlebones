#!/usr/bin/env python3
# Copyright 2026 The rattlebones authors
# SPDX-License-Identifier: Apache-2.0

"""Checks that the crates keep to the plain part of Rust that they promise to.

    tools/dialect.py                          # the house rules
    tools/dialect.py --rattle ../rattle       # and that Rattle's library has what they call

Rattle's Rust dialect takes most of Rust, but its library is younger than Rust's, and its lookup
has corners around closures, iterators and trait objects. So the code of these crates, their
tests aside, stays inside what is sure to be there: loops over bytes, numbers, `String` and `Vec`.
This fails on anything else. It reads text and knows no types, so it is a guard and not a proof:
only the Rattle compiler can say that a crate builds.

With a checkout of Rattle, it also looks in Rattle's library for a function by the name of each
method and associated function that the crates call. A name that isn't there is a call that
can't compile.
"""

import argparse
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CRATES = ["semver", "rand", "json"]

RULES = [
    (r"\bunsafe\b", "unsafe code"),
    (r"\bdyn\b", "a trait object"),
    (r"\basync\b|\.await\b", "async code"),
    (r"[(=,]\s*(move\s*)?\|[^|]*\|", "a closure"),
    (r"^\s*for\b", "a `for` loop, which needs an iterator"),
    (r"\.(iter|iter_mut|into_iter|chars|bytes|map|filter|fold|collect|enumerate|zip|rev)\(", "an iterator"),
    (r"\.(unwrap|expect|clone|to_string|to_owned)\(", "a call that the code does without"),
    (r"=>.*\bif\b.*=>|\)\s+if\s+[^{]*=>", "a match guard"),
    (r"\b(Box|Rc|Arc|RefCell|HashMap|HashSet|BTreeMap|BTreeSet)\b", "a type beyond String and Vec"),
    (r"\b(extern crate|macro_rules!)", "a macro or a foreign crate"),
    (r"\b(println|eprintln|print|eprint|dbg|todo|unimplemented)!", "printing or a placeholder"),
]

# The names that the crates define themselves, which Rattle's library needn't have.
DEFINITION = re.compile(r"\bfn ([a-z_][a-z0-9_]*)")
METHOD = re.compile(r"\.([a-z_][a-z0-9_]*)\(")
ASSOCIATED = re.compile(r"\b(?:String|Vec|char|str|u8|u32|u64|usize|i64|f64)::([a-z_][a-z0-9_]*)\(")


def code_lines(path):
    """The file's lines of code, numbered, without comments or what strings hold."""
    with open(path) as file:
        for number, line in enumerate(file, 1):
            if line.strip().startswith("//"):
                continue
            line = line.split(" // ")[0]
            line = re.sub(r'"(\\.|[^"\\])*"', '""', line)
            line = re.sub(r"b?'(\\.|[^'\\])'", "' '", line)
            yield number, line


def sources():
    for crate in CRATES:
        folder = os.path.join(ROOT, crate, "src")
        for name in sorted(os.listdir(folder)):
            if name.endswith(".rs") and name != "tests.rs":
                yield os.path.join(crate, "src", name)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--rattle", help="a checkout of anthropics/rattle, to look the library's functions up in")
    arguments = parser.parse_args()

    problems = 0
    defined, called = set(), {}
    for relative in sources():
        for number, line in code_lines(os.path.join(ROOT, relative)):
            for pattern, what in RULES:
                if re.search(pattern, line):
                    print(f"{relative}:{number}: {what}")
                    problems += 1
            defined.update(DEFINITION.findall(line))
            for name in METHOD.findall(line) + ASSOCIATED.findall(line):
                called.setdefault(name, f"{relative}:{number}")

    if arguments.rattle:
        library = os.path.join(arguments.rattle, "rattle", "library")
        if not os.path.isdir(library):
            sys.exit(f"{library} isn't Rattle's library")
        known = set()
        for folder, _, names in os.walk(library):
            for name in names:
                if name.endswith((".rt", ".rs")):
                    with open(os.path.join(folder, name), errors="replace") as file:
                        known.update(DEFINITION.findall(file.read()))
        for name in sorted(called):
            if name not in defined and name not in known:
                print(f"{called[name]}: Rattle's library has no function `{name}`")
                problems += 1
        print(f"{len([name for name in called if name not in defined])} library functions looked up")

    if problems:
        sys.exit(f"{problems} problems")
    print("the crates keep to the plain dialect")


if __name__ == "__main__":
    main()
