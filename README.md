<div align="center">

**English** · [한국어](docs/readme/README_ko.md) · [中文](docs/readme/README_zh.md) · [日本語](docs/readme/README_ja.md)

# flot

### Do the tests catch the change?

**An agent says its change is tested. `flot gate` checks, and keeps the receipt.**

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](#what-it-supports)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](docs/mcp.md)

<code>cargo install flot-cli</code>

Latest release **0.7.5**: on the schemata, the tests of the modules a Rust change is in run first, and the whole of the tests only for the mutants they miss (a one-line change to a file with its own tests: 3.0 s instead of 33.6 s); PIT runs a second time only where `javap` shows static initialization; [100 merged changes of public projects](docs/case-studies.md#100-merged-changes-as-they-came), judged as they came, and again with 0.7.4 · [changelog](CHANGELOG.md)

</div>

---

## What it does

A test can pass whatever the code does. `flot gate` makes small changes
(mutants) to the code a commit changed, runs the tests on each, and passes
only if a test fails on every one. It runs the mutation testers you would
use anyway (cargo-mutants, StrykerJS, mutmut, gremlins, PIT) and does not
replace them: it is the layer on top that turns what they find into one
verdict a merge can depend on.

An agent commits `is_adult(age) -> bool` with a test that checks only
`is_adult(30)`:

```text
$ flot gate
gate  HEAD c0f66b89390d since it left main at 230a34d0e893, budget 3600 s, output /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680
diff  3 mutants in 1 file
building  3 mutants as schemata
baseline  the tests run unmutated on the schemata
mutants  1/3 on the schemata, 1 caught
mutants  3/3 on the schemata, 2 caught
cargo-mutants  1 mutant, the tests unmutated first
cargo-mutants  1/1
FAIL  3 mutants, 2 caught, 1 missed  (HEAD c0f66b89390d since it left main at 230a34d0e893)
  - 1 of 3 mutants no test catches

src/lib.rs:3: replace is_adult -> bool with true
    -    age >= 18
    +    true /* ~ changed by cargo-mutants ~ */
  no test catches this mutation

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680/receipt.json  (unsigned)
next  write or tighten a test that fails on each mutation above and passes on the code as committed, and commit it
      a mutant no test can tell apart from the code is a person's to allow: flot gate allow /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680/receipt.json 'src/lib.rs:3: replace is_adult -> bool with true' --reason '…'
```

It exits 1. The agent tests 17 and 18 and commits; the gate passes:

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

## Install and run

```bash
cargo install flot-cli                  # the command is flot
cargo install --locked cargo-mutants    # the tester for Rust
flot gate                               # HEAD since where it left main
flot gate --base origin/develop         # since another branch or commit
```

Commit first: changes HEAD does not hold are an `ERROR`. Prebuilt binaries
are on the [releases page](https://github.com/tobilife/flot/releases/latest).
What each language needs installed is in [The gate](docs/gate.md#what-it-judges).

On pull requests, the action runs it, reads the policy as the base branch
has it, and comments on each line no test caught a mutant of:

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # where HEAD left the base
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml   # optional
```

## Reading the result

| Exit | Verdict | It means | Then |
|---|---|---|---|
| `0` | `PASS` | a test failed on every mutant of the changed code that built | merge |
| `1` | `FAIL` | a mutant no test caught; each is printed with its diff | write a test that fails on it, or, if no test could tell it apart from the code, have a person allow it |
| `2` | `UNPROVEN` | nothing shows the tests catch the change: no mutant, only deletions, a changed build file, a language it has no tester for, or the budget ran out | the reason says which; review that by hand |
| `3` | `ERROR` | it could not judge: the tests fail unmutated, uncommitted changes, no tester installed | do what the message says |

Below the verdict, `left out` lists the files it took for tests, moved code,
comments or layout, and `other` the files in no language it judges. Neither
counts toward the verdict, so read them as you read the diff
([what it does not see](docs/trust.md#what-it-does-not-see)).

In the action, only `FAIL` and `ERROR` fail the job by default
(`fail-on: fail,error`): `UNPROVEN` passes it with a warning, and the
comment gives the reason. Add `unproven` to `fail-on` to block it too.

## Why not run cargo-mutants directly?

`cargo mutants --in-diff`, `stryker run --incremental` and Arcmutate's git
plugin for PIT already mutate only what changed. If your repository has one
language, people write its changes, and you trust its configuration, one of
them and its exit code is enough. flot is for when the author of a change is
not the one who decides whether it merges:

- **One verdict for five testers**, with the same exit codes in every
  language.
- **Nothing tested is not a pass.** A change with no mutant, only deletions,
  a changed build file, `#[mutants::skip]` or a language with no tester is
  `UNPROVEN`, with the reason.
- **The change does not choose its judge.** The action reads the policy as
  the base branch has it, and cargo-mutants runs with `--no-config`. A mutant
  no test can catch stands only if a person allows it in the policy, with a
  reason.
- **A receipt** binds the verdict to the commit, its tree, the diff and the
  policy, and `flot gate verify` checks it before a merge. Signing it matters
  only when the gate runs somewhere other than where the merge is decided,
  as for an orchestrator running many agents; with the action as a required
  check you need no keys.
- **Faster in Rust.** It builds every mutant at once, as schemata: one change
  of 199 mutants took 197 s, against 1175 s for `cargo mutants --in-diff`
  ([case studies](docs/case-studies.md)).

## What it supports

| Language | Tester | Linux | macOS | Windows |
|---|---|---|---|---|
| Rust | cargo-mutants | every pull request of flot itself; fixtures; 20 merged changes of 3 projects | fixtures | fixtures, without schemata, so slower |
| JavaScript, TypeScript | StrykerJS | fixtures; 20 merged changes of unjs/ufo | not tested | not tested |
| Python | mutmut 3.10+ | fixtures; 20 merged changes of 2 projects | not tested | not tested |
| Go, experimental | gremlins, which mutates operators only | fixtures; 20 merged changes of 2 projects | not tested | not tested |
| Java, experimental | PIT, in Maven projects only | fixtures; 20 merged changes of apache/commons-cli | not tested | not tested |

*Fixtures*: CI gates a small project with a weak test and a strong one on
every pull request. Merged changes: the last 20 a language's projects
merged, judged once by 0.7.2, as they came: 22 `PASS`, 21 `FAIL`, 46
`UNPROVEN` and 11 `ERROR`, the `ERROR`s since fixed
([case studies](docs/case-studies.md#100-merged-changes-as-they-came)).

## Limits

- It shows the tests catch a change to the code, not that the code is right:
  a test that asserts the wrong behavior catches every mutant of it.
- A changed line no tester makes a mutant of counts for nothing; the file's
  other mutants decide.
- A mutant no test could tell apart from the code fails the gate until a
  person allows it.
- flot has no network code. The installs it runs for a project (`npm ci`,
  `uv sync`, Maven) fetch what the project depends on.

## Adopting it

1. Add the action with `fail-on: none`: it comments and fails nothing.
2. For a few weeks, watch how often it says `FAIL`, how many mutants a
   person has to allow, and why it says `UNPROVEN`.
3. Remove `fail-on`, make the job a required check, and protect `.github/`
   and the policy with `CODEOWNERS`.

On GitHub's runners, a change only to docs or tests takes about a second and
a one-line Rust change in flot 15 s in a file with tests of its own and 32 s
in one without ([what it costs](docs/ci.md#what-the-gate-costs)). What
stays fixed between releases, which way the gate fails, and what an agent
cannot get past are in [Trusting the gate](docs/trust.md).

## For agents

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

The tool `flot_gate` replies with the receipt and what to do next. In
Claude Code, the plugin (`/plugin install flot --marketplace tobilife/flot`)
adds a skill that has Claude call it before saying a change is tested, and a
hook that refuses edits to the policy, `.cargo/mutants.toml` and
`#[mutants::skip]`. The hook lets a call through when flot cannot run, so
the check that holds is the one in CI. [The gate](docs/gate.md#for-agents)
has the text to paste into an orchestrator's prompt.

## Flows

flot also runs flows: an agent's work as steps whose claims each command
proves, recorded and signed. They are separate from the gate, which needs
none of them: [Flows](docs/flows-overview.md).

## Documentation

- [The gate](docs/gate.md): verdicts, the policy, the receipt, each language, and its limits.
- [Trusting the gate](docs/trust.md): what stays fixed, which way it fails, what an agent can and cannot get past, and checking a receipt without flot.
- [In CI](docs/ci.md): the actions, adopting the gate in steps, and what it costs.
- [Case studies](docs/case-studies.md): flot on its own changes, and on public projects in five languages.
- [MCP server](docs/mcp.md): tools, replies and errors.
- [Flows](docs/flows-overview.md), [Writing flows](docs/flows.md), [Running coding agents](docs/coding-agents.md), [Evidence, bundles and trust](docs/evidence.md).
- [CLI reference](docs/cli.md): every command, `--json` and exit codes.
- [Architecture](docs/architecture.md): layers and the dependency rules.

Report vulnerabilities through [SECURITY.md](SECURITY.md).

## Contributing

[Open an issue](https://github.com/tobilife/flot/issues) or
[send a pull request](https://github.com/tobilife/flot/pulls).
[CONTRIBUTING.md](CONTRIBUTING.md) has the setup and the checks.

## License

[MIT](LICENSE)
