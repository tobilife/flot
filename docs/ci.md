# In CI

flot runs inside CI the way it runs in a terminal. What CI adds is a reader
the agent does not control: a job that checks the run against the base
branch, reports it on the pull request, and can be required before a merge.

## The gate action

`tobilife/flot/gate` runs [`flot gate`](gate.md) on a pull request's commit,
with no flow:

```yaml
on: pull_request

jobs:
  gate:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: write   # for the comment
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # where HEAD left the base
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml   # optional
```

It installs the release as the action below does, and cargo-mutants
(`install-tester: false` leaves it to you), judges HEAD since the pull
request's base branch, and writes the report (`flot gate report --markdown`)
to the job summary and one comment it updates on later runs, and an
annotation on the line of each mutant no test caught and each file
unproven. The receipt is uploaded as the artifact `flot-gate-receipt`, and
the outputs `verdict` and `receipt` name it and where it is.

| Input | Default | What |
|---|---|---|
| `version` | this release | flot to install; `path` uses the one on `PATH` |
| `working-directory` | `.` | the top of the work tree |
| `base` | the pull request's base branch, else the base flot finds | the revision the change is judged since |
| `policy` | none: the default policy | a path read as the base commit has it, so a pull request cannot change the policy that judges it; its change judges the pull requests after it is merged. Absent there, the default policy, with a warning. Without a base, as HEAD has it |
| `signing-key` | none: unsigned | a key's contents, from a secret, written outside the work tree for the run |
| `fail-on` | `fail,error` | the verdicts that fail the job; add `unproven` to fail it when nothing showed the tests catch the change, or give `none` to fail it on no verdict and only report ([Adopting the gate in steps](#adopting-the-gate-in-steps)) |
| `comment` | `true` | the pull request comment |
| `install-tester` | `true` | install cargo-mutants |
| `shard` | none | test only the shard `k/n` of the change's mutants, `k` from 0; its receipt is uploaded as `flot-gate-shard-<k>`, `verdict` is `SHARD`, and the job fails only when it writes none |
| `merge` | `false` | merge the receipts the `shard` jobs of the run uploaded, and report and judge the job by their verdict |

A shallow checkout is an `ERROR`: check out with `fetch-depth: 0`. With the
default `fail-on`, `UNPROVEN` passes the job with a warning.

**Pinning it.** A tag can be moved; a commit cannot. To run exactly the
action you reviewed, name the commit the release's tag points at, which
`git ls-remote https://github.com/tobilife/flot 'refs/tags/v0.7.5^{}'`
prints, and keep the version beside it:

```yaml
      - uses: tobilife/flot/gate@<commit>   # v0.7.5
```

That commit also fixes the flot it installs: its `version` default, checked
against the release's `.sha256` and its build provenance attestation.
Dependabot keeps such a pin up to date, the comment too, with
`.github/dependabot.yml`:

```yaml
version: 2
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
```

A change with more mutants than one runner tests in the budget can be
judged in shards, one runner each, and merged:

```yaml
jobs:
  gate:
    runs-on: ubuntu-latest
    strategy:
      matrix: { shard: [0, 1, 2, 3] }
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml
          shard: ${{ matrix.shard }}/4
  verdict:
    needs: gate
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # the policy as the base has it
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml
          merge: "true"
```

Each shard builds the code and runs the tests unmutated itself, so four
shards take a quarter of the mutants' time and not a quarter of the whole.
The merged receipt holds every shard's mutants, its verdict judged anew by
the policy, and the digests of the shards' receipts in `merged_from`;
`signing-key` on the merging job signs it.

## Adopting the gate in steps

Start with the gate reporting and failing nothing, and make it block merges
once you have seen what it says on your pull requests.

1. **Report only.** Add the action with `fail-on: none`. Every pull request
   gets the comment, the job summary and an annotation on each line no test
   caught a mutant of, and the job never fails.
2. **Watch it for a few weeks.** What to look at:
   - how often it says `FAIL`, and whether the mutants it names are tests
     you would want written or mutants no test could tell apart from the
     code (equivalent ones);
   - how much work the equivalent ones take: each is a person's to allow,
     with a reason, in the policy ([Allowing a mutant](gate.md#allowing-a-mutant)),
     so the entries added to the policy are the cost;
   - why it says `UNPROVEN`: build files, a language it has no tester for,
     a change with no mutant ([Which way it fails](trust.md#which-way-it-fails));
   - how long the job takes ([What the gate costs](#what-the-gate-costs)).
3. **Block.** Remove `fail-on`, so `FAIL` and `ERROR` fail the job, and
   make the job a required status check in the branch's protection rules.
   Protect `.github/` and the policy file with a `CODEOWNERS` entry: a pull
   request runs its own workflow file, so one that edits the workflow could
   drop the gate.
4. **Optionally, block `UNPROVEN` too**, with `fail-on: fail,error,unproven`,
   once its reasons are ones you want a person to look at before a merge.

## What the gate costs

The gate mutates only the change, so its time follows the change and the
tests it reaches, not the size of the repository. Measured:

| Change | Mutants | Where | Gate's cache | Time |
|---|---|---|---|---|
| only docs, tests or moved code ([#135](https://github.com/tobilife/flot/pull/135)) | 0 | GitHub's `ubuntu-latest` | | about 1 s: nothing is built |
| one line of a Rust file with tests of its own, after [#167](https://github.com/tobilife/flot/pull/167) ([#168](https://github.com/tobilife/flot/pull/168)) | 5 | GitHub's `ubuntu-latest` | from main | 15 s: build 14 s; the tests near the change caught every mutant in under 1 s |
| one line of a Rust file with no tests of its own, #146's change after [#167](https://github.com/tobilife/flot/pull/167) ([#169](https://github.com/tobilife/flot/pull/169)) | 3 | GitHub's `ubuntu-latest` | from main | 32 s: build 15 s, tests 16 s, a binary at a time until one caught every mutant, mutants under 1 s |
| one line of a Rust file with tests of its own, 0.7.5 ([#162](https://github.com/tobilife/flot/pull/162)) | 5 | GitHub's `ubuntu-latest` | from main | 20 s: build 19 s; the tests near the change caught every mutant in under 1 s |
| one line of a Rust file with no tests of its own, #146's change on 0.7.5 ([#163](https://github.com/tobilife/flot/pull/163)) | 3 | GitHub's `ubuntu-latest` | from main | 94 s: build 14 s, tests 79 s, mutants under 1 s |
| one line of Rust, 0.7.1 ([#146](https://github.com/tobilife/flot/pull/146)) | 3 | GitHub's `ubuntu-latest` | from main | 88 s: build 16 s, tests 70 s, mutants under 1 s; the same change took 108 s before [#145](https://github.com/tobilife/flot/pull/145) ([#138](https://github.com/tobilife/flot/pull/138)) |
| 12 files of Rust (`2489d22`), tests run as many at once as `RUST_TEST_THREADS` says ([#145](https://github.com/tobilife/flot/pull/145)) | 25 | 4 cores, WSL2 | built | 75 s, against 130 s before: tests alone 48 s to 28 s, mutants 44 s to 12 s |
| 5 files of Rust ([#134](https://github.com/tobilife/flot/pull/134)) | 15 | GitHub's `ubuntu-latest` | none | 125 s: build 41 s |
| 12 files of Rust ([#129](https://github.com/tobilife/flot/pull/129)) | 25 | 4 cores, WSL2 | none | 154 s |
| 4 files of Rust (`8c878ec`) | 25 | 4 cores, WSL2 | built | 110 to 115 s |
| 6 files of Rust (`721b7ba`) | 29 | 4 cores, WSL2 | built | 87 to 90 s |
| 47 files, most of them Rust (`d59a947`) | 199 | 4 cores, WSL2 | none | 197 s; `cargo mutants --in-diff` took 1175 s |
| fixes to public projects in Rust, Python, TypeScript, Go and Java | 2 to 28 | 4 cores, WSL2 | none | 2.4 to 58 s ([case study](case-studies.md#public-projects-in-five-languages)) |

All of these are flot's own changes but the last row. In Rust, the time
goes to four things: building every mutant at once as
[schemata](gate.md#schemata); running the tests once unmutated; running
alone, once, each test of a binary whose tests reach the changed code
through a thread or a process (flot's CLI tests run its binary, so in
flot that is most of them); and running each mutant on the tests that reach
it. The least it can take is a build and one run of the tests of the
changed module, when those catch every mutant
([#162](https://github.com/tobilife/flot/pull/162)).

**When the budget runs out.** `budget_secs` (3600 s by default) bounds the
whole gate. Past it, a change with a mutant no test caught is `FAIL`, and
any other is `UNPROVEN`, listing the mutants left untested; a budget that
runs out before any mutant is tested is an `ERROR`
([Budget](gate.md#budget)). Set it below the job's timeout: this
repository gives its gate 1080 s in a 20-minute step. A change too large
for one runner can be split into [shards](#the-gate-action).

**In an agent's loop**, run `flot gate` (or the MCP tool `flot_gate`) in
the agent's work tree. Its cache of Rust builds stays in
`~/.cache/flot/gate` between runs, so after the first run a gate rebuilds
only what changed. Give it the policy CI uses, so it says what CI will say;
a receipt judged by another policy, a lower budget among them, does not
verify against CI's.

**In CI**, the cache is lost with the runner unless you keep it. It only
helps Rust, whose schemata it holds. This repository keeps it from main
([ci.yml](../.github/workflows/ci.yml): `actions/cache/restore` before the
gate, and on a push to main a gate run and `actions/cache/save`). A
pull request can restore a cache main saved or one its own earlier runs
saved, not another pull request's.

## The GitHub action

This repository is also a GitHub action. It installs a release binary,
checked against its `.sha256` and against its build provenance attestation
(`gh attestation verify`, which must find it signed by this repository's
release workflow for the version's tag), runs the flow, checks the run with
`flot verify --markdown` and, on a pull request, holds every proof to the
base branch:

```yaml
on: pull_request

jobs:
  flot:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: write   # for the comment
    steps:
      - uses: actions/checkout@v4
      - uses: tobilife/flot@v0.7.5
```

The report goes to the job summary and, on a pull request, into one comment
the action updates on later runs. The job fails unless `flot verify` exits 0:
the run passed, its evidence is intact, and its proofs are as on the base
branch. Make the job a required status check in the branch's protection rules
and a pull request cannot merge on a claim that a weakened check proved.

| Input | Default | |
|---|---|---|
| `version` | the release of the tag you use | the flot release to install, 0.2.4 or later (earlier releases have no attestation); `path` uses a flot already on `PATH` |
| `working-directory` | `.` | where to look for `flot.toml` |
| `run` | `true` | run the flow first; `false` checks the latest run an earlier step executed |
| `proofs-from` | the base branch on a pull request | a revision every proof must match; `none` turns it off |
| `comment` | `true` | comment on the pull request |
| `token` | `github.token` | token for the comment |

Outputs: `verdict` (the recorded verdict), `exit-code` (of `flot verify`)
and `only-proofs-differ` (`true` when the change to the proofs is all that
keeps the run from passing).

A pull request that changes a proof, such as a step's `verify` command, its
`held` files or a new step with claims, fails the job by design: the proofs
are not as on the base branch, and no run can prove the change is sound. The
failed job's annotation, which the pull request's checks show, says which
failure it is. When nothing else keeps the run from passing, it reads, as on
[#54](https://github.com/tobilife/flot/pull/54), which gave this repository's
`cli` step `held` files and changed its `mutants` step:

```text
flot: only the proofs differ from origin/main (917f50deeb8a)
No step failed, and every claim left unverified is one of a step whose proof changed. A person reviews that change, which no run proves: cli: its held files differ; mutants: its mutants differ
```

and the report's headline is `flot: unverified, only the proofs differ from
…`. Any other failure is annotated with the result, such as `flot: failed`,
and the job summary has the report. The job stays red either way: merging
the change is a person's decision, which a required check leaves to them.

This repository's own CI runs its gate through the action (the `action` job in
[ci.yml](../.github/workflows/ci.yml)), with `version: path` and a flot built
from the commit under test.

## The report

`flot verify --markdown` prints the check as Markdown; its headline is the
same judgment as the exit code. Claims, limitations and reasons are written
as text: brackets, pipes, `<` and the like are escaped, so an agent's claim
cannot add a link, an image or a table row to the comment. From a real run:

```text
$ flot verify --markdown --proofs-from origin/main
### flot: passed

Run `1795532156970-2b2b51cba86d` of flow ci, root `2b2b51cba86d`; recorded verdict passed.

- Integrity: intact
- Proofs: as at origin/main \(592c8bd3fa70\)
- Authorship: unsigned
- Claims: 1 verified, 0 unverified, 0 refuted

| Step | Status | Claim | |
|---|---|---|---|
| `t` | ok, reused | o | verified |
```

(the limitations that follow, in a collapsed `<details>` block, are left out
here.)

When files changed since the revision that no step read, the report adds a
line `Changes no step read:` naming them (up to 20), so a reviewer sees what
the claims do not cover ([changes no step read](flows.md#changes-no-step-read)).

## Reusing a developer's signed run

A run the developer signed and shared with `flot push --sign` need not be
executed again in CI. Before the action, a step can trust the developers'
keys and pull their runs; steps whose key matches a trusted receipt are then
reused, and anything else runs in CI. Read the keys **from the base branch**
(here a file of `NAME KEY` lines, as `flot trust add` takes them): a pull
request that could add its own key could vouch for itself. Protect the file
on that branch too, for example with a `CODEOWNERS` entry. The signing key
never reaches CI: the developer signs on their own host, and CI only checks
the signature against the public key the base branch names.

This repository does so: its [`action` job](../.github/workflows/ci.yml)
reads [`.github/flot-signers`](../.github/flot-signers) from the base branch
(from the commit itself on a push to `main`), trusts those keys, runs
`flot pull --require-trusted`, and then the action. Where the base branch
has no such file, every step runs in CI. The flow's `toolchain` step runs
every time (`always = true`, see [step keys](flows.md#step-keys)), so CI
reuses the developer's other steps only while its `rustc -vV` and `cargo -V`
print what the developer's did. This repository pins its toolchain in
[`rust-toolchain.toml`](../rust-toolchain.toml), which rustup follows here and
which the workflows read to install the same one, so a run signed with the
pinned toolchain is reused in CI; a different `rustc` runs every step again.
The other jobs still build and test every commit themselves.

After the local run, the developer shares it with `flot push --sign`. A
fresh clone with a fresh store, doing what that job does (real output, on a
Linux file system, against a run signed on the WSL `/mnt` drive and pushed to
a local remote):

```text
$ git show HEAD:.github/flot-signers | while read -r name key; do case "$name" in ''|'#'*) continue;; esac; flot trust add "$name" "$key"; done
trusting ed25519:3a9f3136fc4fc8b7d3d96d45cf987653063fbf0ca394dcc75cac2424da9097c9 as tobilife
$ flot pull --require-trusted
imported run 1795577477469-c44b96937747  root c44b96937747  trusted  reusable
store of flow flot-self-check: 1 imported, 0 already here, 0 refused
$ flot run
cached   format               ok        243ms  claims 1v/0u/0r  receipt c806d40b7569
cached   build                ok        5564ms  claims 1v/0u/0r  receipt bfa4474e4b2d
cached   lint                 ok        725ms  claims 1v/0u/0r  receipt b97c49bccc51
cached   test                 ok        5815ms  claims 2v/0u/0r  receipt 14a2d4f2eb4a

PASSED 1795577509581-c44b96937747  root c44b96937747  77ms
limitations:
  - proofs checked against origin/main (a0dbb7f393be)
```

The root is the signed run's. The first attempt reused nothing: on the
`/mnt` drive every file reads as executable, so every input was keyed as
executable there and as not executable in the clone. Inputs git tracks are
now keyed by the bit git records where git does not trust the file system
([step keys](flows.md#step-keys)).

CI does the same on `main`. In run
[45550616858](https://github.com/tobilife/flot/actions/runs/45550616858), for
the 0.2.5 release commit, the `action` job printed (key shortened here):

```text
trusting ed25519:3a9f…97c9 as tobilife
imported run 1795534848392-65ee8029fb2c  root 65ee8029fb2c  trusted  reusable
imported run 1795577803940-a32a34000eec  root a32a34000eec  trusted  reusable
imported run 1795582620687-f43861278255  root f43861278255  trusted  reusable
origin of flow flot-self-check: 3 imported, 0 already here, 0 refused
cached   format               ok        242ms  claims 1v/0u/0r  receipt 86de9db3ae30  vouched for by tobilife
cached   build                ok        7184ms  claims 1v/0u/0r  receipt 522282d58cd5  vouched for by tobilife
cached   lint                 ok        3321ms  claims 1v/0u/0r  receipt c8a8d5c3299c  vouched for by tobilife
cached   test                 ok        5955ms  claims 2v/0u/0r  receipt 728a01c3b463  vouched for by tobilife

PASSED 1795582863394-f43861278255  root f43861278255  64ms
limitations:
  - proofs checked against origin/main (ea2e1bd60799)
```

The root is the signed run's, and each step names who vouched for it, by the
name the trust list gives the signer. The job writes `flot verify --markdown`
to the job summary rather than the log; the same commands in a fresh clone of
that commit, with flot 0.2.5 from crates.io, print:

```text
$ flot verify --markdown
### flot: passed

Run `1795589241230-f43861278255` of flow flot\-self\-check, root `f43861278255`; recorded verdict passed.

- Integrity: intact
- Proofs: as at origin/main \(ea2e1bd60799\)
- Authorship: unsigned
- Reused from signed runs: 4 step(s), vouched for by tobilife
- Claims: 5 verified, 0 unverified, 0 refuted

| Step | Status | Claim | |
|---|---|---|---|
| `format` | ok, reused, vouched for by tobilife | every source file is rustfmt\-clean | verified |
| `build` | ok, reused, vouched for by tobilife | the library, binary and test targets compile | verified |
| `lint` | ok, reused, vouched for by tobilife | clippy reports no warnings on any target | verified |
| `test` | ok, reused, vouched for by tobilife | the unit suite passes | verified |
|  |  | the end\-to\-end CLI suite passes | verified |

<details><summary>Limitations</summary>

- proofs checked against origin/main \(ea2e1bd60799\)

</details>
```

CI's own run is unsigned, so its report reads `Authorship: unsigned`, and
nothing covers the signer keys its steps record. A signer is therefore named
only when the store also holds a run the signer signed that kept the same
receipt for the step, here the pulled run, and only while the trust list
still holds the key. Otherwise the key is shown and marked, as in
`vouched for by ed25519:a4929b56a758611c (not trusted here)` once the signer
was removed, or `vouched for by ed25519:343ff0b6dc243ffa (not confirmed here)`
for a run that names a signer whose signature this store does not hold.

`flot verify` checks runs executed on the host it runs on, so CI runs the flow
after the pull, and that run is what it verifies; a pulled run alone is named
by its id.

## Limits

- A step runs CI's own commands on the pull request's code, as any CI job
  does; flot confines it only if the step has a `sandbox`.
- The comment needs `pull-requests: write`. A pull request from a fork gets a
  read-only token, so the action leaves a warning and the report stays in the
  job summary.
- The action runs in this repository's CI on every push and pull request.
  It was tried on a test pull request
  ([#1](https://github.com/tobilife/flot/pull/1), closed): the first commit
  left the proofs as on `main`, and the comment said `passed`; the second
  changed the `test` step's `verify` to `true`, and the same comment was
  updated to "unverified", naming `test: its verify command differs`, and the
  job failed.
