#!/usr/bin/env python3
# Copyright 2026 The rattlebones authors
# SPDX-License-Identifier: Apache-2.0

"""Adds a version of this module to the registry in registry/.

    tools/publish.py 0.1.0                  # the commit that the tag v0.1.0 names
    tools/publish.py 0.1.0 --commit HEAD    # or any commit that the remote has

A Bazel registry maps a module's name and version to its MODULE.bazel and to where its source is.
This writes those two files for one version, from one commit, and lists the version in
metadata.json. Commit what it writes, and the version is published: anyone who passes this
registry to Bazel can then depend on it.

A published version is never changed. To fix one, publish the next.
"""

import argparse
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MODULE = "rattlebones"
REMOTE = "https://github.com/bionicles/rattlebones.git"


def git(*arguments):
    return subprocess.run(["git", "-C", ROOT, *arguments], check=True, capture_output=True, text=True).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("version")
    parser.add_argument("--commit", help="the commit to publish, by default the tag vVERSION")
    parser.add_argument("--remote", default=REMOTE, help="where Bazel fetches that commit from")
    arguments = parser.parse_args()

    version = arguments.version
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?", version):
        sys.exit(f"{version} isn't a version")
    commit = git("rev-parse", "--verify", (arguments.commit or "v" + version) + "^{commit}").strip()

    # The module file as that commit has it, which has to declare this version.
    module_file = git("show", commit + ":MODULE.bazel")
    declared = re.search(r'module\(\s*name = "([^"]+)",\s*version = "([^"]+)"', module_file)
    if not declared or declared.group(1) != MODULE:
        sys.exit(f"MODULE.bazel at {commit[:12]} doesn't declare the module {MODULE}")
    if declared.group(2) != version:
        sys.exit(f"MODULE.bazel at {commit[:12]} declares version {declared.group(2)}, not {version}")

    folder = os.path.join(ROOT, "registry", "modules", MODULE)
    entry = os.path.join(folder, version)
    if os.path.exists(entry):
        sys.exit(f"{version} is already published, and a published version is never changed")
    os.makedirs(entry)

    with open(os.path.join(entry, "MODULE.bazel"), "w") as file:
        file.write(module_file)
    with open(os.path.join(entry, "source.json"), "w") as file:
        json.dump({"type": "git_repository", "remote": arguments.remote, "commit": commit}, file, indent=4)
        file.write("\n")

    path = os.path.join(folder, "metadata.json")
    with open(path) as file:
        metadata = json.load(file)
    metadata["versions"].append(version)
    with open(path, "w") as file:
        json.dump(metadata, file, indent=4)
        file.write("\n")

    print(f"registry/modules/{MODULE}/{version} names {commit}")


if __name__ == "__main__":
    main()
