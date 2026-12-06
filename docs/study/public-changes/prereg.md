# Pre-registration: flot gate on merged changes of public projects

Written before any run of the sample. Its sha256, with sample.json's and the
policies', is in prereg.sha256.

## Question

On changes that real projects merged, how often does `flot gate` 0.7.2 say
PASS, FAIL, UNPROVEN and ERROR; why UNPROVEN; how many of the mutants it
reports as missed could a test tell apart from the code (and how many are
equivalent, which a person would have to allow); and how long it takes, per
language.

## Sample (sample.json, made by sample.py)

Per language, the 20 most recent commits on the default branch's first-parent
line (a merge commit stands for the whole pull request it merged) whose
change from their first parent touches a non-test source file of the
language, taken in turns across the language's repositories:

- Rust: uuid-rs/uuid, dtolnay/semver, seanmonstar/httparse
- Python: python-humanize/humanize, pallets/itsdangerous
- TypeScript: unjs/ufo
- Go: Masterminds/semver, google/uuid
- Java: apache/commons-cli

The repositories were chosen beforehand as small, pure-language libraries with
fast tests that flot's earlier case study ran (all but humanize and
Masterminds/semver, added because the other two had too few changes). They
are not a random sample of projects, and the results do not speak for large
or slow-testing ones.

## Run

Each commit is judged with `flot gate --base <commit>^1` by the release
binary of 0.7.2, under a 4-core CPU quota, one at a time, with the policy of
its language in policies/, which adds only what the project needs installed
and `budget_secs = 900`. No cache is kept between commits of Rust (cold, the
worst case). Testers: cargo-mutants 27.1.0, StrykerJS 9 (8 when 9's vitest
runner refuses the project's vitest, recorded as such), mutmut 3.10.0,
gremlins 0.7.0, PIT 1.30.2.

## Measures

1. Verdict counts per language.
2. For UNPROVEN, the reasons as the receipt gives them, grouped.
3. For ERROR, the message, split into the project's own state (tests fail
   unmutated, does not build) and the environment (an install fails, a tester
   version refuses the project).
4. Wall-clock time per commit: median and maximum per language, and against
   the number of mutants.
5. Missed mutants: each judged blind by `claude -p` (no tools, empty home),
   given the function's source at the commit and the mutant's diff, asked
   whether a test through the code's behaviour could tell the two apart
   (`catchable`, `equivalent`, `unsure`). I check every `equivalent` call by
   hand and report agreement; the judge's answer stands in the counts.
6. Whether the change was made with an agent, by a `Co-authored-by` trailer
   naming Claude, Copilot, Cursor, Devin or Codex in the commit or the
   commits it merged. Expected to be rare in this sample; reported as found.

## Reporting

Every commit in the sample is reported, with its log, receipt and time.
A run killed by the machine (not by its budget) is run once more; if it fails
again it is reported as such and not replaced. No commit is dropped or
added after the runs start. Findings that are bugs in flot are reported as
such and fixed in separate pull requests; the reported numbers stay those of
0.7.2.
