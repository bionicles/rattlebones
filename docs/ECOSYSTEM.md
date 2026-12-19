# What Rattle's ecosystem is missing

This is the research behind the three crates here: what Rattle ships, what it doesn't, what other
ecosystems lean on hardest, and how the candidates were ranked. The numbers were read on
2026-12-18, the day after Rattle's first release.

## Rattle in one screen

[Rattle](https://github.com/anthropics/rattle) is a Rust-like language with dependent types. A
function may carry a contract (`requires`, `ensures`) written in AnTT, a proof assistant that
comes with it, and the build checks the proof down to the bytes of the x86-64 executable.

What matters for a library author:

- **It is a research preview**, "not maintained and not accepting contributions". The repository
  has one commit and no releases, so the compiler is built from source, which its README puts at
  four to six hours on 12 cores with 32 GiB.
- **A crate is a folder** with `src/`, an optional `specs/` and `proofs/`, and a `BUILD.bazel`.
  Bazel is the only build system.
- **Two dialects.** A `.rt` file is Rattle proper: types are linear, and each `+` or index owes a
  proof that it can't overflow or go out of bounds. A `.rs` file is the *Rust dialect*: overflow and
  bad indices panic as in Rust, no contracts are allowed, and the compiler proves the code memory
  safe with no help. A crate can start in the dialect and move one function at a time to `.rt` as
  it earns contracts.
- **No procedural macros, no build scripts, no package manager.** So nothing like `serde`'s derive
  can exist yet, and there is nowhere to publish.

## What the standard library has

`core` and `std` alone are about 140,000 lines: collections, `fmt`, files, sockets and DNS,
threads, channels and locks, `time`, paths, the environment. The numbers have the elementary
functions (`ln`, `exp`, `sqrt`, `sin`, ...). An `f64` prints as its shortest digits and reads
back from text, and both of those have contracts.

## What it doesn't

No library exists outside the compiler's own repository, so everything else is missing. The
absences that the tree itself feels:

| Missing | Evidence in Rattle's own tree |
|---|---|
| Random numbers | The SplitMix64 mixer is pasted into 5 files under `rattle/` (10 in the repository), each a private copy under a `third_party/rand_xoshiro` folder. `std` can ask Linux for random bytes and has nothing above that. |
| JSON | `tools/tracer/src/report/json.rt` writes JSON by hand. Nothing reads it. |
| Versions and requirements | "Toolchain and package management" is one of the README's open questions: Rattle "doesn't provide any package registry". A registry needs versions before it needs anything else. |
| Encodings, hashes, dates, patterns, arguments | `rattle/third_party/` has 160 folders of snippets and license notices borrowed from other projects, `serde_json`, `semver`, `sha2` and `chrono` among them, which is what a tree looks like when it can't depend on a library. |

## What other ecosystems lean on

Popularity elsewhere is the best guide to what a new ecosystem will need first. Three registries,
three measures, so the ranks compare only within a column.

| Library | crates.io, all time | PyPI, 30 days | npm, one week |
|---|---|---|---|
| Random numbers | `rand` #6 (2,546M), `rand_core` #5, `getrandom` #3 | in `numpy` #18 (1,152M) | `seedrandom` 15M, `nanoid` 435M |
| Base64 and hex | `base64` #7 (2,298M), `hex` #167 | built in | `base64-js` 263M |
| Serialization | `serde` #19 (1,961M) | `pydantic` #16 (1,204M) | `zod` 527M, `ajv` 582M |
| JSON | `serde_json` #24 (1,869M) | built in; `orjson` #155 | built in; `json5` 350M |
| Patterns | `regex` #37 (1,582M) | built in | `minimatch` 1,083M |
| Arguments | `clap` #41 (1,491M) | `click` #19 (1,135M) | `commander` 883M, `yargs` 424M |
| Hashes | `sha2` #44 (1,470M) | in `cryptography` #9 | built in |
| **Versions** | `semver` #61 (1,372M) | `packaging` **#2** (1,961M) | `semver` **1,300M**, the most of any package checked |
| Dates and times | `time` #93, `chrono` #108 | `python-dateutil` #13 (1,226M) | `date-fns` 133M, `dayjs` 125M |
| Identifiers | `uuid` #102 (1,142M) | built in | `uuid` 403M |
| Statistics | `statrs` is outside the top 200 | `scipy` #86 (428M), `statsmodels` #528 (43M) | `simple-statistics` 1M |
| Reinforcement learning | none in the top 200 | `gymnasium` #1948 (5M) | none |

Sources: the crates.io API's download ranking, the "top PyPI packages" snapshot of 2026-12-01, and
npm's download counts for 2026-12-11 to 2026-12-17. "Built in" means the language's own library
has it, which is its own kind of vote.

The pattern: the things everyone downloads are small, old and boring. Versions, random numbers,
JSON, base64. The exciting libraries sit on top of them.

## The ranking

Each candidate was scored from 1 to 5 on five questions. These are judgments, not measurements.

- **Demand**: how hard do other ecosystems lean on it?
- **Gap**: how much does Rattle, and its own tree, miss it?
- **Fit**: can it be written today, with no dependency and nothing that Rattle lacks?
- **Proof**: how much would a contract be worth, and how naturally can one be stated?
- **Unlocks**: what can be built once it exists?

| Candidate | Demand | Gap | Fit | Proof | Unlocks | Sum |
|---|---|---|---|---|---|---|
| **semver** | 5 | 5 | 5 | 5 | 4 | **24** |
| **rand** | 5 | 5 | 5 | 3 | 5 | **23** |
| **json** | 5 | 5 | 4 | 4 | 5 | **23** |
| base64 and hex | 5 | 4 | 5 | 5 | 3 | 22 |
| sha256 | 4 | 4 | 4 | 3 | 4 | 19 |
| regex | 5 | 5 | 2 | 3 | 4 | 19 |
| dates and times (as `jiff`) | 4 | 4 | 3 | 4 | 3 | 18 |
| statistics | 3 | 5 | 3 | 2 | 4 | 17 |
| arguments (as `clap`) | 4 | 4 | 3 | 2 | 3 | 16 |
| uuid | 3 | 3 | 5 | 2 | 2 | 15 |
| anytime-valid inference | 1 | 5 | 3 | 3 | 2 | 14 |
| environments for RL (as `gymnasium`) | 2 | 5 | 3 | 2 | 2 | 14 |
| causal inference | 2 | 5 | 2 | 2 | 2 | 13 |
| a `serde` | 5 | 5 | 1 | 3 | 5 | blocked |

Why the top three:

- **semver** answers the one ecosystem question that Rattle's authors asked out loud. It is
  integers and bytes, so it fits the language perfectly, and its claims are the kind that proofs
  are for: precedence is a total order, the parser never panics.
- **rand** is what the tree already copies by hand, and nothing in the science half of the list
  (statistics, inference, RL) can be tested or even written without it.
- **json** is how every tool talks to every other tool, and a registry's index is JSON.

Why not the others yet:

- **A `serde`** is blocked: its whole value is `#[derive]`, and Rattle has no procedural macros.
  `json`'s tree of values is the part that can exist today.
- **Statistics, anytime-valid inference, causal inference and RL** score low on demand and high
  on gap, and every one of them needs `rand` first. They also need special functions (the gamma
  and beta functions and their kin) done carefully, and floating point is where proofs are
  hardest. They are the next track, not a rejected one: see the roadmap.
- **regex** is wanted everywhere, and is a large piece of performance engineering.
- **Dates and times** need the time zone database, which is data and IO more than code.

## Is there a crates.io for Rattle?

No. Rattle's README says so, and lists it as an open question.

The nearest thing that exists is a **Bazel registry**: a folder of small files, served over HTTPS
or straight from a git repository, which maps a module's name and version to where its source is.
The [Bazel Central Registry](https://registry.bazel.build) is the public one, and anyone can host
another and pass it with `--registry`. That gives names, versions and pinned sources, which is the
core of what crates.io does. It doesn't give a website, search, or a `cargo publish`.

Two things about Rattle shape how that works:

1. **A registry can't carry Rattle itself.** Rattle's rules take the compiler from the checkout
   that built it, so every user overrides the `rattle` module with a path on their own machine. A
   published module can only say `bazel_dep(name = "rattle")` and leave the rest to that override.
2. **A dependency is rebuilt and proved again** by each module that uses it. There is no such
   thing as a compiled crate to upload, which is rather the point of the language.

This repository keeps a registry of its own in [`registry/`](../registry), and
[`tools/publish.py`](../tools/publish.py) adds a version to it. The README shows how to use it.

## Roadmap

Two tracks, in the order that the ranking gives.

**Bones**, the package ecosystem:

1. `encoding`: base64 and hex, with the round trip stated as a contract.
2. `sha256`, so that a registry's entries can be checked.
3. A small tool that reads a registry's JSON and picks versions by their requirements, which is
   `semver`, `json` and `sha256` put together.

**Science**, on top of `rand`:

1. `stats`: summaries, the common distributions, and the classical tests.
2. Anytime-valid inference: e-values, confidence sequences and sequential tests that stay valid
   however often the data is looked at. Few ecosystems have a careful implementation, and the
   guarantee is a theorem, which makes it a good match for a language that checks theorems.
3. Estimators for causal inference, and environments for reinforcement learning in the shape of
   `gymnasium`'s.

**Contracts**, for the crates already here: move the small kernels into `.rt` files and state
what they do. `below(n)` returns less than `n`. `multiply_wide` is multiplication. Precedence is a
total order. Printing a JSON value and reading it back gives the same value.
