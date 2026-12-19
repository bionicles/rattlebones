# rattlebones

The first libraries for [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like
language whose programs are proved correct down to their bytes.

Rattle arrived on 2026-12-17 with a compiler, a proof assistant and a standard library, and with
no ecosystem: no package registry, and no library outside its own repository. These are the bones
that every other ecosystem grew first.

| Crate | What it does | Follows |
|---|---|---|
| [`semver`](semver/src/lib.rs) | Versions as Semantic Versioning 2.0.0 defines them, and requirements such as `^1.2` and `>=1.0, <2.0` as Cargo reads them | Rust's `semver` |
| [`rand`](rand/src/lib.rs) | Seeded random numbers: xoshiro256++ and SplitMix64, ranges without bias, shuffles and samples, normal and exponential draws | `rand`, `rand_xoshiro` |
| [`json`](json/src/lib.rs) | A strict reader of RFC 8259, a tree of values, and compact and indented printers | `serde_json` |

None has a dependency but the standard library, does IO, or has unsafe code.

Why these three, out of everything a new language lacks?
[`docs/ECOSYSTEM.md`](docs/ECOSYSTEM.md) has the research: what Rattle ships, what the other
ecosystems download most, and how fourteen candidates were ranked.

## Status, honestly

**No Rattle compiler has built these crates yet.** Rattle has no release to download, and building
its compiler from source takes four to six hours on a 12-core machine with 32 GiB. What stands in
for that, until someone runs it:

| Check | What it shows | Result |
|---|---|---|
| The crates' own tests, under `cargo` | The code is right, as Rust. Rattle's Rust dialect is meant to give a `.rs` file the same meaning, panics on overflow included. | 120 tests pass |
| [`oracle/`](oracle): the same inputs to these crates and to the Rust crates they follow | They agree with `semver`, `serde_json` and `rand_xoshiro` on over three million made-up and damaged inputs | 22 tests pass, with [two differences, kept on purpose](#where-they-differ-from-the-crates-they-follow) |
| [`tools/mutate.py`](tools/mutate.py): break the code in small ways | The tests notice. The first run found 67 changes that they didn't, and most were real gaps, which now have tests. | Of 942 changes, 930 fail a test, and [12 change nothing that can be seen](tools/mutants.txt) |
| [`tools/dialect.py`](tools/dialect.py) | The code keeps to plain loops, numbers, `String` and `Vec`, and each of the 20 library functions that it calls exists in Rattle's library by name | passes |
| `bazel build --nobuild //...` against a checkout of Rattle | Rattle's own build rules accept the crates' targets | 21 targets analyzed, none built |

So: tested as Rust, shaped for Rattle, not yet compiled or proved by it. The first real build will
likely find things to fix, and its proof would say that the crates are memory safe, which is what
Rattle proves of code that has no contracts.

## Using a crate

Rattle builds with Bazel, and its rules take the compiler from the checkout that built it. So you
need [a checkout of Rattle with its compiler built](https://github.com/anthropics/rattle/tree/main/rattle#building-from-source),
and a `MODULE.bazel` like this one:

```starlark
bazel_dep(name = "rattle")
local_path_override(
    module_name = "rattle",
    path = "../rattle/rattle",
)

bazel_dep(name = "rattlebones")
git_override(
    module_name = "rattlebones",
    remote = "https://github.com/bionicles/rattlebones.git",
    commit = "...",  # the commit that you want
)
```

Then a crate names the ones that it uses:

```starlark
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "program",
    deps = [
        "@rattle//library/std",
        "@rattlebones//json",
        "@rattlebones//semver",
    ],
)
```

```rust
fn main() {
    let index = json::parse(r#"{"name": "json", "versions": ["0.1.0", "0.2.0-rc.1", "0.1.3"]}"#).unwrap();
    let wanted = semver::VersionReq::parse("^0.1").unwrap();

    let versions = index.get("versions").and_then(json::Value::as_array).unwrap();
    let mut best: Option<semver::Version> = None;
    let mut at = 0;
    while at < versions.len() {
        let version = semver::Version::parse(versions[at].as_str().unwrap()).unwrap();
        if wanted.matches(&version) && (best.is_none() || best.as_ref().unwrap() < &version) {
            best = Some(version);
        }
        at += 1;
    }
    println!("{}", best.unwrap()); // 0.1.3
}
```

## Publishing

Rattle has no crates.io, and says so. The nearest thing that exists is a Bazel registry, and this
repository keeps one in [`registry/`](registry). Once a version is in it, a module can ask for
that version by number in place of a commit:

```starlark
bazel_dep(name = "rattlebones", version = "0.1.0")
```

```
common --registry=https://raw.githubusercontent.com/bionicles/rattlebones/main/registry
common --registry=https://bcr.bazel.build
```

To publish a version: tag its commit `v0.1.0`, run `tools/publish.py 0.1.0`, and commit the two
files that it writes. The path has been tried from end to end, with a copy of the registry: a
module that asked for version 0.1.0 got it, and Bazel analyzed its program against these crates.

No version is published yet. The first waits for this work to reach `main`, so that the commit it
names is one that stays.

## Working on it

```bash
cargo test --workspace                           # each crate's tests
```

```bash
cargo test --manifest-path oracle/Cargo.toml     # against the reference crates
```

```bash
tools/dialect.py --rattle ../rattle              # the house rules, and Rattle's library
```

```bash
tools/mutate.py --oracle semver rand json        # do the tests notice a broken crate?
```

```bash
bazel build --nobuild //...                      # do Rattle's rules accept the targets?
```

```bash
bazel test //...                                 # with Rattle's compiler: build, prove, test
```

The two `bazel` commands need a checkout of Rattle at `../rattle`, or the line in
[`MODULE.bazel`](MODULE.bazel) that says where yours is. The last one needs its compiler built.

The crates are written test first, and in the plainest Rust there is: `while` loops over bytes,
checked arithmetic, no closures, iterators or trait objects outside the tests. That is partly
caution about a young compiler, and partly the point. Code this plain is the easiest to give
contracts to later, one function at a time, by renaming a `.rs` file to `.rt`.

Changes reach `main` by pull request, once CI passes.
[`.github/rulesets/main.json`](.github/rulesets/main.json) is the ruleset that says so, for
Settings, Rules, Rulesets, Import a ruleset.

## Where they differ from the crates they follow

- **`json` reads 128 levels of nesting, and `serde_json` reads 127.** Both call their limit 128,
  and `serde_json` counts one level early.
- **`rand`'s `fill_bytes` takes a short tail from the low bytes of a draw,** and `rand_core` takes
  a tail of 1 to 4 bytes from the high half. The streams of numbers are the same, bit for bit.

Two more, which are choices and not accidents: `json` keeps an object's members in order, repeats
included, and `rand` has no generator seeded by the system, since that is IO.

## Next

Base64 and hex, then SHA-256, then statistics on top of `rand`, with anytime-valid inference as
the piece most worth proving. [The roadmap](docs/ECOSYSTEM.md#roadmap) has the order and the
reasons.

## License

Apache-2.0, as Rattle is.
