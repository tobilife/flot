# Contributing to flot

Bug reports, feature requests and pull requests are welcome. For anything
larger than a fix, open an issue first so the design can be agreed before the
code is written.

## Development setup

You need Rust 1.89 or later, a POSIX shell (Linux, macOS, or Windows with
[Git for Windows](https://gitforwindows.org)), and cargo-mutants (`cargo
install --locked cargo-mutants`), which `flot gate`'s tests run. From WSL, the suite also runs as
real Windows programs: install `mingw-w64`, `rustup target add
x86_64-pc-windows-gnu`, then `cargo test --target x86_64-pc-windows-gnu` from a
checkout on a Windows drive.

```bash
git clone https://github.com/tobilife/flot
cd flot
cargo build
```

## Checks

A pull request must pass the same checks as CI:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` runs the property tests too (proptest): those in
`src/core/props/` each state a bug fixed in `core` for every input of its
shape, and each `proofs.rs` states what a function never does. Kani
(`cargo install --locked kani-verifier`) proves what the `#[kani::proof]`
harnesses state, for every input up to their bounds: `cargo kani --lib`, in
about 13 minutes on 4 cores. CI does not run it.

flot also gates itself: `cargo run -- run` runs [`flot.toml`](flot.toml), which
proves each of those checks and records receipts in `.flot/`.

## Rules the code keeps

- **Layers point down.** `core` → `store` → `engine` → `service` → `adapters`.
  `core` performs no IO, adapters never import each other, and both adapters
  call the one `Workspace` contract. `tests/architecture.rs` enforces this.
- **No source file is longer than 300 lines,** tests included. Split a module
  by what its parts do before it grows past that. Files that were longer when
  the rule came are listed in `tests/architecture.rs` with the length they may
  not pass, and leave the list once they are split.
- **Every fix comes with a test that fails without it.** Reproduce the problem
  first, then check that removing the guard makes the new test fail.
- **Never weaken the claim gate.** A change must not let a claim become
  `verified`, or a run `passed`, without a proof that ran and exited zero.
- **Evidence formats are versioned.** A change to what a receipt, run or bundle
  records bumps its schema or the store format; flot refuses old formats rather
  than migrating them.
- **Documentation tracks behavior.** Update the READMEs (all three languages)
  and [docs/](docs) in the same change, and only show output that a real run
  printed.

## Releasing

Versions are `0.MINOR.PATCH`. Every release, whatever it contains, bumps
`PATCH` (0.2.1, 0.2.2, … 0.2.10, … 0.2.100; Cargo refuses leading zeros, so
never 0.2.001). `MINOR` moves (0.3.0) only for a large feature, and only when
the maintainer decides so.

1. Rename `## Unreleased` in [CHANGELOG.md](CHANGELOG.md) to the new version,
   and set the same `version` in `Cargo.toml` and in the Claude Code plugin's
   [plugin.json](plugins/claude-code/.claude-plugin/plugin.json); installed
   plugins update only when that version changes. Set it too as the default
   `version` the GitHub [action](action.yml) installs, and in the tag
   [docs/ci.md](docs/ci.md) uses.
2. Update all three READMEs together: [English](README.md),
   [한국어](docs/readme/README_ko.md) and [中文](docs/readme/README_zh.md).
   Each states the release under its header (`**X.Y.Z**` and one line on what
   changed), and every change to one README is made in all three.
   `tests/readme.rs` fails while any of them, the plugin or the action names
   another version.
3. Commit, then push a tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.

The [release workflow](.github/workflows/release.yml) checks that the tag,
`Cargo.toml` and the changelog agree, runs the tests, builds binaries for
Linux (x86_64, aarch64; static musl), macOS (x86_64, aarch64) and Windows
(x86_64, zip), publishes
them with checksums on a GitHub release whose notes are the changelog section,
and publishes the crate through crates.io trusted publishing.

## Reporting security issues

Do not open a public issue for a vulnerability; follow [SECURITY.md](SECURITY.md).
