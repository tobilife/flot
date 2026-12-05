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

A pull request must pass [CI](.github/workflows/ci.yml); `cargo run -- run`
runs the same checks through [`flot.toml`](flot.toml) and records receipts in
`.flot/`. A failing check says what to change. Kani (`cargo install --locked
kani-verifier`, then `cargo kani --lib`, about 13 minutes on 4 cores) proves
the `#[kani::proof]` harnesses; CI does not run it.

## Rules no check can make

- **Never weaken the claim gate.** A change must not let a claim become
  `verified`, or a run `passed`, without a proof that ran and exited zero.
- **Docs show only output that a real run printed.**

## Releasing

Versions are `0.MINOR.PATCH`. A release that removes, renames or changes the
meaning of what [Trusting the gate](docs/trust.md#what-stays-fixed) lists as
fixed, or changes a policy default, bumps `MINOR` and starts its changelog
entry with **Breaking**; every other release bumps `PATCH` (0.2.10 follows
0.2.9; Cargo refuses leading zeros). Rename `## Unreleased` in
[CHANGELOG.md](CHANGELOG.md) to the version, set it wherever
`tests/readme.rs` asks, commit, and push the tag `vX.Y.Z`; the
[release workflow](.github/workflows/release.yml) refuses a tag that
`Cargo.toml` and the changelog do not name, then builds and publishes.

## Reporting security issues

Do not open a public issue for a vulnerability; follow [SECURITY.md](SECURITY.md).
