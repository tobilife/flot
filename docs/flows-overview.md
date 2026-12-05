# Flows

Flows are the other half of flot, separate from [`flot gate`](gate.md): the
gate needs no flow, and a flow needs no gate. They have formats of their
own, which [Trusting the gate](trust.md) does not cover.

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

## When flows pay off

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

## Running a flow

```bash
flot gate        # do the tests catch every mutant of HEAD's change?
flot init        # write a starter flot.toml
flot plan        # what would run, what would be reused, which claims lack proof
flot run         # execute and record receipts; each step shows on stderr as it runs
flot show        # steps, claims and limitations of the latest run
```

`flot --help` lists every command in groups. This repository checks itself
with a flow ([`flot.toml`](../flot.toml)):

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
see [progress](cli.md#progress)). The output above, on stdout, does not
change.

`1v/0u/0r` counts verified, unverified and refuted claims. See the
[CLI reference](cli.md) for every command, run selectors, `--json` and
exit codes.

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

[Writing flows](flows.md) covers every field: keys, receipts, claims,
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

[Evidence, bundles and trust](evidence.md) explains signing, the trust
list and the `.flot` store.

## Example flows

| Flow | What it shows |
|---|---|
| [`examples/slugify`](../examples/slugify/flot.toml) | One agent implements a spec, a check no agent wrote proves it, a second agent reviews. Run end to end against Claude Code; [the full story](coding-agents.md#a-real-run-end-to-end) includes the bug it caught in flot itself. With isolated agent steps a fresh run costs $0.48. |
| [`examples/slugify/compare.toml`](../examples/slugify/compare.toml) | Claude Code and Codex implement the same spec as two candidates; the same check proves each, and the cheapest that held is kept. [One real run](coding-agents.md#two-agents-on-the-same-spec) and the two bugs it found. |
| [`examples/agent-review.toml`](../examples/agent-review.toml) | A spec, an implementation and a review as three agent steps; the project's tests prove the implementation. |
| [`examples/parallel-review.toml`](../examples/parallel-review.toml) | Three independent agent reviewers (security, performance, contracts) of the current diff, run concurrently, then a test gate. [One real run](coding-agents.md#three-reviewers-in-parallel) found an undocumented default; isolating the agent steps cut a run from $3.25 to $0.42. |
| [`flot.toml`](../flot.toml) | This repository's own self-check: a toolchain probe, then format, build, the CLI tests, lint, the module rules and the unit tests, each with a proof, and the tests held against every mutant of the change since `main`. |

Copy an example to your project root before running it: paths and the `.flot`
store are relative to the flow file. [Running coding agents](coding-agents.md)
covers agent steps and spend accounting.

## FAQ

<details>
<summary><strong>Is flot a plugin for Claude Code or Codex?</strong></summary>

No. flot is a standalone binary. It works with any agent in two directions: the
agent calls flot through MCP (`flot mcp`), or flot calls the agent as a step
(`claude -p …`, `codex exec …`). It judges work from outside the agent. For
Claude Code there is also an optional plugin, which adds the skills and the
hook the [README](../README.md#for-agents) describes; installing flot alone
changes no agent's settings.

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
