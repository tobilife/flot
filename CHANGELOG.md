# Changelog

## Unreleased

On the schemata, the tests run unmutated one test binary at a time, the
one of the fewest tests first, and the mutants each reached are tried on it
right after; the next binary runs only for the mutants left. When one
binary's tests catch every mutant, the others never run, and a test of
theirs that fails is not run, nor told, as #158 has it for the tests near
the change: the gate judges mutants, and the tests are the test step's to
run. `rust.timeout_secs` bounds the runs unmutated of all the binaries
together, as before. On this repository, with the cache warm on 4 CPUs, a
one-line change to a file with no tests of its own took 9.9 s instead of
34.2 s, with the same verdict and the same mutants caught: the CLI's
binary caught them, and the library's 745 tests no longer ran (#167).
On GitHub's runners, with the gate's cache from main, the same change
took the gate 32 s instead of 94 s on 0.7.5 (#169 against #163), and a
one-line change to a file with tests of its own 15 s (#168).

On the schemata, the mutants that would run a test binary whole, as those
of a function only a thread or a process no test is named for reached, are
tried first as the tests reached them, for as long as all the tests took
unmutated and 2 s at least; only what that does not catch has the binary's
tests run alone. On this repository, with the cache warm on 4 CPUs, a
one-line change to a file with no tests of its own took 34.7 s instead of
65.9 s, with the same verdict and the same mutants caught: its 946 tests no
longer ran alone (#166).

On GitHub's runners, with the gate's cache from main, a one-line Rust
change in flot takes the gate 20 s on 0.7.5 in a file with tests of its
own, whose tests near the change catch its mutants (#162), and 94 s in a
file with none, where the whole of the tests still runs (#163; #146
measured 88 s for the same change on 0.7.1).

## 0.7.5

On the schemata, the tests of the modules a change's mutants are in run
first, unmutated and then on each mutant they reach; the whole of the tests
runs, unmutated and on the mutants, only for those they did not catch. In a
large crate the whole of the tests is most of the gate's time: on this
repository, with the cache warm on 4 CPUs, a one-line change to a file
with tests of its own took 3.0 s instead of 33.6 s. When those tests catch
every mutant, a test elsewhere that fails is no longer run by the gate.

PIT runs again with its filter of static initializers off only for a
changed Java file whose changed lines are in its class's static
initializer or a lambda it makes, as `javap -p -l` reads them; 0.7.4 ran it
for every changed file with no mutant on its changed lines. On the 20
commons-cli changes of the study of public changes, 6 run it instead of
13, with the same verdicts, in 237 s instead of 301 s; the slowest took
30 s instead of 57 s.

A change whose Java classes PIT makes no mutant of at all, as an interface
of only declarations, is `UNPROVEN`, no longer an `ERROR`: PIT writes no
report then, which the gate took for PIT failing.

## 0.7.4

A mutant in code a `cfg` leaves out of `cargo test` here, in a file it
compiles, is no longer missed: no test here can reach it. That is code
behind a `#[cfg]` on a function, a module (as
`#[cfg(target_feature = "avx2")]`), a statement, a block, a `match` arm or
a field, code in a file a `#![cfg]` at its top leaves out, and code
`if cfg!(..)` never runs. When the schemata leave mutants no test caught,
the gate reads which `cfg`s hold at each from its file, adds to the file an
unused `macro_rules!` behind each set, runs `cargo check --all-targets`,
and reads which the compiler warned of. Those mutants are not tested, and
their file is unproven, naming their lines; when no `cfg` holds at any,
nothing is checked. Found on seanmonstar/httparse `a51172d`, a `FAIL` of 4
such mutants in the study of public changes, now `UNPROVEN`, in 18 s
instead of 50 s, the check taking 4.4 s; uuid-rs/uuid `24483df`, with no
such mutant, runs no check.

A changed Java file PIT made no mutant of on its changed lines is run
again by PIT with its filter of static initializers (`FSTATI`) off. That
filter leaves out a lambda kept in a static field of the project's own
type, as commons-cli's `Converter`s, though tests run it as any other. Of
the mutants of the changed lines, one a test caught, or no test ran, is
judged as ever; one the tests ran and did not catch proves nothing, as it
may be of code that ran once as the class was initialized, before it was
put in, and its file is unproven, naming its lines. Run again, 2 of the 4
commons-cli changes to `Converter.java` that the study of public changes
found `UNPROVEN` are `PASS`, and a third names its 5 caught mutants and 3
unproven lines. PIT's `SURVIVED` and `NO_COVERAGE` are told apart where
they were not.

## 0.7.3

[Case studies](docs/case-studies.md#100-merged-changes-as-they-came) adds
a pre-registered study: the gate on the last 20 changes each language's
projects merged, 100 in all, as they came: 22 `PASS`, 21 `FAIL`, 46
`UNPROVEN`, 11 `ERROR`, the `ERROR`s flot's, fixed in #150 and #151. Its
method, sample, policies, per-run results and script are in
`docs/study/public-changes`. The READMEs' table of what is supported names
it.

The checkout of HEAD the testers but cargo-mutants run in is a clone that
shares the repository's objects (`git clone --shared`), where it was the
files of `git archive`: a project whose version comes from git, as with
setuptools-scm or hatch-vcs, failed to install there, so the gate said
`ERROR` on every change to it. Found on python-humanize/humanize, all 10 of
whose changes in the study of public projects it refused. The clone, like
the archive, writes nothing to the work tree's repository.

A StrykerJS report is read when a test's message in it holds half a UTF-16
surrogate pair alone, as one that prints a string a mutant broke does:
JavaScript writes it as an escape (`\udbae`) no UTF-8 string can hold, and
the gate refused the whole report as not JSON, an `ERROR`. Such an escape
now reads as the replacement character, U+FFFD. Found on unjs/ufo `0181677`.

## 0.7.2

The README says what the action does with `UNPROVEN` by default: it passes
the job with a warning, and `fail-on` blocks it. [In CI](docs/ci.md) shows
how to pin the action to the commit of a release's tag, which also fixes the
flot it installs, and how Dependabot keeps that pin up to date. A one-line
Rust change in flot now takes the gate 88 s on GitHub's runners, measured
again (#146) once the schemata ran tests as many at once as libtest does;
it took 108 s.

A gate stopped by its budget while cargo-mutants runs no longer leaves a
copy of the work tree in the system's directory for temporary files on
Windows now and then: removing the gate's own directories is tried again for
up to 5 s, as a file a stopped process had open stays open a moment. Nor
does a step on Windows now and then say it left processes running when all
it started had exited: a process that has just exited stays counted in the
step's job object a moment, so once the step's shell has ended the job is
counted again for up to 200 ms while it shows others.

The schemata run a binary's tests as many at once as libtest runs them in
it, `RUST_TEST_THREADS` from cargo's `[env]` or the environment, where they
ran one a core: the tests run alone, unmutated, and each mutant's tests,
with the binary's threads shared among the mutants run at once. A project
whose tests mostly wait sets it above its cores, as this one does (16); one
that needs its tests one at a time (`1`) now has them so in the gate too,
where they ran several at once. On 4 cores, the gate on a change of 12 Rust
files (`2489d22`, 25 mutants) took 75 s instead of 130 s, with the same
verdict and the same mutants caught: its tests alone 28 s instead of 48 s,
its mutants 12 s instead of 44 s.

The crate's description, keywords and `flot --help` lead with the gate, as
the README does.

flot's own tests no longer fail now and then on a process another test left
(#141). A push to a repository on disk starts `git receive-pack`, which
detached `git maintenance run --auto`: the variables that turned maintenance
off for the tests' gits do not reach it, as git clears them for the
repository pushed to. Found on CI by having the escape sweep name what it
charged. Each repository a test makes now starts from a template whose
configuration turns maintenance off. [Flows](docs/flows.md) says the same
for a step whose tests push to a repository on disk.

## 0.7.1

The README is about the gate, in about a quarter of its length: what it
does, installing and running it, reading the result, why not run a mutation
tester directly and when that is enough, which languages and platforms are
tested how, its limits, adopting it, and agents. Flows, the case studies and
the list of commands moved to [Flows](docs/flows-overview.md),
[Case studies](docs/case-studies.md) and the [CLI reference](docs/cli.md).
The README is now in Japanese too ([日本語](docs/readme/README_ja.md)), and
its platform badge no longer links to a section that is gone.

[In CI](docs/ci.md) says how to adopt the gate in steps: report only with
`fail-on: none`, which fails the job on no verdict, then what to watch for a
few weeks, then block; and what the gate costs, measured on pull requests
from a change only to docs (about 1 s) to 199 mutants (197 s), where the time
goes, what a budget that runs out comes to, and how to keep the gate's cache
in an agent's loop and in CI. flot's own CI now keeps that cache from main:
on a one-line change the schemata built in 13 s, against 41 s from nothing.

[Trusting the gate](docs/trust.md) says what stays fixed from one release to
the next (verdicts and exit codes, the receipt's format, the policy's keys,
the commands and the action's inputs) and that a release changing any of
them moves the minor version and says **Breaking**; which way the gate
fails on what it cannot judge, and the five ways part of a change can pass
untested; what an agent can and cannot get past, the workflow that runs the
gate among the latter; and how to check a receipt's digest and signature
without flot, with a test vector a test holds the receipt's bytes to. Two
property tests back it: no verdict passes a change with a file the gate
cannot judge, and no file is left out as tests unless its path says so.

The gate's schemata judge a mutant whose `Default::default()` is of a type
that has no default unviable themselves: the compiler refuses it there as it
would built alone, and cargo-mutants, left only such mutants, built and
tested the tree unmutated and then each of them, for nothing. Gating flot's
own #129, 25 mutants of which 4 such, took 235 s on 4 cores with no cache,
75 s of it cargo-mutants'; it now takes 154 s, the verdict the same.

## 0.7.0

`docs/agents.md` is now `docs/coding-agents.md`: on a case-insensitive file
system it was the same file as `docs/AGENTS.md`, which coding agents load as
their instructions. A test refuses any other file of such a name.

The gate's schemata run the test binaries with the `[env]` of cargo's
configuration, as `cargo test` does: a test that read a variable only
`.cargo/config.toml` sets failed unmutated on the schemata, which sent every
mutant to cargo-mutants, far slower. flot's own tests did, once
`.cargo/config.toml` turned git's maintenance off for them and a test
checked it: 29 mutants ran past the 1080 s budget in CI, where on the
schemata they took 213 s on a 4-core machine.

A flow's `[step.mutants]` whose report is a `flot gate` receipt that tells
the code that changed changed only in moved lines, comments, layout or
tests, with no other code changed, leaves its claims standing on the proof
alone, as a change only to docs or a lock file does, with the limitation
`no mutant was made: the code that changed since <commit> (…) changed only
in moved lines, comments, layout or tests`. A change that only adds a test
no longer leaves the run unverified. Other reports, which do not tell such a
change from one to code no mutant is made of, still leave it unverified.

A flow's `[step.mutants]` reads a `flot gate` receipt as its report, besides
the mutation testing report schema and cargo-mutants' `outcomes.json`:
missed counts as survived, timed out and out of memory as such, unviable as
untested, and a receipt of a change the gate could not prove whole, a file
no mutant can prove or mutants its budget left untested, verifies nothing,
saying which. flot's own `mutants` step now runs `flot gate` on the change
since the proofs' commit, by a policy the proof writes (a budget of 1080 s
within the step's 1200 s, test functions not mutated, build files not held
for review), so the schemata find most of what the tests catch before
cargo-mutants tests the rest; its `list` estimate is gone, the gate's budget
bounding the run instead. CI's `action` job checks out the whole history,
which the gate needs to find where HEAD left main.

A count of one reads in the singular wherever flot says it: the gate's
summary (`PASS  1 mutant, 1 caught`), its reasons ("1 of 1 mutant no test
catches", "1 changed file no mutant can prove", "the one mutant made of the
change did not build"), its next steps, `schemata.log`, the mutation
estimate's refusal, a shard merge's refusal, and `flot runs` (`1 step`); a
gate receipt whose budget left one mutant untested says "1 mutant its
budget left untested".

A process that left its step's process group is named in the limitation by
the program it ran, beside its pid: "was stopped (`sh`, pid 2638031)". The
pid alone, of a process already stopped, told nothing of what to look for.

`flot gate` no longer says the tests miss the mutants of a Rust file a `cfg`
leaves out of `cargo test` here, such as `#[cfg(target_os = "macos")] mod
macos;` on Linux. The schemata's build tells which files it compiled, from
the dep-info rustc writes; such a file's mutants are not tested, which saves
cargo-mutants a build and a test run for each, and the file is unproven:
"`cargo test` does not build it here: a `cfg` leaves it out on this platform
or with the policy's features, so no test here runs its code; gate it where
it is built". Gating flot's own change to its macOS escape code on Linux
said FAIL, 8 mutants missed, all in `macos.rs`, in 573 s; it now says
UNPROVEN, naming `macos.rs`, in 349 s.

## 0.6.0

`flot gate` judges Go with gremlins: a changed `.go` file is judged in the
nearest directory above it with a `go.mod`, in a checkout of HEAD outside
the work tree, and only the mutants of its changed lines are tested, the
tests run unmutated first for their coverage. gremlins mutates the lines a
git diff adds, so the gate gives it a commit of each changed file without
its changed lines. A mutant reads as `replace >= with > in IsAdult`. The
policy's `go.gremlins` names how to run gremlins (`gremlins`); `go.mod`,
`go.sum`, `go.work` and gremlins' own configuration are for review. Go is
sharded by runs of changed lines, as JavaScript and TypeScript are.

`flot gate` judges Java with PIT: a changed `.java` file is judged in the
nearest directory above it with a `pom.xml`, in a checkout of HEAD outside
the work tree, where the gate adds a profile to the POM that runs PIT's
Maven plugin on the changed files' classes, its settings over any of the
project's own; the mutants of the changed lines are judged. A mutant reads
as `changed conditional boundary in Age.isAdult`. The policy's
`java.maven` names how to run Maven (`mvn`), `java.pitest` and
`java.junit5` the versions of PIT's plugins (`1.30.2`, `1.2.3`); Maven's
and Gradle's build files are for review. Java is sharded by runs of
changed lines.

The gate has gremlins mutate Go's bitwise operators, their assignments and
plain assignments as well, every mutator it has: on google/uuid, a fix to
the v6 timestamp, all bit shifts and masks, had no mutant before and was
unproven; it now fails, 8 to 10 of its 14 mutants missed (which, as uuid's
v6 test reads the clock, varies from run to run).

A Python mutant mutmut made past a signature that takes more than one line,
or in the `def` line itself, as in a default, is judged. Before, the gate
read only a function's lines up to the end of its signature, and refused
such a mutant as the same as the code it mutates: on pallets/itsdangerous,
commits that changed `TimestampSigner.unsign` were an ERROR.

A Java mutant no test caught is named: in `flot gate`'s output, with what
to do next, in the pull request comment and as an annotation on its line.
Before, only a mutant with a diff was, and PIT gives none, so a FAIL of
Java named none of the mutants it failed on.

`flot gate` judges a JavaScript or TypeScript project installed with pnpm.
StrykerJS looks for its plugins beside its own package, which pnpm keeps
apart from them, so it found no test runner ("Cannot find TestRunner
plugin"); the gate now names each plugin in the project's `node_modules`.
On unjs/ufo, three fixes are judged: one passes, two fail with mutants
their tests miss.

A Rust file that names `#[mutants::skip]` only in a comment or a string,
as one that explains the attribute, is judged: only the attribute in code
makes a change to it unproven. Before, any mention did.

When cargo-mutants, listing the files or the mutants of a Rust change,
ran past the gate's budget, the gate said cargo-mutants had failed; it now
says the gate ran past its budget, while cargo-mutants listed them.

## 0.5.0

`flot gate` judges Python with the project's own mutmut, JavaScript and
TypeScript in workspaces and past the budget, and every language in
shards; it runs about six times faster than cargo-mutants alone on flot's
own change of 199 mutants, and cargo-nextest can run its tests.

`flot gate --shard k/n` judges JavaScript, TypeScript and Python too:
Python by every `n`th mutant mutmut lists of the changed lines, across the
projects in turn, and JavaScript and TypeScript, whose mutants StrykerJS
lists only as it tests them, by every `n`th run of changed lines. A shard's
`planned` counts the mutants of Rust and Python, and `flot gate merge`
checks that many against them; `planned_digest` covers the runs of
JavaScript and TypeScript as well.

`rust.nextest = true` in the gate's policy has cargo-mutants run the
tests with cargo-nextest (`--test-tool=nextest`); the receipt's `engines`
names its version. On flot's own `d59a947` since `2e9c281` (199 mutants, 4
CPUs, 3 jobs), cargo-mutants alone took 1175 s with `cargo test` and 722 s
with cargo-nextest, the same results; the gate, whose schemata run the test
binaries themselves, 197 s.

`flot gate` judges Python with the project's own mutmut, 3.10 or later: a
changed `.py` file is judged in the nearest directory above it with a
`pyproject.toml`, `setup.py` or `setup.cfg`, installed in a checkout of
HEAD (`uv sync`, the policy's `python.install`), and only the mutants of
its changed lines are tested, each in a forked process running only the
tests that reach its function. A mutant reads as the change it makes,
`replace return age >= ADULT with return age > ADULT in is_adult`. Past the
budget the gate judges what mutmut tested; a changed file mutmut does not
mutate is unproven. Python's build files (`pyproject.toml`, `setup.py`,
`setup.cfg`, `conftest.py`, the lockfiles and the like) are for review.

In a package of a workspace, StrykerJS installed at the top was not found
by npm 10's `npx`, which Node 22 has: the gate said it was not installed.
The gate runs the `stryker` of the nearest `node_modules/.bin` from the
package up, as Node finds a package.

On Linux, a process that had left its process group and was already ending
when flot looked, as a large process killed with its group stays for a while
(some 50 ms for 3 GB), was charged to every step running as one that had
dropped its environment, which left their claims unverified. It is now taken
as one that has ended. This is what made a test of flot's own fail now
and then.

The gate is about twice as fast on a change whose code tests reach through
threads or processes they start, as a CLI's tests running its binary: such
a function was reached by no test by name, so each of its mutants ran the
whole test binary. Now, when two mutants or more would, each test of that
binary first runs alone, unmutated, tracing what it started into a
directory of its own, and a mutant runs on the tests that reached its
function. On flot's own `d59a947` since `2e9c281` (199 mutants, 4 cores):
340 s to 196 s from nothing, 318 s to 177 s with the cache built, the same
results.

JavaScript and TypeScript in a workspace are judged: a changed file is
judged in the nearest package above it whose `package.json` names
`@stryker-mutator/core`, else the nearest with a `package.json`, and each
is installed once, from the nearest directory with a lockfile. A file with
no `package.json` above it is unproven; before, only a `package.json` at the
top of the work tree counted. And a budget that runs out while StrykerJS
tests is no longer an `ERROR`: the gate has StrykerJS write each event as
it comes and judges what it had tested, listing the rest as untested, as it
does for Rust.

The README says what flot is for and when to use each part before its
examples: the two questions it answers, a table from what you want to do
to the command, how to run the gate, read its verdicts, write its policy,
allow a mutant, sign and check receipts, report on a pull request and
shard a large change, and every command with what it is for; all three
languages.

## 0.4.0

`flot gate` judges more than Rust and holds to its budget: JavaScript and
TypeScript with the project's own StrykerJS, a verdict on what it tested
when the budget runs out instead of an ERROR, and a change too large for
one runner judged in shards and merged. Each language's tester runs the
same way in the gate, so the next one is one more tester.

`flot gate` judges JavaScript and TypeScript in a work tree with a
`package.json` at its top: the project's own StrykerJS tests the mutants of
the changed lines in a checkout of HEAD outside the work tree, installed by
the policy's `js.install` (`npm ci`), by a configuration the gate writes,
not the repository's, mutating in place so a project on TypeScript 7 is
judged too. The policy takes a `[js]` table (`code`, `install`, `runner`,
`timeout_ms`), and its default `review` names `package.json`, lockfiles,
`tsconfig*.json` and the test tools' configuration. A change to Rust and
TypeScript is judged by both, in one receipt.

`flot gate --shard k/n` tests every `n`th mutant of the change from the
`k`th, and `flot gate merge` merges the shards' receipts into one whose
verdict is the one a single gate would come to, refusing shards of another
HEAD, base, change, policy or flot, a missing shard and one given twice.
A shard's run exits 0 once it writes its receipt, which `flot gate verify`
refuses as no verdict on the change. The gate action takes `shard: k/n`,
uploading the receipt as `flot-gate-shard-<k>`, and `merge: true`, which
judges the change from them; `docs/ci.md` has a matrix of four.

`flot gate` judges what it tested when its budget runs out: a mutant no
test caught fails the change as before, and otherwise the verdict is
UNPROVEN, ``tested 3 of 5 mutants within the budget of 40 s, the policy's
`budget_secs`; 2 untested``, where it was an ERROR that kept the mutants
the tests had caught to itself. The receipt, now `flot-gate-receipt-v3`,
lists each mutant left in `untested` and holds `budget_secs`; `flot gate
verify` refuses one whose budget is not the policy's. cargo-mutants tests
the mutants in the order they are in the source (`--no-shuffle`), so a
budget leaves the same ones untested each time. A budget that runs out
before any mutant is tested is still an ERROR.

The Claude Code hook keeps an agent from passing the gate other than by
testing. It denies an edit or a command line that adds `#[mutants::skip]`
to Rust code, and protects `.cargo/mutants.toml`, which a flow's mutants
step reads. In a repository with no flow whose workflows use the gate
action (`tobilife/flot/gate`), it guards those workflows, the policy they
give the action, `.cargo/mutants.toml` and `#[mutants::skip]` the same way;
before, it refused nothing where no flow was. The gate already took either
for `UNPROVEN`, so the hook saves the agent the try.

A flow's mutants step whose tester made no mutant of a change in which no
file the step reads is source code, such as a release that changes only
`Cargo.toml`, `Cargo.lock` and a plugin manifest, keeps its claims and
lists `no mutant was made: of the files the step reads, only Cargo.toml,
Cargo.lock changed since <commit>, none of them source code`. Before, its
claims were unverified, so the same commit passed when pushed to `main`,
where nothing changed since the revision, and was `UNVERIFIED` in its
pull request, failing the action. A change to source that made no mutant,
only to comments, layout, tests or moved code, still leaves them
unverified.

The first step `flot gate` tells on stderr says where HEAD left the base
(`since it left main at …`), as its verdict line does; it said `since main
at …`.

The README is rewritten for 0.3.0: the gate first, with its action and its
tools for agents, then flows, with this repository's self-check as it runs
now; all three languages.

`docs/gate.md` shows how to register the gate's tools with Codex and
Cursor, which get no skill or hook from flot.

## 0.3.0

`flot gate` grows into a merge gate anyone can run with no flags: an
action for pull requests, tools and a skill for agents, a policy that can
allow a mutant no test can tell apart, and a tree of mutants built once.
Two rounds of testing as a user and an administrator would, under load,
interruption and empty inputs, fixed what follows under "Fixed".

### Changes that need action

- The gate's receipt is `flot-gate-receipt-v2`, its signature over that name
  too. `engine` is `engines`, each mutation tester that ran, sorted
  (`["cargo-mutants 27.1.0", "flot schemata"]`), and each mutant holds its
  `language` and `code`, the digest of the code it replaces, which stays as
  other code moves. `flot gate verify` and `flot gate report` do not read a
  v1 receipt: they say its schema is not read and the gate has to run again.
- The gate's policy keeps what holds for every language at its top (`review`,
  `exclude`, `jobs`, `memory_mb`, `allow_timeouts`, `budget_secs`) and what
  holds for Rust in a `[rust]` table: `code`, `exclude_re`, `all_features`,
  `features`, `cap_lints`, `timeout_secs`, `build_timeout_secs`, `test_args`
  and `schemata`. A policy that sets one of those at the top is refused:
  "`schemata` is Rust's: move it under `[rust]`". An empty policy is the
  same as before.
- **The gate's verdict changes for a change with code in another language.**
  A changed file the gate knows by its extension as JavaScript, TypeScript,
  Python, Go, Java, Kotlin, C#, Scala, PHP, Ruby, Swift, C, C++, Dart or
  Elixir was `other` and left a change of Rust `PASS`; it is now unproven,
  named with "flot gate has no mutation tester for <language> yet", so the
  change is `UNPROVEN`. Deleted, or in the policy's `exclude`, it is deleted
  or excluded as Rust is. Docs, styles, configuration and other files the gate
  knows no language of stay `other`.
- `flot gate verify --json` (and MCP `flot_gate_verify`) gives `verdict`
  `REFUSED` for a receipt that does not hold; before, it gave the receipt's
  own verdict, so a stale receipt read `PASS`.
- `flot gate --json` leads with `verdict`, `out` and `receipt_path` on
  `PASS`, `FAIL` and `UNPROVEN`, so the verdict is in the same place as on
  `ERROR`. `flot_gate` gives `out` too.
- `flot gate report` without a format names both `--markdown` and
  `--annotations`, and refuses `--json`. `flot gate key --json` and `flot
  gate allow --json` print JSON.
- `flot gate` and its subcommands no longer show `-f/--file`, and refuse it
  (exit 3), since the gate reads no flow.
- `flot run` prints the verdict last, after spend, limitations, refusals and
  the `--sign` signature, so the tail of a CI log shows it. A run that did
  not pass prints `why: flot explain RUN` just above the verdict.
- `flot mcp` ends the session when stdin closes, as the MCP stdio transport
  has it: the call in progress is cancelled as `notifications/cancelled`
  cancels it, its run recorded, and every queued call is dropped without
  running. Before, a host that crashed or disconnected left the server
  running every queued flow step or gate. A reply due before stdin closed is
  still written.
- `flot guard --replay` counts only files that are Claude Code transcripts
  (a line with a `type` and a `sessionId`), and when it finds none, or
  judges no call, says so and exits 2, so a replay pointed at the wrong
  directory is not read as a clean one.

### The gate

`flot gate` runs with no flags. Without `--base` it judges HEAD since the
first of the branch `origin/HEAD` names, `origin/main`, `origin/master`,
`main` and `master` that is not HEAD's commit, and names it in the receipt;
with none, it is an `ERROR` naming each it tried. Without `--policy` it
uses the default policy, whose digest is that of an empty file, and `flot
gate verify` without `--policy` checks against it. Without `--out` it writes
to a new directory under `$XDG_STATE_HOME/flot/gate` (`~/.local/state`;
`%LOCALAPPDATA%` on Windows), still refused inside the work tree. A work
tree with no `Cargo.toml` at its top is an `ERROR` saying the gate judges
Rust for now, before cargo-mutants fails on it.

The gate's policy allows a mutant no test can tell apart from the code:
an `[[allow]]` entry names its `file`, `mutation` and `code`, the digest of
the code it replaces, with a `reason`, and the line is not asked. A mutant
it allows, missed or timed out, does not fail the gate, nor counts as
caught; the receipt's mutant holds the reason as `allowed`, the summary
counts it (`PASS  3 mutants, 2 caught, 1 allowed`), and `flot gate report`
shows it with its reason, as a `::notice` among the annotations. `flot gate
allow RECEIPT "FILE:LINE: MUTATION" --reason TEXT` prints the entry for a
mutant of a receipt, for a person to add to the policy.

The gate finds the mutants a test catches on mutant schemata first, on
Unix: every mutant of the change built once, each a `match` arm chosen by
`FLOT_SCHEMATA_MUTANT`, run on only the tests that reached its function
unmutated and stopped at the first that fails. Every other mutant is tested
by cargo-mutants as before, so the schemata only ever say a test caught one.
The build is kept between runs under `$XDG_CACHE_HOME/flot/gate`. On flot's
own `2e9c281..d59a947`, 199 mutants, 4 cores: 1089 s without, 340 s with a
cache from an earlier run, the same results. `schemata = false` in the
policy's `[rust]` turns it off; `schemata.log` in the output says what each
step took.

`flot gate report RECEIPT --markdown` prints a receipt as a pull request
comment, and `--annotations` as GitHub workflow commands that mark the line
of each mutant no test caught and each file unproven.

The action `tobilife/flot/gate` runs `flot gate` on a pull request: the
policy is read from the base commit, the report goes to the job summary, one
pull request comment and an annotation on each line no test caught a mutant
of, the receipt is uploaded as `flot-gate-receipt`, and `fail-on` (by
default `fail,error`) names the verdicts that fail the job. Both actions
install flot with `scripts/install-flot.sh`.

`flot mcp` has the gate as tools, which need no flow and run at the top of
the work tree holding the server's directory: `flot_gate` replies with the
receipt `flot gate --json` prints, unsigned, and its `verdict`,
`receipt_path` and `next`, what an agent does on that verdict (on `FAIL`,
write a test that fails on each mutant no test caught and call it again);
what the gate cannot judge is `{"verdict": "ERROR", …}` with `isError`.
`flot_gate_verify` checks a receipt as `flot gate verify --json` does,
with `isError` when it does not hold. Cancelling `flot_gate` stops
cargo-mutants and the tests it runs, and the gate with them. A directory
outside any git repository is named as such, not as "the flow".

The Claude Code plugin has a second skill, `flot-gate`: before Claude says
a change is tested, it commits and calls `flot_gate`; on `FAIL` it writes a
test that fails on each mutant no test caught and calls it again, never
weakening a test, touching the policy or hiding code from the mutants; it
reports `UNPROVEN` and `ERROR` as they are, and leaves a mutant no test could
catch to the user.

- `flot gate` reports each step on stderr as it runs: what it judges and
  where it writes, the mutants of the change, the schemata built, the tests
  run unmutated, and how many mutants each engine has tested, at most every
  5 s. If nothing new has been reported for a minute, it repeats the current
  step with how long the gate has run. This tells a long gate from a hung
  one. It writes nothing more
  to stdout.
- The gate's text names its output directory, lists a changed file it does
  not judge as code under `other`, as it lists excluded and left-out files,
  and on a `FAIL` says what to do next, with the `flot gate allow` command
  for the first mutant no test caught.
- The gate's header and its pull request comment say where HEAD left the
  base (`since it left main at …`), not that the base is there. The comment
  says who signed the receipt, or that it is unsigned.
- `flot gate allow` refuses an empty `--reason` by naming the flag. For a
  mutant the receipt does not have, it names the nearest one and each mutant
  no test caught.

### Help and output

- `flot --help` lists the commands in groups (getting started, reading runs,
  sharing runs, agents, the gate, the store), one line each, and ends with a
  link to the docs of the installed release. `flot COMMAND --help` still
  gives the whole description. `flot gate --help` links to the policy's
  keys.
- `run --help` describes `--only STEP` and `--force` as `plan --help` does,
  and says `--only` makes the run partial (exit 2). `guard --hook` and `runs
  --limit` say what they do.
- Where a step's inline output was cut, `flot run` points at each stream it
  showed: `complete output: flot log STEP RUN` for stdout and `complete
  stderr: flot log STEP --stderr RUN` for stderr. `flot show` adds `stderr:
  flot log STEP --stderr RUN` for a failed step that wrote to stderr.
- Where there is no `flot.toml`, `flot run`, `plan` and `doctor` say `no
  flot.toml in DIR or any directory above it; write one with `flot init`, or
  name one with -f` instead of an OS error. `verify`, `show`, `log` and the
  other commands that read a run say the same, rather than `run `flot run`
  first`.
- `--only` with a step the flow does not have lists the flow's steps. `flot
  gate --base` with a revision that names no commit lists the branches here
  (up to 10) and says to `git fetch` the base.
- A run none of whose steps declares a claim lists the limitation `no step
  declares a claim; the run's success proves nothing` in its manifest, so
  `flot run`, `show`, `verify` and `--markdown` say what `flot plan` already
  said of each step, instead of a bare `PASSED`.

### Fixed

- `rust.timeout_secs` also bounds the tests run unmutated on the schemata.
  If they run past it, or past the budget, the gate is an `ERROR` at once
  that names the tests that had not ended and `schemata.log`. Before, a test
  that never ended used up the whole budget, and the error was empty and
  blamed cargo-mutants.
- When cargo-mutants' unmutated run fails, the `ERROR` says why: the code
  does not build (with the first compiler error and where it is), which
  tests failed, or that the tests ran past `rust.timeout_secs`. It also
  gives the path of `mutants.out/log/baseline.log`. Before, all of these
  were "the tests failed before any mutation".
- A gate past its budget says what step it was at and how far cargo-mutants
  had come, and gives the log to read.
- cargo-mutants makes its copy of the tree in a directory of the gate's own,
  which the gate removes, so a gate stopped at its budget no longer leaves a
  copy of the tree, with its `target/`, in `/tmp`.
- `flot gate` without git on `PATH` says "git was not found on PATH", not
  that the directory is in no git repository. Without cargo it says "cargo
  was not found on PATH", not to install cargo-mutants with the cargo it
  lacks.
- In a shallow clone, as `actions/checkout` makes by default, the gate and
  `flot gate verify` say the clone is shallow and to fetch more history
  (`git fetch --unshallow`, or `fetch-depth: 0`). Before, they said the base
  and HEAD share no history, or that the base names no commit.
- `flot gate verify` on a work tree that holds what HEAD does not says to
  stash or remove it, or to verify in a clean checkout of the receipt's
  HEAD. It said to commit it, and once that was done it refused for another
  HEAD.
- A change whose Rust the policy leaves out of `rust.code`, or excludes, is
  `UNPROVEN` with "no changed file is code the policy judges: src/lib.rs is
  outside rust.code", not "no code changed since the base". A change made
  only of files no mutant can prove no longer adds that no code changed.
  `flot gate verify` refuses a receipt whose reasons differ from those its
  mutants and scope come to, such as one from an earlier gate, by saying so
  and to run the gate again.
- MCP: when `flot_gate_verify` cannot check a receipt, the reply carries
  `verified: false`, and its `next` is about the receipt rather than about
  uncommitted files.
- `flot push` survives other pushes to the same remote: when one lands first
  or holds `refs/flot/runs`, it fetches what is there and tries again, up to
  12 times, waiting from 50 ms up to 4 s at random so pushes that collided
  spread apart. Before, 8 CI jobs pushing at once failed most pushes with
  git's raw `cannot lock ref`. When it still loses it says so ("gave up
  after 12 tries: ...; run `flot push` again") and exits 4.
- Of two overlapping runs, the one recorded second no longer blames the
  clock when its start moves after the other's: it lists `a run started N ms
  after this one and was recorded before it`. `this host's clock read no
  later than ...` is kept for a clock that was really set back, told apart
  by the clock at record time.
- A flow's mutants step with nothing to judge, no file it reads changed
  since the revision, keeps its verified claims and now lists the limitation
  `no mutant was made: no file the step reads changed since <commit>, so its
  claims stand on the proof alone`, so `flot run`, `show`, `verify` and
  `--markdown` say mutation testing did not run.
- A flot killed outright (SIGKILL, the OOM killer, `timeout -s KILL`, a
  cancelled CI job, a second Ctrl-C) no longer leaves what it ran running.
  On Linux and macOS the first command flot starts also starts its lifeline,
  flot's own binary again in a process group of its own. Once flot is gone,
  the lifeline stops every step command, proof and gate test still running,
  then every process left that carries one of flot's `FLOT_COMMAND_ID`s,
  such as the `cargo test` cargo-mutants starts in a group of its own.
  Before, a step's processes and the gate's mutated tests kept running, an
  endless one among them, and wrote into the work tree and `--out` after
  flot had died. A command started in the moment before flot tells its
  lifeline of it still keeps running, as does a process that left its group
  and cleared its environment. On Windows the step's job object already
  closed with flot.
- `flot gate` on an `ERROR` after it took its output directory names the
  directory, as on the other verdicts, and `--json` gives it as `out`.
- `flot gate` on a change of which cargo-mutants makes no mutant, such as
  one to a constant or a test module, is `UNPROVEN` ("the changed lines hold
  no code cargo-mutants mutates"), not an `ERROR` about its listing.
- In a workspace with a member named `a` or `b`, the gate and a flow's
  `$FLOT_CHANGES` made no mutant of that member's changes: cargo-mutants
  took its name for git's `a/`/`b/` prefix. They are mutated now.
- `budget_secs` bounds the whole gate: the schemata step and the wait for
  another gate of the same work tree stop at it too.
- `flot gate verify` refuses a receipt whose verdict its mutants and scope do
  not come to, or whose mutants are marked allowed other than the policy
  allows, so an unsigned receipt edited with its digest anew to say `PASS`
  is refused. `flot gate report` refuses a receipt that changed since it
  was written.
- Two gates given the same `--out` no longer write into each other; the
  second refuses it. Two that start in the same millisecond each get a
  directory of their own.
- `flot trust add`, `remove` and `rotate` run at once each keep the others'
  changes; before, most were lost and a revoked key could come back.
- Two `flot run`s that finish at once are both recorded, and `latest` is
  the last recorded; before, runs of the same steps could share an id.
- `flot key init` run at once by several processes reports the one key
  they made, exiting 0.
- A policy with a key of Rust's at its top says to move it under `[rust]`.

## 0.2.15

`flot gate --base REV --policy PATH --out DIR` judges HEAD's change since a
base by whether its tests catch the mutants cargo-mutants makes of it, with
no flow: `PASS`, `FAIL`, `UNPROVEN` (no mutant, none that built, only a
deletion, a changed build file or code hidden from the mutants) or `ERROR`,
exiting 0 to 3. The policy is a file outside the work tree, the only
settings it takes (cargo-mutants' own config in the repository is not
read), and the receipt it writes outside the work tree binds the verdict to
the commit, tree, diff and policy, signed with `--key`. `flot gate verify`
refuses one that does not hold of the repository as it is. See
[the gate](docs/gate.md).

A mutation run proves something only if its tests catch a mutant of the
change: a run that made no mutant, or none that built, now leaves the
claims unverified instead of passing, and so does a mutant whose tests
timed out or ran out of memory, unless the step sets `allow_timeouts =
true` in its `mutants`. A step none of whose files changed since the
revision has nothing to judge: its tester is not run, and `flot show`
says so.

## 0.2.14

A run is held to the tree it proved, and a mutation run to what the change
did: `flot verify` says `stale` when the workspace or the flow changed
since, and `$FLOT_CHANGES` gives a mutation tester the diff without what
only moved, changed only comments or layout, or is of tests, new files not
yet added included. Each mutant process may hold 3 GiB, no more than eight
are tested at once, and a run its listing puts past the budget is not
started. Found splitting flot's own files.

- A run the workspace or the flow changed under since is `stale`, not
  `passed`: `flot verify`, `flot show` and `flot explain` check each step
  as a run now would (what it read, its definition, the flot that keyed
  it, the files it left) and name each one that would not be reused, with
  why, and exit 2. A stale run is never `only_proofs_differ`. An
  imported run is held to the tree here too: it authenticates anywhere,
  and passes only where the tree is the one it proved. Found by
  editing a step's input after a run: `flot verify` still said passed and
  exited 0.
- A mutation run gets `$FLOT_CHANGES`, the diff since `$FLOT_PROOFS_FROM`
  without what it only moves, so a file split in two or renamed mutates
  only what the move changed: a block of added lines the diff deletes
  elsewhere, the same but for whitespace, is no change. flot's own
  `mutants` step reads it. Found splitting the shell reader: 772 mutants
  of the diff, 35 of what the split changed. A file not yet added to git
  is in it as added, so a run before a commit mutates it too; the index
  is left as it is. Found running flot on a crate whose function moved to
  a new file: the file's mutants were never tested.
- `$FLOT_CHANGES` also leaves out what changes no code a mutant could
  tell: files of tests, and in Rust, Java and C# a run of changed lines
  that changes only comments or the space between tokens, as a doc
  comment edited or a call rustfmt reflowed. Of the shell split's 5464
  changed lines, 268 are left. Where git parts a moved function from its
  `}`, deleting the `}` of the function before it instead, as every diff
  algorithm git has does when that one is reflowed next to it, the run
  is aligned the other way when that leaves more out. Found moving a
  function to a new file beside one rustfmt reflowed: both stayed in.
- A mutation run cannot take the machine down: on Linux each process it
  starts may hold 3 GiB (`FLOT_MUTANT_MEMORY_MB` in the step's `env` or
  flot's sets another; the linker needs more than 512 MiB), and
  `$CARGO_MUTANTS_JOBS`, unless set, tests as many mutants at once as the
  cores and the free memory, control groups' limits included, allow, and
  no more than eight, past which cargo-mutants warns of overload. A
  mutant whose tests time out or run out of memory is no longer counted
  as caught: `flot show` counts and names them apart. Found on the guard
  split, where a mutant that looped allocating killed the CI runner twice
  and, counted as caught, hid that no test reached git's leading options.
  flot's own `mutants` step drops its `-j 4 --timeout 300`.
- `[step.mutants] list`: a command that prints the mutants `run` would
  test, as `cargo mutants --list` does. Each counted as long as the
  step's proof took, a run that would go past the budget is not started:
  the claims stay unverified within seconds, the reason saying what it
  would take, the files most of it is in, how much of the change only
  moved, and what to do. flot's own `mutants` step lists its mutants and
  is proved by `cargo test --quiet`.
- `flot explain [STEP] [RUN]` (step first, as `flot log` takes them; a
  lone argument that names no step of the latest run is read as a run) and the MCP tool `flot_explain` say why a run
  did not pass, at a glance: what keeps the run as a whole from passing
  (evidence that does not authenticate, only some steps run, only the
  proofs differ), and for each step that did not hold, each cause read from
  its receipt (its command failed or timed out, it did not run, its sandbox
  cannot be enforced here, its proof changed since `proofs_from`, no proof,
  refuted, failing with its `held` files, passing before the change, or
  mutants that survived), with the command that shows more: `flot log STEP
  --mutants`, `flot verify`, `flot doctor`.
- `flot doctor` says what this host can confine a step to before any step
  asks: going without network (a user and network namespace on Linux,
  `sandbox-exec` on macOS) and writing only where it may (Landlock ABI 3 on
  Linux), each tried on a trivial child, with what it lacks; Windows
  confines nothing. It still fails when a step asks for what the host
  cannot enforce, now naming which part.

## 0.2.13

A pull request that changes a proof says so: `flot verify` and the GitHub
action name the case where only the change to the proofs keeps a run from
passing, and the job stays red for a person to review. Found by using flot
on itself.

- `flot verify` says `only the proofs differ` (`only_proofs_differ` in
  `--json`) when the change to the proofs is all that keeps a run from
  passing: no step failed, and every claim left unverified is one of a step
  whose proof differs from the revision. A pull request that changes a
  proof still fails the action's job, which now names this case in its
  annotation and its report's headline, `flot: only the proofs differ from
  …`, so it reads apart from work that fails; the action also outputs
  `only-proofs-differ`. A claim left unverified because its proof differed
  records the commit and how, so `flot verify` names that step's change
  even where the receipt does not keep it, such as `held` files added to a
  step.

## 0.2.12

A proof can be held to the mutants a mutation tester makes of the work,
proofs on copies of the work keep their copy and rebuild only what
changed, and flot locks its store with the standard library. Found by
using flot on itself and on open-design.

- A step can hold its proof to the mutants a mutation tester makes of the
  work: with `mutants = { run, report, allow }`, once the proof passes the
  tester runs with `$FLOT_MUTANTS_DIR` for its report and
  `$FLOT_PROOFS_FROM` for the revision, and the claims verify only if every
  mutant is caught or allowed by an entry of the allow list, which names the
  file, the mutation and a digest of the code it changes, with a reason.
  The allow list is a proof input, so only one the revision has counts.
  Reports in the mutation testing report schema (StrykerJS) and
  cargo-mutants' `outcomes.json` are read; one with a mutant left untested
  verifies nothing. `flot show` names each survivor as an entry would, and
  `flot log STEP --mutants` prints what the tester printed. On open-design,
  StrykerJS on the lines a change added found the two mutants a loosened
  test let through; on flot, cargo-mutants on this change made 145 mutants
  and found the one an assertion removed let through.
- Proofs on copies of the work, for `fails_before` or `held`, run in one
  copy kept in `.flot/builds/work` and build Rust in `.flot/builds/target`,
  held by one proof at a time, instead of a new copy each time and a build
  directory per step. Only the files that changed since the last proof are
  written again, stamped past its build, so `cargo` rebuilds only them;
  anything else a proof left in the copy is removed. The copy builds without
  debug info or incremental compilation unless the step's environment asks
  for them. On flot itself, with two steps held and a test edited each run
  (medians of four, versions run in turn): the builds take 262 MB instead
  of 1,621 MB, a run went from 69 to 58 s with one build directory, and
  from 56 to 46 s with the kept copy. `flot run` removes the copy and its
  build once no proof has used them for seven days, and the per-step
  directories earlier versions made.
- A copy of the work is written when it is made. On Windows, and on macOS,
  where a copy is a clone, a copied file kept its modification time, so
  `cargo` in a copy could take a file older than its last build there for
  the version it built, and prove what an earlier copy held: the revision's
  files a `fails_before` check put back, or the held files.
- Building flot needs Rust 1.89 (it was 1.88): the store and the copies'
  build are locked with the standard library's file locks instead of calls
  to the system through `unsafe` code.
- `flot guard` names flot's own binary as the binary that enforces the
  guard wherever it is. A binary built by a proof on a copy of the work sits
  in the store, and was named as evidence in the store instead.

## 0.2.11

A step can hold its proof to the tests as the revision has them, a proof
on a copy of the work no longer hands the work's `cargo` the copy's
binaries, and reading files is faster. Found by using flot on itself.

- A step with `held = ["tests/**"]` verifies only if its proof also passes
  on a copy of the work where those files are as the `proofs_from` revision
  has them, so a change that passes only tests it loosened, deleted or
  replaced proves nothing, while the tests stay free to edit. `flot log STEP
  --held` and MCP `flot_step_output` with `held: true` print what that run
  printed, and `flot show` says how it ended.
- A proof run on a copy of the work, for `fails_before` or `held`, builds
  Rust in `.flot/builds/STEP` instead of in a `CARGO_TARGET_DIR` it shares
  with the work. Before, the work's next `cargo` run could take the copy's
  binaries, built from other sources at a path that no longer exists, as
  its own. `flot gc` removes these directories.
- `flot log STEP --proof` prints what the step's proof printed, stdout and
  stderr together, and MCP `flot_step_output` takes `proof: true`. Before,
  a refuted claim's evidence was reachable only through its receipt's digest
  and `flot cat`. `flot run` and `flot show` point a step with a refuted
  claim at it, and the plugin's skill tells Claude to read it.
- Reading a project's files is faster, most on a network or 9p mount (a
  repository on a Windows drive under WSL2). Files are read several at a
  time and each with one round trip fewer, patterns starting in the same
  directory share one walk of it, git is asked for the executable bits it
  records only when a scan found files, and within one run a file is read
  again only when the file system says it changed since it was read: its
  size, inode, mode, modification time or change time differ, so a rewrite
  that keeps the size and puts the modification time back is still seen. A
  file changed after the run began is read every time; that reuse is on
  Linux and macOS only, and `flot plan` reads every file. Keys and recorded
  changes are the same as before. Release builds of 0.2.10 and 0.2.11 run
  in turn, medians: on a 2,320-file repository on `/mnt/d`, a run that
  reuses every step went from 21.2 s to 3.5 s and `flot plan` from 9.2 s to
  2.0 s; on the same repository on ext4, from 256 to 82 ms and from 107 to
  39 ms; this repository's own check from 2.1 s to 0.68 s.
- `flot log` without a step names the steps of the latest run instead of
  only saying a step is required.
- `flot doctor` names every proof that declares no `verify_inputs` on one
  `proof inputs` line instead of one line per step.
- The plugin's skill tells Claude that a step still `cached` after it
  changed a file the step depends on does not name that file in its
  `inputs`, and that the reuse proves nothing about the change.

## 0.2.10

`flot plan` predicts the reuse that follows an `always` probe, `flot diff`
says why each step changed, and a clock set back can no longer reorder
runs. Found by using flot on itself.

- `flot plan` no longer shows every step after an `always` probe as running.
  It predicts on what the probe recorded last time, marks each reuse that
  prediction makes with `? reused if toolchain comes out as last time`, and
  lists the probes it rests on in `assumes` in `--json` and over MCP. Before, a plan for this repository with nothing
  changed said all five steps would run; the run then reused four.
- `flot diff` says why each changed step changed, read from its two receipts:
  the files it or its proof read (`inputs: src/a.rs changed, b.rs added`),
  the dependencies whose receipts changed, its command, its claims, the flot
  that derived it, or, with the same key, what came out otherwise (`same key,
  different result: exit 0 -> 1, stderr`). In `--json` and over MCP, as
  `reasons`. A receipt that is gone or altered tells nothing, and the step
  says so.
- A run never sorts behind the one before it. A run id starts with the
  start time, and `latest~N`, `flot runs`, `flot flaky` and `flot diff`
  count back in that order, but `latest` names the run recorded last; when
  this host's clock was set back between two runs, the two disagreed. A test
  failed this way once in this repository's self-check on WSL2: its three
  runs' ids put the second before the first, by about 0.7 s. Such a run's start is now recorded 1 ms after
  the newest run's, with a limitation saying so.
- `flot diff` against a partial run said the steps it left out were `added`
  (or `removed`) and showed its verdict as a plain `passed`. It now says `not
  selected in left`, shows `passed, partial: 1 of 2 steps`, and gives
  `left_partial`/`right_partial` in `--json`.
- The progress view says why a step was not run (`✗ ship not run: dependency
  lint (failed) did not hold`) instead of `cancelled`, which read as if the
  run had been stopped. Times under 0.1 s are in milliseconds (`16ms`, not
  `0.0s`). docs/cli.md says what the time covers: the whole step, proof and
  flot's checks included, so more than the command's time in the summary.
- The plugin's skill tells Claude that a run passing after a failure with
  nothing changed is a flaky step, not a fix (`flot_diff` says `same key,
  different result`), and that a step not run is reported by the dependency
  that failed. A test fails if the skill names an MCP tool flot does not have.

## 0.2.9

The guard finds git and `flot` commands with the same reading that finds the
files a command line changes; its second, cruder lexer is gone. Measured
against 0.2.8 on the corpus, 656 real scripts and this machine's
transcripts: no real script or recorded call changes its verdict.

- Commands run through `chronic`, `strace`, `ltrace` (with their value
  options, so `strace -o log rm check.sh` is `rm`) and `unbuffer`, and by the
  shells `ash`, `mksh` and `busybox ash`, are judged. Before, `chronic rm
  check.sh` and `ash -c 'flot gc'` got through.
- `sudo -s`/`sudo -i` with no command, and `su` with no `-c`, read their
  input as a shell, so `sudo -s <<EOF … EOF` is judged. Input fed to a
  program flot does not know, and an unknown program a wrapper runs, are
  read for `flot` and git commands.
- `ssh`'s command and input are read for `flot` commands (the host may be
  this one, or share the store). A git command there changes the other
  host's repository and is not put to local git.
- A git command with a variable in it is also put to git as written, so
  `read`, `eval`, `printf -v`, a sourced script or PowerShell's
  `Set-Variable` cannot slip a revision past the guard.
- In a script read from disk, `X0` inside double quotes is no longer taken
  for `$0` (`"v1.0"` was read as `v1<script>`).
- `cd` and `cd $HOME` lead home for the git commands after them, as `cd ~`
  does.
- Text is no longer a `flot` command: `timeout 5 echo flot gc`, `cat <<EOF
  … flot gc … EOF`, `git commit -F- <<EOF …` and `iex 'flot gc'` in a POSIX
  shell are allowed.

`flot run` shows its steps on stderr as they run: each as it starts, every
line it and its proof print, tagged with the step, and how it ended, with
its time and how many of its claims held. On a terminal a row per running
step, with its time so far, stays below that output and is redrawn with
cursor-up and clear-line alone; elsewhere, as in CI, each event is one plain
line. `--progress auto|live|plain|off` chooses (`auto`: live on a terminal
whose `TERM` is not `dumb`). Lines of steps run at once never mix. Stdout,
`--json`, exit codes and every recorded byte are unchanged; the receipt
goldens and the runner's scenario golden pass as they were, and a run told
to a sink leaves the same bytes as one that is not. Over MCP nothing is
shown while a run goes.

## 0.2.8

The guard's remaining known holes, measured with the probes that found them
(each got through 0.2.7 with exit 0):

- A variable the line sets is followed: `f=check.sh; rm $f` is refused.
- Scripts a command runs are read and judged (`sh clean.sh`, `. x.sh`,
  `./x`, a `#!` program, PowerShell `-File`), up to 1 MiB each.
- Interpreter code is read for the protected names it holds: `python3 -c
  "open('check.sh','w')…"` is refused, `python3 -c 'print(1)'` is not.
- A name built when the line runs matches every protected path it could
  spell, and code built for `sh` or `eval` is refused
  (`sh -c "$(printf 'rm che%s' ck.sh)"`); `$(mktemp …)` stands for a fresh
  name, so `T=$(mktemp -d); …; rm -rf $T` stays allowed.
- PowerShell: `$env:USERPROFILE` and the other environment variables,
  `$HOME`, `$PWD`, `$name = '…'`, `cd`/`Set-Location`, `-EncodedCommand`,
  `Start-Process` and `$_` in `ForEach-Object` are followed.
- Any call that names the signing key, a retired copy or `host.secret`
  is refused, reads included, with or without a flow.
- In double quotes, a backslash before anything but `$`, a backquote, `"`, a
  backslash or a newline is kept, as sh keeps it: `rm "C:\Users\me\check.sh"`
  was read as `C:Usersmecheck.sh`.
- A guarded path named through a link to the project (macOS's `/var` is one
  to `/private/var`) is named from the project, not as an absolute path.

Replaying this host's transcripts (117 on WSL with 4,725 calls, 755 on
Windows with 8,057) refused nothing new.

The guard refuses far fewer ordinary shell scripts: run as `bash run.sh`
inside a flow, 41 of 656 real scripts found on this host are refused
instead of 116, and none newly. What remains is code built from text-making
programs, `curl | sh`, git commands git cannot judge, whole-tree changes and
the scripts that do change a guarded file. A command substitution is now
judged by the program that prints it:

- Text-making programs (`printf`, `echo`, `base64`, `sed`, `cat`, `curl`,
  shells, interpreters, ...) stay strict: names built from their output
  match every protected path, code built from it is refused.
- Any other program's output is treated like an unset variable: `rm
  "$(cmd)"`, `eval "$(ssh-agent -s)"` and `. "$(git --exec-path)/git-sh-setup"`
  are no longer refused; `rm "$(cmd)/check.sh"` still is.
- `dirname`, `basename`, `pwd`, `realpath`, `readlink -f` and `cd X && pwd`
  are evaluated, with `$0` and `$BASH_SOURCE` known in scripts read from
  disk, so `cd "$(dirname "$0")" && rm -rf tests` is still refused.
- Interpreter code that names a protected directory without removing,
  moving or writing files is no longer refused; protected files still count
  wherever they are named.
- Misreads fixed: bash `[[ .. ]]`, `${..}` holding `>` or `#`, `{fd}>`
  redirections, arrays, extglob, `trap` code, `case` patterns read as
  commands (`patch)`), and an apostrophe in a `#` comment that hid the git
  commands after it (`git reset --hard # Might nuke`).

The guard corpus has 260 rows.

- macOS: a process a step or its proof starts that leaves its process group
  is stopped and leaves the step's claims unverified, as on Linux. flot
  looks at the processes below each running command every 20 ms and reads
  `FLOT_COMMAND_ID` from their environment; one that clears its environment
  and leaves its parent within 20 ms is still not seen.
- Linux: a process a step starts in the background, caught by flot inside
  `execve` with its environment not yet readable, was taken for one without
  `FLOT_COMMAND_ID`: it was stopped while its step still ran and charged to
  every running step. flot now looks again for up to 50 ms before deciding.
  Found by CI on main, where the escape tests failed once; reading the
  environment of adopted processes in a loop showed 1 empty read in 134,141.

## 0.2.7

Five ways a cached step reported a verdict its proof would not give on the
tree as it is:

- A step answers for the files it changes. The receipt records every file
  the step created, edited or deleted other than its outputs (`changed`, left
  out of receipts of steps that changed nothing, whose bytes are as before),
  and is reused only while each is still as the step left it
  (`edit: src/lib.txt changed since its receipt; the step runs again`).
  Before, a step that wrote `src/lib.txt` was reused after the file was
  changed back, and the run `PASSED` while its proof failed. The cost is
  re-runs: an agent step runs again, and is paid for again, after a person
  edits a file it changed. Every step now reads the project before and after
  it runs, as `may_change` did; what git ignores is not read, so such a
  product must be declared in `outputs`. Under `--jobs` above 1, a file
  changed beside a step is recorded in its receipt too, so receipt ids of
  steps that run beside an editing step depend on timing.
- A candidate's copy matches patterns by the project's ignore rules. The
  store's `.gitignore` ignores everything, so in the copy a wildcard input or
  proof input matched nothing: a run whose candidate rewrote the check its
  proof reads `PASSED`, and honest candidates ran again on every run. Now
  the first is `UNVERIFIED` (`the step changed its own proof`) and the
  second is reused.
- On reuse, output patterns are matched again: a file that matches one but
  is not in the receipt makes the step run again. Before, after a new
  `out/bad.txt` appeared under `outputs = ["out/*.txt"]`, the receipt was
  reused and the run `PASSED`, though the proof rejects that file.
- A failure `allow_failure` tolerated is never reused: a receipt stands in
  only if the step exited zero. Before, the next run reused the tolerated
  failure after its cause was fixed.
- `always = true` runs a step on every run and never reuses it, for a probe
  of what no key covers: the environment, `PATH` and the tools on it, which
  `docs/flows.md` now says are not keyed. Its receipt id follows its output,
  so the steps that need it are reused while that stays the same. It is
  refused with `candidates`. This repository's flow starts with such a
  `toolchain` step (`rustc -vV && cargo -V`), which the other steps need.

The guard, which refuses an agent's change to what proves its work, let
most ways of making one through. Of 75 probes (command lines, paths and
hook payloads), 61 got through before, 2 of them by failing open; 2 get
through now: `python3 -c`, which no reading of a command line can see, and
`git stash` before the first commit, which git refuses.

- `flot guard --command` reads control flow (`if`, `for`, `while`, `{ }`,
  `!`), wrappers (`sudo -u x`, `timeout`, `env`, `nice`, `busybox`), code
  run from a string (`eval`, `bash -c`, `su -c`, `$(…)`, a here-document or
  `echo … |` fed to a shell, `xargs`), `cd`, `pushd` and `git -C`, and more
  programs that write (`ln`, `install`, `yq -i`, `gawk -i inplace`,
  `sort -o`, `patch`, `rsync`, `tar`, `unzip`, compressors, `curl -o`,
  `wget`, `find -delete`/`-exec`, `git config`). Before,
  `if true; then rm check.sh; fi` and `cd tests && rm accept.sh` were
  allowed.
- `flot guard --powershell --command` reads past common parameters
  (`Remove-Item -ErrorAction SilentlyContinue check.sh` named
  `SilentlyContinue`), paths piped in, `FileSystem::` paths, every
  `[System.IO]` method that writes, `cmd /c` (`del`, `rd`, `copy`, `xcopy`,
  `robocopy`, `move`, `ren`, `>`), and code run by `iex`,
  `powershell -Command` and `pwsh -c`.
- Words are expanded as the shell would (`{a,b}`, `~`, `$HOME`, `$PWD`,
  `*`, `?`, `[…]`); a path is followed through symbolic links and matched as
  a hard link; a directory is refused when it holds a protected file
  (`rm -rf tests`, `cmd /c rd /s /q tests`). Before, `sed -i 's/1/0/' *.sh`,
  `mv check.sh{,.bak}`, `rm "$PWD/check.sh"`, a write to a link to a proof
  and `rm -rf tests` were allowed.
- A git command that changes the whole tree (`stash`, `reset --hard`,
  `checkout` or `switch` to a revision, `apply`, `am`, `merge`, `rebase`,
  `cherry-pick`, `revert`, `clean`) is put to git, and refused when git says
  it would change a protected file or cannot say (`git pull`, a patch on
  standard input, an interactive rebase). Before, `git reset --hard HEAD~1`
  and `git apply` were allowed.
- The `flot` commands that change whose evidence counts are refused, for
  the user to run: `init --force`, `trust add`/`remove`/`rotate`,
  `key init`/`rotate`, `sign`, `import`, `pull`, `gc` (not `--dry-run`),
  and `run`, `verify` or `diff` with `--proofs-from` or `-f`.
- The plugin's hook runs before every tool call (matcher `.*`, was the six
  edit and shell tools). Another tool is judged by the paths its input
  names, unless it is named like a read: `mcp__filesystem__write_file` on a
  proof was let through. Where a flow is, a call the guard cannot judge is
  denied: a payload that was not JSON made `flot guard --hook` exit 3, and
  the hook's `|| true` let the call through.
- Every flow from the current directory and from the path up to the
  repository's top is consulted, so a `flot.toml` created below a flow no
  longer hides it, and a new one inside a flow's project is protected; so
  are `.claude/settings*.json` at any depth, `~/.claude/plugins` and the flot
  binary.
- The plugin's skill tells Claude to run the whole flow, act on `result`,
  and stop and tell the user when the hook refuses a call.

A run's result:

- A run of some of a flow's steps is not a pass. `flot run --only lint` on a
  flow whose `test` step fails printed `PASSED` and exited 0, and so did
  `flot verify`. Now the run records its selection (`partial`: `selected`,
  `of`; a signature covers it, and a run of every step records none, so its
  bytes are as before), reads `PARTIAL`, and `flot run`, `flot show` and
  `flot verify` exit 2. A selected step that fails is still `FAILED`.
- `flot run --json`, `flot verify --json` and MCP `flot_run` and
  `flot_verify` carry `result` (`passed`, `partial`, `unverified`, `failed`,
  `broken`), the judgment the exit code gives. MCP `flot_verify` on a store
  whose objects were altered replied `"verdict": "passed"` with
  `isError: false` while `flot verify` exited 1; it now replies
  `"result": "broken"` with `isError: true`.
- MCP `flot_run`'s `max_cost_usd` can only lower the flow's
  `max_cost_usd`. A call passing `100000` ran past a flow ceiling of $0.50;
  now the run keeps the $0.50 ceiling.

Proofs and processes:

- A run without `proofs_from` says that its proofs are held to no revision,
  and names a step whose proof (its files, its `verify` command or its
  claims) changed since the step's last run here. Before, a run after
  `check.sh` was weakened to `exit 0` read `PASSED` with nothing to say so.
- `flot init` in a clone whose `origin` names a default branch sets
  `proofs_from` to it; elsewhere it writes the setting commented out.
- On Linux, a process a step or proof starts that leaves its process group
  is stopped once that command ends, and the step's verified claims stay
  unverified. Before, a step that left behind
  `setsid sh -c 'sleep 1; echo 0 > out.txt'` read `PASSED` with `out.txt`
  holding 1, and the file held 0 a second later.
- A sandbox with `write` is not run on Landlock below ABI 3 (Linux 6.2),
  and `flot doctor` fails there. Before, such a step ran without truncation
  denied, so it could empty any file it could open.
- `flot doctor` warns of a proof that declares no `verify_inputs`.

Sharing:

- `flot bundle` and `flot push` also refuse Slack `xoxs-` and `xapp-`,
  Stripe `sk_live_` and `rk_live_`, Hugging Face `hf_` and PyPI `pypi-`
  tokens, and a password in a URL (`scheme://user:password@`, shown as
  `://user:…@`; one that starts with `$`, `<`, `{` or `*` is taken for a
  placeholder).

- `flot verify` prints the run's limitations under its result, as
  `flot run` and `flot show` do; before, a run whose proofs were held to no
  revision verified as `verdict passed` with nothing to say so.

This repository:

- The flow's `format` step runs `cargo fmt --check` rather than
  `cargo fmt`, so it checks the files its proof judges instead of rewriting
  them.
- `rust-toolchain.toml` pins the toolchain (1.100.0), and CI and the release
  read it from there; the MSRV job keeps 1.88. With the `toolchain` step, a
  run signed on a host with another rustc was not reused in CI: PR CI
  45736380180 ran every step under 1.100.0 against a run signed under 1.99.1.

## 0.2.6

- `flot verify` names a run signed by this host's own key, while that key is
  not on the trust list, as `authorship: this host's key` (`this_host` in
  `--json`, with `this_host: true` on the signer) instead of `untrusted`. It
  is a label only: `--require-trusted`, import and cache reuse still count
  only keys on the trust list, and another host reading the run still sees
  `untrusted`.
- `examples/agent-review.toml` proves an implementation with
  `cargo fmt --check`, clippy and a unit test the change adds, not only a
  build and the existing suite, and its spending caps sit above what a run
  with no cap spent ($6.81 for the three steps). The run, and what it got
  wrong, is in `docs/agents.md`.

## 0.2.5

- The guard reads PowerShell: the Claude Code hook now covers the
  `PowerShell` tool, `flot guard --replay` judges its calls, and
  `flot guard --powershell --command CMD` reads a command line as PowerShell
  (redirections, cmdlets that change files and their aliases, `[IO.File]`
  methods, `Invoke-WebRequest -OutFile`, and downloaded code handed to
  `Invoke-Expression`).
- `sandbox` is enforced on macOS too: the step's shell starts under
  `/usr/bin/sandbox-exec` with a Seatbelt profile that denies every write
  outside the allowed paths and, without `network`, every network operation.
  The receipt's mechanism reads `seatbelt file writes, seatbelt network`.
  Elsewhere than Linux and macOS a confined step is still not run.
- Where git does not trust the file system's executable bit
  (`core.fileMode` false: Git for Windows, WSL's `/mnt` drives), an input git
  tracks is keyed by the bit git records, as a Linux or macOS checkout keys
  it. A run on such a drive could never be reused in CI before; a candidate's
  copy is keyed by the workspace's records too.
- This repository's CI trusts the signers in `.github/flot-signers` on the
  base branch, pulls their runs and reuses them; `docs/ci.md` shows how.
- Reports name who vouched for a step reused from an imported signed run.
  The run records the signers' keys on the step (`vouched_by`); `flot run`
  and `flot show` end the step's line with `vouched for by NAME`,
  `flot verify` lists such steps, and `flot verify --markdown` marks the step
  `ok, reused, vouched for by NAME` and adds a line
  `Reused from signed runs: N step(s), vouched for by NAME`; `--json` of
  `run`, `show` and `verify` carries them as `vouched`. That record is the
  run's own word, and CI's run is unsigned, so a signer is named only when
  this store holds a run the signer validly signed that kept the same receipt
  for the step, and only while the trust list holds the key. Otherwise the
  key reads `ed25519:<first 16 hex> (not confirmed here)` or
  `(not trusted here)`. A run that names signers for a step it did not
  reuse, a key twice, or a key not spelled as flot writes keys does not
  authenticate.
- Reusing an imported receipt no longer remembers it as this host's own
  work: its cache entry keeps the signers, so removing a signer from the trust
  list stops the reuse on later runs too, not only on the first. Every
  earlier release did; an entry one wrote this way has no signers and is
  still reused as this host's work after its signer is removed. Run
  `flot run --force` once after removing a signer: each step that passes
  replaces its entry with this host's own result.
- An import replaces a cache entry that only signers this store no longer
  trusts vouched for, so a trusted signer's run of the same work is reused
  instead of being executed again.
- A step whose inline output was trimmed no longer adds a limitation saying
  so: trimming is how the output is shown, not a limit of the evidence, and
  the `complete output: flot log ...` line under the step already says where
  the rest is.

## 0.2.4

- Release archives carry a GitHub build provenance attestation, made by the
  release workflow for the tag. The action checks it with
  `gh attestation verify` (signer workflow and tag enforced) on top of the
  `.sha256`, so it installs 0.2.4 or later.
- The Claude Code hook notes each denial in the store (only where one
  exists), and the next `flot run` records those made since the previous run
  finished in its manifest as `refusals` (tool, reasons, time), covered by a
  signature. `flot run`, `flot show` and `flot verify --markdown` list them.
- `flot guard --replay [PATHS]` judges every `Edit`, `Write`, `MultiEdit`,
  `NotebookEdit` and `Bash` call in Claude Code transcripts (by default
  `~/.claude/projects`) as the hook would now and lists what it would refuse;
  `--json` prints the counts and the refusals.
- `fails_before = true` on a step: once its proof passes, it runs again on a
  copy of the work (what git sees, plus the step's declared files), where it
  must pass, and then there with every change since `proofs_from` undone
  (edited and deleted files back as at the revision, new files removed, what
  git ignores left alone). The claims verify only if it fails there; a proof
  that passes either way, or that cannot pass on the copy, leaves them
  unverified. The result is kept as the claim's `before` record (commit,
  exit code, output), `flot show` prints it, a cached receipt is reused only
  if it was checked at the current revision, and `flot verify` treats a
  dropped `fails_before`, or a verified claim not checked at the revision, as
  a proof that differs. Not available with `candidates`.
- `flot flaky [--runs N]` names steps that were `ok` and `failed` on one key,
  and proofs that were `verified` and `refuted` over one step key and one set
  of proof files, in the newest runs executed here; exits 2 when there is one.
  `flot doctor` warns about them.
- Held to a revision, `flot verify` (text, `--json` as `anchor.unread`, and
  `--markdown`) names the files that differ from it and that no step read,
  checked or produced: the changes no claim speaks for. The verdict and exit
  code are unchanged.
- flot's own flow sets `proofs_from = "origin/main"`.
- `flot doctor` checks what the evidence relies on without changing
  anything: the flow parses, `proofs_from` is set and resolves, git ignores
  the store, the signing key and trust list, that a requested sandbox can be
  enforced (by confining a trivial child), and Claude Code settings that set
  `disableAllHooks`, `bypassPermissions` or hold a credential. Exits 1 when a
  check fails.
- `flot guard --command CMD` reads a shell command line for the files it
  writes (redirections, `rm`, `mv`, `cp`, `tee`, `sed -i`, `git checkout`, ...)
  and refuses `curl … | sh`. The Claude Code hook now also runs before `Bash`.
  `flot guard --json` prints `{protected, refused}`.
- `flot guard`, and so the Claude Code hook, also protects what decides
  whether proofs are checked: `.claude/settings.json` and
  `settings.local.json`, `.github/workflows/`, `.git/hooks/`, `.git/config`
  (in the flow's repository) and `~/.claude/settings.json`.
- `flot bundle` and `flot push` refuse a run that carries a credential-shaped
  token (GitHub, GitLab, npm, Slack, Anthropic, OpenAI, AWS, Google, PEM
  private keys) in its output, receipts or produced files, naming the step and
  showing only the prefix. Nothing is written or signed first.
  `--allow-secrets` shares it anyway.
- The action no longer takes `signers`: it was never run in CI, and whom CI
  trusts is better written out in the workflow; `docs/ci.md` shows how.

## 0.2.3

- `attempts = N` on a step: one run executes it up to N times until it holds,
  and each later attempt gets `$FLOT_FEEDBACK`, a file saying why the previous
  one did not (verdicts, limitations, the end of the proof's and the command's
  output). Earlier attempts are kept as evidence: the manifest lists them,
  `show` names them, and `verify`, `bundle`, `import` and `gc` treat them like
  any other receipt; their spend counts toward the run and its ceiling.
- `examples/slugify`: the implementer has two attempts with feedback, and can
  no longer read the acceptance check, which a real run showed it did.
- `candidates = [...]` on a step: one run executes it once per candidate
  (`$FLOT_CANDIDATE` names it), each in its own copy of the project inside the
  store, proves each, and keeps the first that held, by known and then lower
  cost, then by order; its outputs are written back. The manifest lists the
  candidates not kept, `flot show` names them, `verify` checks the choice
  again from the recorded spend, and `bundle`, `import` and `gc` keep their
  receipts.
- `flot log STEP --candidate NAME --attempt N`, and the same arguments on
  `flot_step_output`, read a candidate not kept or an attempt that did not
  hold.
- `flot search QUERY` and the `flot_search` MCP tool: a literal, case-blind
  search of recorded runs, newest first, over each executed step's complete
  output, its proofs' output, its claims and their reasons and limitations,
  including attempts and candidates not kept. Each hit names its run, step,
  candidate, attempt, source and line.
- `flot push [RUN] [--remote R] [--sign]` and `flot pull [--remote R]
  [--require-trusted]` share runs through a git remote, as bundles in the ref
  `refs/flot/runs`; flot runs `git` and has no network code of its own. A
  pulled run is imported like `flot import`, so only a trusted signer's
  receipts stand in for local work.
- A Claude Code plugin (`plugins/claude-code`, with this repository as its
  marketplace): it registers `flot mcp` and adds a skill that runs the flow
  before Claude says a change works.
- `proofs_from = "REV"` in `[flow]` and `--proofs-from REV` on `run` and
  `plan`: each step's proof (claims, `verify`, `verify_inputs` and the files
  they match) must be as it is at a git revision such as `origin/main`, or the
  proof is not run, its claims stay unverified and no receipt stands in. The
  flow as committed at `HEAD` decides the revision before the working copy
  does, and the MCP tools take none.
- `flot verify --proofs-from REV` holds a recorded run's proofs to a revision,
  and exits 2 when one differs or a claim there is missing from the run.
- `flot guard PATH...` names the paths whose change would touch the proofs (the
  flow file, files `verify_inputs` matches, the store); `--hook` answers a
  Claude Code `PreToolUse` payload, and the plugin installs it for file edits.
- `may_change = [...]` on a step: a step that creates, edits or deletes a file
  outside those globs and its `outputs` (and not ignored by git) fails, naming
  each file. Such a step runs with no other step beside it, and the scope is
  part of its key.
- `flot verify --markdown`: the check as Markdown for a pull request comment
  or a job summary, with the headline the exit code gives; claims and
  limitations are escaped so that they render as text.
- A GitHub action (`action.yml`): installs a release binary, runs the flow,
  holds proofs to the base branch of a pull request, reports in the job
  summary and in one pull request comment, and fails the job unless
  `flot verify` exits 0. With `signers`, it trusts the keys a file on the base
  branch lists and pulls their signed runs first. See `docs/ci.md`.
- `sandbox = { network = false, write = [...] }` on a step, on Linux: the
  step runs in a new user and network namespace and under a Landlock ruleset
  that denies every write outside the named paths (and its own scratch
  `$TMPDIR`). Where that cannot be enforced, the step is not run. The receipt
  records the policy and the mechanism.
- A metrics report without `cost_usd` is an unknown cost, not $0: `flot run`
  counts such steps as "without cost", and the cost ceiling names them.
- `examples/slugify/compare.toml`: Claude Code and Codex implement the spec as
  two candidates.
- Windows support; the whole suite runs on Windows (build 26300, and
  `windows-latest` in CI):
  - steps run in the `sh` of Git for Windows (on `PATH`, else beside
    `git.exe`); a missing shell is named;
  - a step and everything it starts are held in a job object, so a timeout,
    Ctrl-C or a step that leaves work running stops all of it, including what
    would escape a POSIX process group;
  - the store lock uses `LockFileEx`, so `gc` cannot run under a writer;
  - the signing key defaults to `%APPDATA%\flot\signing.key`;
  - releases carry a Windows x86_64 binary (`.zip`).
- A receipt recorded on Linux is reused on Windows and the other way round,
  with its produced files restored, when the inputs' executable bits agree
  (Windows records none).

## 0.2.2

- A reused step prints one line in `flot run`; its output was shown when it
  ran and is still in the store.
- A step's inline output keeps its first and last lines, where builds and
  test runners report failures, instead of only its beginning. A trimmed step
  names the `flot log` command that prints all of it.
- `flot log STEP [RUN] [--stderr]` and MCP `flot_step_output` print the
  complete output of one step by its id; `flot show` points each failed step
  at it.
- `latest~N` names the run executed N runs before the latest, and `flot diff`
  (and `flot_diff`) compares `latest~1` with `latest` by default.
- A wildcard input skips what git ignores and never enters `.git`, so `**/*`
  hashes the project instead of `target/`: on this repository `flot plan` with
  `inputs = ["**/*"]` went from 13082 files in 2 minutes to 53 files in 0.2 s.
  A path the pattern spells out is still followed, and outputs still reach
  ignored build products.
- `flot run` and `flot show` print a limitation several steps share once,
  naming the steps, instead of once per step.
- This repository's own gate declares the READMEs as inputs of its test step:
  `tests/readme.rs` reads them, and a README edit left a cached pass in place.
- A new `.flot` store writes its own `.gitignore`, so `git status` stays clean.
- `flot_run` tells agents that a cached step is as strong as a fresh run, so
  they stop forcing re-runs to double-check it.

## 0.2.1

- `flot key rotate` replaces the signing key and writes a handover that the
  old and the new key both sign; the old secret is kept owner-only beside the
  new key. If the handover cannot be written, the key is not replaced.
- `flot trust rotate HANDOVER [--revoke]` follows a trusted signer to their
  new key under the same name. A handover from a key this store does not trust
  is refused, and one whose signatures do not verify is refused as altered.
  The old key stays trusted unless `--revoke`.
- `flot trust remove NAME` asks for the key when the name stands for two.
- The README is also available in Chinese; every release updates the
  English, Korean and Chinese READMEs together, and a test checks that each
  names the release.

## 0.2.0

- `flot sign [RUN]` and `flot run --sign` sign a run executed here without
  exporting it; the attestation is kept in the store, so `flot verify` reports
  it and every later bundle carries it. A run that was imported, or whose
  evidence no longer authenticates, is never signed; `flot bundle --sign` now
  refuses the latter too. `run --sign` checks for the key before anything runs.
- Releases ship prebuilt binaries for Linux (x86_64, aarch64; static) and macOS
  (x86_64, arm64) with checksums, built and published by CI.

## 0.1.1

- MCP tools carry annotations: every tool but `flot_run` is read-only, so hosts
  such as Codex let them through without asking. `flot_run` is marked
  destructive and open-world, since it runs the flow's unsandboxed commands.
- The cost-ceiling limitation names the steps that reported no metrics.
- Examples run each agent step apart from the user's own Claude Code setup
  (`--setting-sources project`, `--strict-mcp-config`, only the tools the step
  needs), which cut a three-reviewer run from $3.25 to $0.42.
- `examples/parallel-review.toml` reviews staged and unstaged changes
  (`git diff HEAD`).
- Documentation: budget defaults, MCP approvals, and runs tested with Claude
  Code and Codex.

## 0.1.0

First release.
