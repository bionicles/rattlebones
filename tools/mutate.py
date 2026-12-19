#!/usr/bin/env python3
# Copyright 2026 The rattlebones authors
# SPDX-License-Identifier: Apache-2.0

"""Mutation testing: breaks a crate in small ways and checks that its tests notice.

    tools/mutate.py semver rand json            # the crates to break
    tools/mutate.py --oracle json               # survivors get a second trial, by the oracle

Each mutant is one changed operator, constant or literal on one line of a crate's sources (the
tests aside). A mutant is killed when the crate's own tests fail, don't compile or run past the time
limit. The ones left are printed: each is either a gap in the tests or a change that makes no
difference, and telling which takes a person. tools/mutants.txt lists the ones that a person has
read and found to make no difference, each with the reason, and this fails on any other.

The work happens in copies of the workspace in a temporary directory, never in the checkout.
"""

import argparse
import concurrent.futures
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MEMORY = 8 << 30

# Binary operators as rustfmt writes them, with a space on each side, so that the angle brackets of
# generics and the arrows aren't taken for comparisons.
SWAPS = [
    (r" < ", [" <= ", " > "]),
    (r" <= ", [" < "]),
    (r" > ", [" >= ", " < "]),
    (r" >= ", [" > "]),
    (r" == ", [" != "]),
    (r" != ", [" == "]),
    (r" \+ ", [" - "]),
    (r" - ", [" + "]),
    (r" \* ", [" / "]),
    (r" \+= ", [" -= "]),
    (r" -= ", [" += "]),
    (r" && ", [" || "]),
    (r" \|\| ", [" && "]),
    (r" << ", [" >> "]),
    (r" >> ", [" << "]),
    (r" \^ ", [" | "]),
    (r" \| ", [" ^ "]),
    (r"\btrue\b", ["false"]),
    (r"\bfalse\b", ["true"]),
]


def known_survivors():
    """The changes that tools/mutants.txt says make no difference, as (path, old, new)."""
    known = set()
    path = old = None
    with open(os.path.join(ROOT, "tools", "mutants.txt")) as file:
        for line in file:
            line = line.rstrip("\n")
            if line.startswith("- "):
                old = line[2:]
            elif line.startswith("+ "):
                known.add((path, old, line[2:]))
            elif line and not line.startswith(("#", "= ")):
                path = line
    return known


def mutants_of(path):
    """Every (line number, old line, new line) that changes one thing in the file."""
    found = []
    with open(path) as file:
        lines = file.read().split("\n")
    in_tests = False
    for number, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("#[cfg(test)]"):
            in_tests = True
        if in_tests or stripped.startswith("//") or stripped.startswith("#[") or stripped.startswith("use "):
            continue
        # The code of the line, without a trailing comment or the insides of its strings.
        code = line.split(" // ")[0]
        for pattern, replacements in SWAPS:
            for match in re.finditer(pattern, code):
                if inside_string(code, match.start()):
                    continue
                for replacement in replacements:
                    changed = line[: match.start()] + replacement + line[match.end() :]
                    found.append((number, line, changed))
        # A whole-number literal, moved by one.
        for match in re.finditer(r"(?<![\w.\"'])(\d+)(?![\w.\"'])", code):
            if inside_string(code, match.start()):
                continue
            value = int(match.group(1))
            changed = line[: match.start()] + str(value + 1) + line[match.end() :]
            found.append((number, line, changed))
    return found


def inside_string(code, at):
    quotes = 0
    index = 0
    while index < at:
        if code[index] == "\\":
            index += 1
        elif code[index] == '"':
            quotes += 1
        index += 1
    return quotes % 2 == 1


def confine():
    """A mutant may loop for ever or eat memory, so its tests get a group to be stopped by, and a ceiling."""
    os.setsid()
    resource.setrlimit(resource.RLIMIT_AS, (MEMORY, MEMORY))


def run(command, cwd, limit):
    process = subprocess.Popen(command, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, preexec_fn=confine)
    try:
        return "passed" if process.wait(timeout=limit) == 0 else "failed"
    except subprocess.TimeoutExpired:
        return "timed out"
    finally:
        # The test's own process outlives cargo, unless the whole group is stopped.
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()


def trial(copy, crate, relative, number, old, new, oracle, limit):
    path = os.path.join(copy, relative)
    with open(path) as file:
        original = file.read()
    lines = original.split("\n")
    assert lines[number] == old
    lines[number] = new
    with open(path, "w") as file:
        file.write("\n".join(lines))
    try:
        outcome = run(["cargo", "test", "--offline", "-q", "-p", crate], copy, limit)
        by = "unit"
        if outcome == "passed" and oracle:
            outcome = run(["cargo", "test", "--offline", "-q", "--test", crate], os.path.join(copy, "oracle"), limit)
            by = "oracle"
        return (relative, number, old, new, outcome, by)
    finally:
        with open(path, "w") as file:
            file.write(original)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("crates", nargs="+")
    parser.add_argument("--oracle", action="store_true", help="try the survivors against oracle/ too")
    parser.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    parser.add_argument("--limit", type=int, default=60, help="seconds a mutant's tests may take")
    arguments = parser.parse_args()

    work = tempfile.mkdtemp(prefix="mutate-")
    ignore = shutil.ignore_patterns("target", ".git", "bazel-*")
    copies = []
    for job in range(arguments.jobs):
        copy = os.path.join(work, str(job))
        shutil.copytree(ROOT, copy, ignore=ignore)
        copies.append(copy)

    failed = False
    known = known_survivors()
    for crate in arguments.crates:
        # The tests have to pass before a failure means anything.
        for copy in copies:
            if run(["cargo", "test", "-q", "-p", crate], copy, 600) != "passed":
                sys.exit(f"{crate}: the tests fail before any change")
            if arguments.oracle and run(["cargo", "test", "-q", "--test", crate], os.path.join(copy, "oracle"), 600) != "passed":
                sys.exit(f"{crate}: the oracle fails before any change")

        work_list = []
        source = os.path.join(ROOT, crate, "src")
        for name in sorted(os.listdir(source)):
            if name.endswith(".rs") and name != "tests.rs":
                relative = os.path.join(crate, "src", name)
                for number, old, new in mutants_of(os.path.join(ROOT, relative)):
                    work_list.append((relative, number, old, new))

        results = []
        with concurrent.futures.ThreadPoolExecutor(arguments.jobs) as pool:
            free = list(copies)

            def one(item):
                copy = free.pop()
                try:
                    return trial(copy, crate, *item, arguments.oracle, arguments.limit)
                finally:
                    free.append(copy)

            for result in pool.map(one, work_list):
                results.append(result)

        by_unit = sum(1 for result in results if result[5] == "unit" and result[4] != "passed")
        by_oracle = sum(1 for result in results if result[5] == "oracle" and result[4] != "passed")
        survivors = [result for result in results if result[4] == "passed"]
        same = [result for result in survivors if (result[0], result[2].strip(), result[3].strip()) in known]
        print(
            f"{crate}: {len(results)} mutants, {by_unit} killed by its tests, {by_oracle} by the oracle, "
            f"{len(same)} known to make no difference, {len(survivors) - len(same)} left"
        )
        for relative, number, old, new, _, _ in survivors:
            if (relative, old.strip(), new.strip()) not in known:
                failed = True
                print(f"  {relative}:{number + 1}")
                print(f"    - {old.strip()}")
                print(f"    + {new.strip()}")
        # An entry that no longer survives is out of date, and would hide a later mutant.
        seen = {(result[0], result[2].strip(), result[3].strip()) for result in survivors}
        for relative, old, new in sorted(known - seen):
            if relative.startswith(crate + "/"):
                failed = True
                print(f"  tools/mutants.txt lists a change to {relative} that isn't one of the survivors:")
                print(f"    - {old}")
                print(f"    + {new}")

    shutil.rmtree(work, ignore_errors=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
