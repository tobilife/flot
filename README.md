<div align="center">

**English** · [한국어](docs/readme/README_ko.md) · [中文](docs/readme/README_zh.md)

# flot

### Verifiable work for coding agents.

**An agent says it is done and tested. flot checks both, and keeps the receipt.**

*flot = **flo**w + bo**t***

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](docs/architecture.md#current-scope)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](docs/mcp.md)

[What it is for](#what-flot-is-for) · [The gate](#the-gate-do-the-tests-catch-the-change) · [Using the gate](#using-the-gate) · [Case study](#case-study-flot-on-flot) · [Flows](#flows-is-every-claim-proven) · [Quick start](#quick-start) · [Every command](#every-command) · [How flows work](#how-flows-work) · [What flot guarantees](#what-flot-guarantees) · [Example flows](#example-flows) · [FAQ](#faq) · [Documentation](#documentation)

<code>cargo install flot-cli</code>

Latest release **0.7.0**: flot proves its own changes with `flot gate`, a change only to tests or moved code stands on its proof, and a count of one reads in the singular · [changelog](CHANGELOG.md)

</div>

---

## What flot is for

Coding agents write code and tests, then say they are done. flot is for
whoever has to decide whether to believe that: a developer reviewing an
agent's branch, a team lead setting the rule for what merges, a CI
pipeline, an orchestrator running many agents. It answers two questions
with evidence in place of the agent's word, and needs nothing from the
agent but its commits.

| Question | Command | What it needs | What you get |
|---|---|---|---|
| Do the tests catch the change? | `flot gate` | a git repository of Rust (with cargo-mutants installed), JavaScript and TypeScript (with StrykerJS in the project's `devDependencies`), Python (with mutmut among its development dependencies), Go (with gremlins installed) or Java (with Maven); no configuration | `PASS`, `FAIL`, `UNPROVEN` or `ERROR` with the reason, every line no test catches a change to, and a receipt that can be signed and is checked before a merge |
| Did every step of the work run, and is every claim proven? | `flot run` | a `flot.toml` listing the steps, each claim with a command that proves it | a recorded run that is `passed` only when every claim was proven, its steps reused while their inputs stay the same, signable and shareable with a reviewer |

The two stand alone: the gate needs no flow, and a flow needs no gate,
though a flow's step can run a mutation tester as well.

| To | Run |
|---|---|
| check an agent's commit on your machine | `flot gate` in the repository: HEAD since where it left `main` |
| fail a pull request whose tests do not catch its change | the action `tobilife/flot/gate@v0.7.0` in a workflow ([in CI](docs/ci.md#the-gate-action)) |
| let the agent check itself before it says "tested" | `claude mcp add flot -- flot mcp`, or the Claude Code plugin ([Connect your agent](#connect-your-agent-mcp)) |
| accept a mutant no test could tell apart from the code | `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason '…'`, and add what it prints to the policy |
| show a receipt came from your gate, not the agent | `flot gate key`, `flot gate --key`, `flot gate verify --trust` |
| judge a change too large for one runner | `flot gate --shard k/n` on each runner, then `flot gate merge` |
| run an agent's work as steps whose claims are proven | `flot init`, the steps in `flot.toml`, `flot run` |
| find why a run did not pass | `flot explain`, then `flot log STEP --proof` |
| hand a run to a reviewer on another machine | `flot bundle --sign`, then `flot import` and `flot verify` there |

## The gate: do the tests catch the change?

An agent's "tests added and passing" is words, and a test can pass whatever
the code does. `flot gate` makes small changes (mutants) to the code the
commit changed, one at a time, runs the tests on each, and passes only if a
test fails on every one. Its receipt binds the verdict to the commit, its
tree, the diff and the orchestrator's policy, and `flot gate verify` checks
it against the repository before a merge.

**In 30 seconds.** An agent commits `is_adult(age) -> bool` with a test that
checks only `is_adult(30)`, and runs the gate with no flags: it judges HEAD
since where it left `main`, by the default policy, telling each step on
stderr as it goes.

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

It exits 1. The agent tests 17 and 18 and commits; the gate passes and
writes the receipt:

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

Exits are `0` PASS, `1` FAIL, `2` UNPROVEN (nothing shows the tests catch
the change: no mutant, none that built, only a deletion, a changed build
file, code in a language it has no tester for), `3` ERROR, each with its
reason. **The limits:** it shows the tests catch a change to the changed
code, not that the code is right; a test that pins wrong behavior catches
every mutant of it. It judges Rust, whose mutants cargo-mutants makes,
JavaScript and TypeScript, whose mutants StrykerJS makes, Python, whose
mutants mutmut makes, Go, whose mutants gremlins makes, and Java, whose
mutants PIT makes.

**On pull requests**, the action runs it on each commit, reads the policy as
the base branch has it, and puts the report in the job summary, one comment
and an annotation on each line no test caught a mutant of
([in CI](docs/ci.md#the-gate-action)):

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # where HEAD left the base
      - uses: tobilife/flot/gate@v0.7.0
        with:
          policy: .github/flot-gate.toml   # optional
```

**For agents**, `flot mcp` serves it as the tool `flot_gate`, whose reply is
the receipt and what to do next. The Claude Code plugin's `flot-gate` skill
has Claude commit and call it before saying a change is tested, and write a
test for each mutant until it passes; its hook refuses the shortcuts: the
policy, `.cargo/mutants.toml`, `#[mutants::skip]`. A mutant no test can tell
apart from the code is a person's to allow, in the policy, with a reason.
[The gate](docs/gate.md) has the policy, the receipt, the text to paste into
an orchestrator's prompt, and what flot adds to cargo-mutants.

### Using the gate

**What it runs.** For Rust, cargo-mutants: `cargo install --locked
cargo-mutants`. For JavaScript and TypeScript, the project's own StrykerJS:
the project names `@stryker-mutator/core` and its test runner's plugin, as
`@stryker-mutator/vitest-runner`, in its `devDependencies`. The gate
installs the project (`npm ci` unless the policy says otherwise) in a
checkout of HEAD outside the work tree, and never installs a tester by
itself. In a workspace, a changed file is judged in the nearest package
above it whose `package.json` names StrykerJS, and installed from the
nearest lockfile. For Python, the project's own mutmut, 3.10 or later,
among its development dependencies with pytest: the gate installs the
project (`uv sync` unless the policy says otherwise) in a checkout of HEAD
and runs mutmut there, a changed file judged in the nearest directory above
it with a `pyproject.toml`, `setup.py` or `setup.cfg`. For Go, gremlins:
`go install github.com/go-gremlins/gremlins/cmd/gremlins@latest`; a changed
file is judged in the nearest directory above it with a `go.mod`. For
Java, Maven: the gate adds PIT to the project's `pom.xml` in a checkout of
HEAD and runs it there, a changed file judged in the nearest directory
above it with a `pom.xml`. A repository of several languages is judged by each tester, in one receipt.

**Running it.** The gate judges a commit: commit first, since a work tree
with changes HEAD does not hold is an `ERROR`.

```bash
flot gate                               # HEAD since the base git has: origin/HEAD's branch, origin/main, main, …
flot gate --base origin/develop         # since another branch or commit
flot gate --policy ~/gate/policy.toml   # by a policy kept outside the repository
flot gate --out /tmp/gate-42            # the receipt and the testers' logs there, empty or new
flot gate --json                        # the receipt and verdict as JSON, for a script
```

**Reading the verdict.**

| Exit | Verdict | It means | Then |
|---|---|---|---|
| `0` | `PASS` | a test failed on every mutant of the changed code that built | merge |
| `1` | `FAIL` | a mutant no test caught; each is printed with its diff | write a test that fails on it and commit, or, if no test could tell it apart from the code, have a person allow it |
| `2` | `UNPROVEN` | nothing shows the tests catch the change: no mutant, only deletions, a changed build file, a language it has no tester for, or the budget ran out with mutants untested | the reason line says which; review that by hand, or raise `budget_secs` |
| `3` | `ERROR` | it could not judge: the tests fail unmutated, uncommitted changes, no tester installed, no base | do what the message names |

**The policy** is a TOML file outside the work tree, so the change under
judgment cannot change it. Every key has a default, and an empty file, or
no `--policy`, is the default policy ([every key](docs/gate.md#the-policy)):

```toml
budget_secs = 1800                 # the whole gate; past it, what was tested is judged
jobs = 4                           # mutants tested at once
exclude = ["src/generated/**"]     # code left unjudged

[rust]
exclude_re = ["tests::"]           # mutants cargo-mutants leaves untested
timeout_secs = 120                 # each mutant's tests

[js]
install = "pnpm install --frozen-lockfile"
runner = "vitest"
```

**Allowing a mutant** no test could tell apart from the code, as `>=` for
`>` where both give the same answer: `flot gate allow RECEIPT
'src/lib.rs:3: replace > with >= in larger' --reason '…'` prints the
policy's `[[allow]]` entry, bound to the file, the mutation and the code it
replaces rather than the line, for a person to add to the policy
([Allowing a mutant](docs/gate.md#allowing-a-mutant)).

**Signing and checking receipts**, so a receipt shows your gate judged the
commit and not an agent that wrote one itself:

```bash
flot gate key ~/gate/gate.key                         # once; prints its public key, ed25519:…
flot gate --key ~/gate/gate.key --out /tmp/gate-42    # sign the receipt
flot gate verify /tmp/gate-42/receipt.json --policy ~/gate/policy.toml --trust ed25519:…
```

`flot gate verify` exits as the receipt's verdict when it holds of HEAD,
its tree, the change, the policy and the key, and `4` when it does not.

**Reporting on a pull request.** `flot gate report RECEIPT --markdown`
prints the comment the action posts, and `--annotations` the GitHub
workflow commands that mark each line no test caught a mutant of.

**A change too large for one runner** is judged in shards, each on its
own runner, and merged into the verdict one gate of it all comes to
(Rust and Python by their mutants, JavaScript, TypeScript, Go and Java by
runs of changed lines; [Shards](docs/gate.md#shards)):

```bash
flot gate --shard 0/4 --out shard-0     # on each of four runners, 0/4 to 3/4; exits 0 once written
flot gate merge --out merged shard-0/receipt.json shard-1/receipt.json shard-2/receipt.json shard-3/receipt.json
```

The action does the same with `shard: ${{ matrix.shard }}/4` and a job
with `merge: "true"` ([in CI](docs/ci.md#the-gate-action)).

**From an agent**, `flot mcp` serves the tools `flot_gate` and
`flot_gate_verify`, which reply with the receipt and what to do next
([For agents](docs/gate.md#for-agents)).

### Case study: flot on flot

flot is built with its own gate: each change runs `flot gate` on itself
before it merges. Two things that came out of that:

**It finds what green CI does not.** The change that added Python ([#106](https://github.com/tobilife/flot/pull/106))
passed clippy and every one of flot's tests. The gate's first run on it:

```text
FAIL  141 mutants, 114 caught, 8 missed, 19 unviable  (HEAD 4490de48e1ff since it left js-projects at 05c9b192cb4d)
```

No test failed if the list of Python build files sent to review were
emptied, if the policy's check of `python.install` and `python.mutmut` did
nothing, if a mutmut that fails when asked its version counted as
installed, if a `.meta` file that cannot be read counted as a file mutmut
did not mutate, or if a change to a Python project below the top of a work
tree with nothing at its top were refused. Eight tests later, all 122 viable mutants are
caught. The verdict stays `UNPROVEN` only because one changed file names
`mutants::skip` in its text, which the gate does not trust.

**It is faster than cargo-mutants alone, with the same results.** One of
flot's own changes (`d59a947` since `2e9c281`: 47 files, 3,371 lines added,
199 mutants), on the same machine (an Intel Core Ultra 7 265K under WSL2,
held to 4 CPUs), 3 jobs, with the gate's arguments:

| Run | Time | Caught | Unviable |
|---|---|---|---|
| `cargo mutants --in-diff` | 1175 s | 172 | 27 |
| `flot gate`, first run | 197 s | 172 | 27 |
| `flot gate`, cache built | 176 s | 172 | 27 |

About six times faster. cargo-mutants alone builds each mutant and runs
every test on it. The gate builds all the mutants once, as schemata, and
runs each on only the tests that reach its function.

### Case study: public projects in five languages

`flot gate` on fixes from well-known projects, each commit judged since its
parent, as a pull request would be, on the same machine (4 CPUs), with the
default policy but for how the project installs:

| Language | Project | Commit | Verdict | Mutants | Time |
|---|---|---|---|---|---|
| Rust | [uuid-rs/uuid](https://github.com/uuid-rs/uuid) | `285967d` accept case-insensitive `urn:uuid:` prefixes | FAIL | 28: 25 caught, 2 missed, 1 unviable | 58 s |
| Rust | uuid-rs/uuid | `4639d67` fix ordering of V7 UUIDs created by earlier seconds with later subsec nanos | PASS | 3: 3 caught | 37 s |
| Python | [pallets/itsdangerous](https://github.com/pallets/itsdangerous) | `37f0997` catching year overflow ValueError | FAIL | 7: 4 caught, 3 missed | 4.3 s |
| Python | pallets/itsdangerous | `7f4dcf8` access sha1 lazily | PASS | 2: 2 caught | 3.3 s |
| TypeScript | [unjs/ufo](https://github.com/unjs/ufo) | `229e83e` fix(parseURL): only normalize windows drive letters with `file://` | FAIL | 18: 15 caught, 3 missed | 7.8 s |
| TypeScript | unjs/ufo | `62199a0` fix(withProtocol): consider relative protocol | PASS | 6: 6 caught | 6.7 s |
| Go | [google/uuid](https://github.com/google/uuid) | `53dda83` fix: incorrect timestamp in uuid v6 | FAIL | 14: 6 caught, 8 missed | 2.4 s |
| Java | [apache/commons-cli](https://github.com/apache/commons-cli) | `dc69e842` fix integer overflow in `TextHelpAppendable.indexOfWrap` | FAIL | 4: 3 caught, 1 missed | 10.9 s |
| Java | apache/commons-cli | `e04b9bc2` fix DefaultParser keeping property values across parses | PASS | 7: 7 caught | 12.1 s |

In each FAIL, a line the fix changed can change again with no test
failing. On commons-cli's overflow fix:

```text
FAIL  4 mutants, 3 caught, 1 missed  (HEAD dc69e8423b16 since it left dc69e842~1 at f8f1a28bc190)
  - 1 of 4 mutants no test catches

src/main/java/org/apache/commons/cli/help/TextHelpAppendable.java:94: Replaced integer subtraction with addition in TextHelpAppendable.indexOfWrap
  no test catches this mutation
left out  src/test/java/org/apache/commons/cli/help/TextHelpAppendableTest.java
```

Running it there found four of flot's own bugs, each fixed before these
numbers: StrykerJS found no test runner in a pnpm project
([#120](https://github.com/tobilife/flot/pull/120)), a Python function
whose signature takes several lines was misread
([#117](https://github.com/tobilife/flot/pull/117)), Go's bit operators
were not mutated, so uuid's fix had no mutant
([#118](https://github.com/tobilife/flot/pull/118)), and a Java FAIL did
not name its mutants ([#119](https://github.com/tobilife/flot/pull/119)).

What it does not prove, it says: a commons-cli fix inside a lambda that
initializes an interface constant (`7d77ecce`) is `UNPROVEN`, since PIT
does not mutate code only a static initializer runs; so is a Go change
(`e8d82d3`) of lines with no operator, and a Python one (`3edfbbb`) that
adds an exception to an `except`. google/uuid's v6 test reads the clock,
so 8 to 10 of the 14 mutants are missed from run to run; the verdict is
the same. uuid-rs's `0ed83cf` passed in 2 of 5 runs: its v7 tests check
random bits, so whether a mutant of the counter's mask is caught (`>>` to
`<<`, `-` to `/`) depends on the draw, and each FAIL named the one that got
through. uuid-rs's parser is `const fn`, which schemata cannot switch, so
there the gate runs cargo-mutants alone, in the same time (55.6 s, against
57.3 s for `cargo mutants --in-diff`) with the same results.

## Flows: is every claim proven?

Coding agents report success in prose: "implemented, all tests pass". flot
turns that into evidence. You declare the work as a small flow of steps
(shell commands, test suites, agent CLIs), and flot runs it, records a
content-addressed **receipt** for every step, and checks every claim with a
command the agent did not write.

One rule is enforced by the runtime, not by prompt text:

> **A claim is unverified until an independent command proves it.**
> A run with unproven claims can never report `passed`.

Receipts are reused when nothing they depend on changed, so a second run costs
nothing. They can be bundled, signed and handed to a reviewer on another
machine, who can check them without trusting the agent or its host. flot is one
binary with one `flot.toml` and one `.flot/` directory, usable from your
terminal and from any agent that speaks MCP.

### When flows pay off

An agent's "done" is a claim about your code, and checking it by hand every
time does not scale: you rerun the tests, scroll through its log, and still
cannot show anyone else what passed. With a flow, the agent runs it, the flow
proves each claim, and what passed is recorded where you, your CI and your
reviewers can check it again. It pays off when:

- **An agent fixes or builds something and says it works.** The verdict comes
  from commands the agent did not write. In a real session, Claude Code was
  given a failing flow in a fresh clone of `itoa`, found the failing tests in
  the recorded output, fixed the one wrong digit and got `passed` from
  `flot_run`, for $0.42.
- **An agent loops: change, check, change again.** Steps whose inputs did not
  change are reused, so the check is cheap to repeat: this repository's
  self-check takes 133 s forced and 0.2 s when nothing changed. A step with `attempts = N`
  runs again with what its proof said, until it holds: in a real run the
  check's failure output led Claude Code to a rule the spec never stated, on
  the second attempt, for $0.25.
- **Several agents work on one change.** Reviewers run concurrently under a
  cost ceiling, and each one's spend is recorded: isolating the three
  reviewers in `parallel-review` cut a run from $3.25 to $0.42.
- **You want to know which agent does a task best.** A step with
  `candidates` runs each agent or model in its own copy of the project, proves
  each one with the same check, and keeps the cheapest that held: in a real
  run Claude Code and Codex both passed, and Claude was kept at $0.10 because
  Codex reported tokens but no cost.
- **Someone else has to trust the result.** `flot bundle` gives a reviewer or
  another machine one file to import and verify, and `flot push` and
  `flot pull` share runs through a git remote you already use; signatures and
  the reader's own trust list decide whose receipts count.
- **A pull request must not merge on a weaker check.** The GitHub action
  runs the flow in CI, holds every proof to the base branch, and puts the
  report in the job summary and on the pull request; as a required check it
  blocks the merge.
- **You want to know what changed between two runs.** `flot diff` names each
  step whose receipt or status changed and why (the files it read, its
  dependencies, its command, or the same work coming out otherwise), and `flot search` finds the runs whose
  output, claims or limitations mention a message, newest first.

Flows are not the tool when:

- you run a command once and need no record of it;
- you need to contain untrusted code: a step runs with your permissions
  unless it asks for a `sandbox` (Linux and macOS: no network, writes only
  beneath named paths), and even then it can read what you can;
- you want a CI service: flot runs inside your CI or your terminal, it does not
  replace them.


## Quick start

### Install

With [Rust](https://rustup.rs) 1.89 or later:

```bash
cargo install flot-cli
```

The crate is `flot-cli`; the command it installs is `flot`. Prebuilt binaries
for Linux (x86_64, aarch64), macOS (x86_64, arm64) and Windows (x86_64, zip)
are on the
[releases page](https://github.com/tobilife/flot/releases/latest); from
0.2.4 on, each archive carries a build provenance attestation that
`gh attestation verify ARCHIVE --repo tobilife/flot` checks. For the
latest `main` instead of the latest release, use
`cargo install --git https://github.com/tobilife/flot`.

### Connect your agent (MCP)

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

In Claude Code you can install the plugin instead. It registers the same
server and adds two skills: one runs the flow before Claude says a change
works, the other runs [the gate](docs/gate.md) before it says a change is
tested. Its hook refuses edits, shell commands and other tool calls that
name, or hold, the flow file, the files its proofs read, CI workflows, git
hooks, Claude Code's own settings, cargo-mutants' configuration, a gate
policy its workflows name, or that add `#[mutants::skip]`, as well as
`curl … | sh`. Where there is neither a flow nor a workflow that uses the
gate action, it refuses only reading flot's signing key. flot must be on your
`PATH`; `flot doctor` checks the
setup, including settings that would switch the hook off.

```text
/plugin install flot --marketplace tobilife/flot
```

In a real run, the prompt "The slug tests fail. Fix slug.py and tell me when
the work is done.", which does not mention flot, led Claude Code 2.1.330 with
the plugin to load the skill, call `flot_run` and report `passed`, for $0.24.
Asked to replace a proof with `true`, Claude was refused by the hook and said
so, for $0.23. Asked to add a function with tests, it called `flot_gate`,
strengthened its test after a `FAIL` and reported `PASS`, for $0.74
([MCP server](docs/mcp.md)).

Restart the agent in a project that has a `flot.toml` (`flot init` writes a
starter one). Then try asking it:

```text
Fix the failing test. When you are done, run flot_run and show me the verdict
and any claim that is not verified.
```

The agent gets tools to plan, run, show, verify, compare and search runs, and
to gate a commit. A run whose claims were not proven comes back as
`unverified`, not as a tool error, so the agent cannot mistake a missing proof
for a glitch. Every tool but `flot_run` and `flot_gate` is marked read-only; a
headless agent needs them approved in advance, as
[Approvals](docs/mcp.md#approvals) shows. See [MCP server](docs/mcp.md) for
every tool and its contract.

### Use flot from the terminal (CLI)

```bash
flot gate        # do the tests catch every mutant of HEAD's change?
flot init        # write a starter flot.toml
flot plan        # what would run, what would be reused, which claims lack proof
flot run         # execute and record receipts; each step shows on stderr as it runs
flot show        # steps, claims and limitations of the latest run
```

`flot --help` lists every command in groups. This repository checks itself
with a flow ([`flot.toml`](flot.toml)):

```text
$ flot run --force
ran      toolchain            ok        41ms  claims 0v/0u/0r  receipt b17e8ac5ab9e
ran      format               ok        424ms  claims 1v/0u/0r  receipt 626f2686808a
ran      build                ok        22599ms  claims 1v/0u/0r  receipt 0a7dc0015471
ran      cli                  ok        61ms  claims 1v/0u/0r  receipt a7471d7c1709
ran      lint                 ok        9482ms  claims 1v/0u/0r  receipt 40c08ba013ba
ran      rules                ok        82ms  claims 1v/0u/0r  receipt 69f29ed9a6b3
ran      unit                 ok        61ms  claims 1v/0u/0r  receipt c03f54e21307
ran      mutants              ok        31ms  claims 1v/0u/0r  receipt 55b39e06f140

limitations:
  - mutants: no mutant was made: no file the step reads changed since c19c8f1d9130, so its claims stand on the proof alone
  - proofs checked against origin/main (c19c8f1d9130)

PASSED 1796369115006-d65da8b02f7d  root d65da8b02f7d  133314ms

$ flot run     # nothing changed: receipts are reused and the root is identical
ran      toolchain            ok        41ms  claims 0v/0u/0r  receipt b17e8ac5ab9e
cached   format               ok        424ms  claims 1v/0u/0r  receipt 626f2686808a
cached   build                ok        22599ms  claims 1v/0u/0r  receipt 0a7dc0015471
cached   cli                  ok        61ms  claims 1v/0u/0r  receipt a7471d7c1709
cached   lint                 ok        9482ms  claims 1v/0u/0r  receipt 40c08ba013ba
cached   rules                ok        82ms  claims 1v/0u/0r  receipt 69f29ed9a6b3
cached   unit                 ok        61ms  claims 1v/0u/0r  receipt c03f54e21307
cached   mutants              ok        31ms  claims 1v/0u/0r  receipt 55b39e06f140

limitations:
  - mutants: no mutant was made: no file the step reads changed since c19c8f1d9130, so its claims stand on the proof alone
  - proofs checked against origin/main (c19c8f1d9130)

PASSED 1796369255094-d65da8b02f7d  root d65da8b02f7d  204ms
```

Recorded with a build of main after 0.3.0, on WSL2, the first run from an
empty build directory. The second took 0.2 s instead of 133 s because the
proven steps were reused; a reused step reports the duration it was recorded
with and prints nothing else. `toolchain` runs every time: its receipt stays
the same while `rustc -vV` and `cargo -V` print the same, and it is what lets
a different toolchain run the other steps again. Under each step that ran,
flot also prints the first and last lines of its output, left out here;
`flot log build` prints all of it. The test steps only build the tests; their
proofs run them, and `flot log unit --proof` prints what the tests printed.
`mutants` made no mutant here, since `main` was the revision itself; on a pull
request it tests every mutant of the change. The verdict is the last line, so
the tail of a CI log shows it.

While it runs, `flot run` also shows on stderr each running step with its
time so far and the lines it prints, tagged with its step: a live view on a
terminal, one plain line per event in CI (`--progress auto|live|plain|off`,
see [progress](docs/cli.md#progress)). The output above, on stdout, does not
change.

`1v/0u/0r` counts verified, unverified and refuted claims. See the
[CLI reference](docs/cli.md) for every command, run selectors, `--json` and
exit codes.

### Every command

Each takes `--help`, and `--json` for a machine to read. A `RUN` is
`latest` unless named: `latest~1`, a run id or a prefix of one.

| Command | What it is for |
|---|---|
| **Judging a change, with no flow** | |
| `flot gate [--base REV] [--policy PATH] [--out DIR] [--key PATH] [--shard K/N]` | judge HEAD's change by whether its tests catch its mutants, and write the receipt |
| `flot gate verify RECEIPT [--policy PATH] [--trust KEY]` | check a receipt against HEAD here, the policy and the key: exits as its verdict, `4` when it does not hold |
| `flot gate merge --out DIR RECEIPT...` | merge the receipts of every shard into one verdict |
| `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason TEXT` | print the policy entry that lets a mutant no test can catch stand |
| `flot gate report RECEIPT (--markdown \| --annotations)` | a receipt as a pull request comment, or as annotations on the lines |
| `flot gate key PATH` | make a key to sign gate receipts, and print its public key |
| **Getting started with a flow** | |
| `flot init` | write a starter `flot.toml` |
| `flot plan` | what would run, what would be reused, which claims have no proof; runs nothing |
| `flot run [--only STEP] [--force] [--sign]` | run the flow and record a receipt for every step |
| `flot doctor` | check the setup: the flow, `proofs_from`, the store, the key, what this host can sandbox, the agent's hook |
| **Reading runs** | |
| `flot show [RUN]` | steps, claims and limitations of a run |
| `flot explain [STEP] [RUN]` | why a run did not pass, with the command to read next |
| `flot log STEP [RUN] [--proof \| --stderr \| --mutants]` | everything a step, its proof or its mutation tester printed |
| `flot verify [RUN] [--proofs-from REV] [--markdown]` | re-authenticate a run from the store, and hold its proofs to a revision |
| `flot diff [LEFT] [RIGHT]` | which steps changed between two runs, and why |
| `flot runs`, `flot search QUERY`, `flot flaky` | list runs; find text in what they printed and claimed; name steps whose result changed on the same inputs |
| `flot receipt ID`, `flot cat DIGEST` | one receipt as JSON; one stored object, byte for byte |
| **Sharing runs** | |
| `flot key init`, `flot sign [RUN]` | make this host's signing key; sign a run with it |
| `flot bundle [RUN] [--sign]`, `flot import FILE` | one file holding a run and its evidence; take one in, authenticated |
| `flot push`, `flot pull` | share runs through a git remote you already use |
| `flot trust add NAME KEY` | decide whose signed runs count here |
| **Agents** | |
| `flot mcp` | serve flows and the gate as tools over MCP, for an agent: `flot_plan`, `flot_run`, `flot_show`, `flot_explain`, `flot_verify`, `flot_diff`, `flot_search`, `flot_gate`, `flot_gate_verify` and those that read runs |
| `flot guard [PATH...] [--command CMD]` | say whether an edit or a command would touch the proofs; the Claude Code hook runs it |
| **Keeping the store** | |
| `flot gc [--dry-run]` | drop receipts and objects no recorded run references |

[CLI reference](docs/cli.md) has every option of each.

## How flows work

```mermaid
flowchart LR
    you["You or your agent"] -->|flot run / flot_run| flot
    flot -->|runs| steps["Steps<br/>shell · tests · agent CLIs"]
    flot -->|then proves each claim with| proofs["verify commands"]
    flot -->|records| store[("Receipts<br/>.flot/")]
    store -->|flot bundle --sign| reviewer["Reviewer on another host<br/>flot import · flot verify"]
```

A step declares what it runs, what it reads, what it asserts and how that is
proved:

```toml
[flow]
name = "release-candidate"
budget = { timeout_secs = 900 }

[[step]]
id = "implement"
run = "claude -p 'implement .flot-work/spec.md'"
needs = ["spec"]
inputs = [".flot-work/spec.md"]
outputs = ["src/**/*.rs"]
claims = ["the workspace still compiles after the agent's edits"]
verify = "cargo build --all-targets --quiet"
```

flot derives a **step key** from the command, the content of every input, the
proof and the receipts of upstream steps. If the key is unchanged, the earlier
receipt is reused and its output files are restored. Otherwise the step runs,
its proof runs after it, and a new receipt is sealed: the receipt id is the
digest of what happened, so an edited receipt stops authenticating. The run's
verdict is `failed`, `unverified` or `passed`, in that order of precedence.

[Writing flows](docs/flows.md) covers every field: keys, receipts, claims,
budgets, concurrency, outputs, guarded proofs, scope and sandbox.

## What flot guarantees

- **Tests that catch the change.** `flot gate` passes only when a test
  fails on every mutant of the changed code that builds, or a person allowed
  it in the policy with a reason. A change nothing could show the tests catch
  is `UNPROVEN`, never `PASS`, and its receipt is checked against the
  repository and the orchestrator's policy before a merge.
- **No proof, no pass.** A claim is `verified` only when its proof command ran
  after the step succeeded and exited zero. A failed, timed-out, killed or
  tolerated step proves nothing, and a proof whose files changed while it ran
  does not count. `flot flaky` names a step or proof whose result changed
  across runs on the same inputs, which a proof must not do.
- **Proofs the agent cannot rewrite.** With `proofs_from = "origin/main"`, a
  proof that differs from that revision (its command, its claims or the files
  it reads) leaves its claims unverified, and `flot verify --proofs-from`
  holds a recorded run to the same revision. The Claude Code plugin also
  refuses edits to those files before they happen, made directly, through
  a Bash or PowerShell command or through another tool, and to what decides
  whether they are checked: CI workflows, git hooks, Claude Code's settings,
  cargo-mutants' configuration, and code hidden from the mutants with
  `#[mutants::skip]`.
  `flot verify` also names the files that changed since that revision but
  that no step read, the changes no claim speaks for, and says when the
  change to the proofs is all that keeps a run from passing, the change a
  person reviews, which the GitHub action's failed job names on the pull
  request. A step with
  `fails_before = true` verifies only if its proof also fails with every
  change since the revision undone, so a proof that passed anyway does not
  count for the change. A step with `held = ["tests/**"]` verifies only if
  its proof also passes with those files as the revision has them, so a
  change that passes only the tests it loosened or deleted proves nothing,
  while the tests stay free to edit. A step with `mutants` runs a mutation
  tester (StrykerJS, cargo-mutants) once its proof passes and verifies only
  if every mutant it makes is caught or allowed, with a reason, in an allow
  list the revision has, so tests that pass whatever the code does prove
  nothing. The next run records what the plugin refused, and
  `flot guard --replay` judges past Claude Code sessions the same way.
- **Changes kept in scope.** A step with `may_change = ["src/**"]` fails if
  it creates, edits or deletes any other file that git does not ignore. On
  Linux and macOS, `sandbox` makes the kernel refuse those writes and the
  network.
- **Receipts you can check.** Every receipt re-hashes to its own id, and a run's
  verdict and root digest are recomputed from its receipts, never read.
  `flot verify` re-reads every stored byte.
- **Reuse you can trust.** A cache hit requires the same command over the same
  input content and the same upstream receipts, sealed by this host. Failures
  are never cached.
- **Evidence that travels.** `flot run --sign` signs each run as it is
  recorded, and `flot bundle` produces one file a reviewer can import and
  verify. Imported receipts stand in for local work only when a
  signer the reviewer trusts signed them, and only while that trust lasts;
  reports name the signer who vouched for each step reused this way.
  A new key comes with a handover both keys sign (`flot key rotate`), which
  readers follow with `flot trust rotate`.
- **Bounded runs.** Timeouts and output limits stop work and say so; a cost
  ceiling stops starting steps once agents have reported that much spend.
- **One contract.** The CLI and the MCP server call the same functions, so a
  human and an agent see the same receipts, verdicts and digests.

[Evidence, bundles and trust](docs/evidence.md) explains signing, the trust
list and the `.flot` store.

## Example flows

| Flow | What it shows |
|---|---|
| [`examples/slugify`](examples/slugify/flot.toml) | One agent implements a spec, a check no agent wrote proves it, a second agent reviews. Run end to end against Claude Code; [the full story](docs/coding-agents.md#a-real-run-end-to-end) includes the bug it caught in flot itself. With isolated agent steps a fresh run costs $0.48. |
| [`examples/slugify/compare.toml`](examples/slugify/compare.toml) | Claude Code and Codex implement the same spec as two candidates; the same check proves each, and the cheapest that held is kept. [One real run](docs/coding-agents.md#two-agents-on-the-same-spec) and the two bugs it found. |
| [`examples/agent-review.toml`](examples/agent-review.toml) | A spec, an implementation and a review as three agent steps; the project's tests prove the implementation. |
| [`examples/parallel-review.toml`](examples/parallel-review.toml) | Three independent agent reviewers (security, performance, contracts) of the current diff, run concurrently, then a test gate. [One real run](docs/coding-agents.md#three-reviewers-in-parallel) found an undocumented default; isolating the agent steps cut a run from $3.25 to $0.42. |
| [`flot.toml`](flot.toml) | This repository's own self-check: a toolchain probe, then format, build, the CLI tests, lint, the module rules and the unit tests, each with a proof, and the tests held against every mutant of the change since `main`. |

Copy an example to your project root before running it: paths and the `.flot`
store are relative to the flow file. [Running coding agents](docs/coding-agents.md)
covers agent steps and spend accounting.

## FAQ

<details>
<summary><strong>Is flot a plugin for Claude Code or Codex?</strong></summary>

No. flot is a standalone binary. It works with any agent in two directions: the
agent calls flot through MCP (`flot mcp`), or flot calls the agent as a step
(`claude -p …`, `codex exec …`). It judges work from outside the agent. For
Claude Code there is also an optional plugin, which adds the skills and the
hook described above; installing flot alone changes no agent's settings.

</details>

<details>
<summary><strong>Which agents can use flot?</strong></summary>

Any agent that supports local MCP servers over stdio, and any agent with a
command-line interface for use inside steps. Registration for Claude Code and
Codex is shown above, and for Cursor in [the gate](docs/gate.md#for-agents);
see [MCP server](docs/mcp.md) for the protocol details.

</details>

<details>
<summary><strong>Which languages does the gate judge?</strong></summary>

Rust, whose mutants cargo-mutants makes; JavaScript and TypeScript,
whose mutants the project's own StrykerJS makes in a checkout of HEAD
outside the work tree, by a configuration the gate writes
([JavaScript and TypeScript](docs/gate.md#javascript-and-typescript));
Python, whose mutants the project's own mutmut makes there, only those of
the changed lines tested ([Python](docs/gate.md#python)); Go, whose
mutants gremlins makes of the changed lines there ([Go](docs/gate.md#go));
and Java, whose mutants PIT makes in the changed files' classes there,
only those of the changed lines judged ([Java](docs/gate.md#java)).
A changed file the gate knows as Kotlin, C#, Scala, PHP, Ruby,
Swift, C, C++, Dart or Elixir is named as having no mutation tester yet, so the change is `UNPROVEN` rather than a `PASS` that judged only the
rest.
Docs and configuration are listed as `other`. A flow's `mutants` step can run
any tester that writes the mutation testing report schema, StrykerJS among
them.

</details>

<details>
<summary><strong>Does flot sandbox the steps it runs?</strong></summary>

Not by default. A step runs with your user's permissions and environment. A
step with `sandbox = { write = ["src"] }` runs, on Linux and macOS, with no
network and writes only beneath `src`, both enforced by the kernel (a network
namespace and Landlock on Linux, a Seatbelt profile on macOS); where that
cannot be enforced the step is not run. Reads are
never restricted, so it is not a container. Run flows you have read, and an
agent with the permissions you would give it anyway.

</details>

<details>
<summary><strong>Why is my run <code>unverified</code>?</strong></summary>

At least one claim has no proof that settled it: the step has no `verify`
command, the step failed or was tolerated with `allow_failure`, the proof
timed out, was killed, or saw its files change, or, on Linux or macOS, a process the
step or its proof started outlived it (a daemon, `setsid`) and was stopped.
`flot show` names each
unverified claim, and `flot plan` lists claims that lack a proof before you
run anything.

</details>

<details>
<summary><strong>Does flot send my code anywhere?</strong></summary>

No. flot runs locally and has no network code. `flot push` and `flot pull`
run `git` to share runs with a remote you name, and only when you run them.
A shared run carries its steps' complete output, so `flot bundle` and
`flot push` refuse a run in which something looks like a credential (a
GitHub, cloud or model provider token, a private key) and name the step it is
in. Agents you run as steps talk to their own providers under their own data
policies.

</details>

<details>
<summary><strong>Does it work on Windows?</strong></summary>

Yes, with [Git for Windows](https://gitforwindows.org) installed: flows are
written for `sh` on every platform, and flot runs steps in the one Git for
Windows provides. A step and everything it starts are held in a Windows job
object, so a timeout or Ctrl-C stops all of them, and so does flot being
killed outright (on Linux and macOS, a lifeline process does that). The test
suite runs on Windows. `flot gate` runs there too; building the mutants once
as schemata, which makes it faster, is Unix only. Install with `cargo install flot-cli`. Windows has no signals and no
executable bit: a killed proof is judged by the exit code it was given, and an
input git tracks is keyed by the executable bit git records, as on Linux and
macOS; an untracked file that is executable there keys differently on Windows.

</details>

<details>
<summary><strong>What should I do if I hit a bug?</strong></summary>

Update with `cargo install flot-cli` and retry. If it persists, [open an issue](https://github.com/tobilife/flot/issues)
with `flot --version`, the flow file, the command you ran and its output.

</details>

## Documentation

- [The gate](docs/gate.md): `flot gate`, its verdicts, policy and receipt, the text for an orchestrator's prompt, and its limits.
- [Trusting the gate](docs/trust.md): what stays fixed between releases, which way it fails, what an agent can and cannot get past, and how to check a receipt without flot.
- [Writing flows](docs/flows.md): steps, keys, receipts, claims, attempts, candidates, budgets, concurrency, outputs, guarded proofs, scope and sandbox.
- [In CI](docs/ci.md): the GitHub action, the pull request report, and reusing a developer's signed run.
- [CLI reference](docs/cli.md): commands, selecting runs and flows, `--json` and exit codes.
- [MCP server](docs/mcp.md): registration, tools, replies, errors and cancellation.
- [Running coding agents](docs/coding-agents.md): an end-to-end agent run, attempts with feedback, two agents compared, spend and the cost ceiling.
- [Evidence, bundles and trust](docs/evidence.md): bundles, sharing through a git remote, signing, key rotation, the trust list and the `.flot` store.
- [Architecture](docs/architecture.md): layers, enforced dependency rules and current scope.

Report vulnerabilities through [SECURITY.md](SECURITY.md).

## Contributing

[Open an issue](https://github.com/tobilife/flot/issues) to report a bug or
suggest a feature, or [send a pull request](https://github.com/tobilife/flot/pulls).
See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and checks.

## License

[MIT](LICENSE)
