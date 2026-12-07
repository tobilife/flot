# Case studies

Measured runs of `flot gate`: on flot's own changes, on fixes from
well-known projects in each language it judges, and on the last 100
changes those projects merged. What the gate costs on a
pull request is in [In CI](ci.md#what-the-gate-costs).

## flot on flot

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

## Public projects in five languages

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

That mutant is one no test could catch: the line runs only after
`if (end >= text.length()) return`, so `end` is below `text.length()` and
`Math.min(end, text.length() - 1)` is `end` with `+ 1` as with `- 1`. A
person would allow it, with that reason; the study below found it so too.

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
does not mutate code it takes for a static initializer's (since
[#156](https://github.com/tobilife/flot/pull/156) the gate runs PIT again
without that filter: 5 of its mutants are caught, and 3 lines whose
mutants survived, which may be of code that ran before they were put in,
are named); so is a Go change
(`e8d82d3`) of lines with no operator, and a Python one (`3edfbbb`) that
adds an exception to an `except`. google/uuid's v6 test reads the clock,
so 8 to 10 of the 14 mutants are missed from run to run; the verdict is
the same. uuid-rs's `0ed83cf` passed in 2 of 5 runs: its v7 tests check
random bits, so whether a mutant of the counter's mask is caught (`>>` to
`<<`, `-` to `/`) depends on the draw, and each FAIL named the one that got
through. uuid-rs's parser is `const fn`, which schemata cannot switch, so
there the gate runs cargo-mutants alone, in the same time (55.6 s, against
57.3 s for `cargo mutants --in-diff`) with the same results.

## 100 merged changes, as they came

The fixes above were picked. This study was not: the 20 most recent
changes each language's projects merged that touch its non-test source
(a merge commit standing for the pull request it merged), judged one at a
time by the 0.7.2 release since their first parent, on 4 CPUs, with Rust's
cache emptied before each. The method, the sample and the policies were
written down and hashed before the first run
([prereg.md](study/public-changes/prereg.md)); every run is in
[results.tsv](study/public-changes/results.tsv), and
[run.sh](study/public-changes/run.sh) runs it again. The projects are small
libraries with fast tests, so this says how often each verdict comes, not
how long a large project takes.

| Language | Projects | PASS | FAIL | UNPROVEN | ERROR | Time, with a mutant: median, most |
|---|---|---|---|---|---|---|
| Rust | uuid-rs/uuid, dtolnay/semver, seanmonstar/httparse | 6 | 2 | 12 | 0 | 37 s, 60 s |
| Python | python-humanize/humanize, pallets/itsdangerous | 1 | 4 | 5 | 10 | 3.4 s, 8.5 s |
| TypeScript | unjs/ufo | 3 | 9 | 7 | 1 | 6.0 s, 11 s |
| Go | Masterminds/semver, google/uuid | 7 | 4 | 9 | 0 | 5.5 s, 9.3 s |
| Java | apache/commons-cli | 5 | 2 | 13 | 0 | 7.4 s, 14 s |
| All | | 22 | 21 | 46 | 11 | |

**`UNPROVEN` is the most common verdict, and almost always for a plain
reason.** Of the 46, 31 changed only lines no tester mutates (a constant, a
signature, an import, a type), 4 more did so beside a build file
(`pyproject.toml`, `tox.ini`), 1 changed only a build file (`build.rs`), 3
only moved code or changed comments, layout or tests, 2 only deleted code,
1 made one mutant that did not build, and 4 changed commons-cli's
`Converter.java`, whose changed code PIT takes for a static initializer's
and makes no mutant of. The action passes `UNPROVEN` with a warning by
default. Since [#156](https://github.com/tobilife/flot/pull/156) the gate
runs PIT again on such a file with that filter off: run again, 2 of the 4
(`03960a4`, `8010193`) are `PASS`, with 1 and 4 mutants caught; `7d77ecce`
is `UNPROVEN` with 5 caught and the 3 lines named whose mutants survived;
and `cf22582` is `UNPROVEN` still, as it changed only comments there, which
the study had counted with these.

**Most `FAIL`s name a test worth writing.** The 21 `FAIL`s name 91 missed
mutants. Each was judged blind by a model given only the file and the
mutation ([judge-prompt.txt](study/public-changes/judge-prompt.txt),
[missed.tsv](study/public-changes/missed.tsv)): 73 a test could catch, 17
equivalent, 1 unsure. Every `equivalent` call was checked by hand, and all
17 hold. 13 of them are mutmut's in itsdangerous: the type argument of
`typing.cast`, which Python ignores at run time, and the case of a codec's
name (`"utf-8"` to `"UTF-8"`). By change: 15 `FAIL`s name at least one
mutant a test could catch, and 4 name only equivalent ones, which a
person would allow. One is wrong: on httparse's `a51172d`, the 4 missed
mutants are in a module `#[cfg(target_feature = "avx2")]` leaves out of
the test build. cargo-mutants builds such a mutant and calls it missed,
where it should say nothing shows the tests can reach it. Since
[#154](https://github.com/tobilife/flot/pull/154) the gate tells such code
apart: run again, the change is `UNPROVEN`, naming `src/simd/mod.rs` with
the lines of the 4 mutants, in 20 s instead of 50 s.

**The `ERROR`s were flot's.** All 10 of humanize's: it takes its version
from git (hatch-vcs), and the checkout the testers ran in had no `.git`.
Fixed in [#151](https://github.com/tobilife/flot/pull/151); run again with
that fix and a policy that also installs the project's test extras, the
10 came to 4 `PASS`, 1 `FAIL`, 5 `UNPROVEN`, in 7 to 12 s. ufo's
`0181677`: a test's message in StrykerJS's report held half a UTF-16
surrogate pair, which the gate refused as not JSON
([#150](https://github.com/tobilife/flot/pull/150)). Run again with the
fix, it is a `FAIL`: 19 mutants, 11 caught, 7 missed, 1 timed out.
StrykerJS 9's vitest runner refused the older vitest of 6 of ufo's 20
commits; the study then ran StrykerJS 8, which judged 5 of them.

**Run again with 0.7.4.** The same 100, as `run.sh` runs them, by the 0.7.4
release (its Linux build, checked against its checksum), on the same
machine: 24 `PASS`, 21 `FAIL`, 45 `UNPROVEN`, 10 `ERROR`
([results-0.7.4.txt](study/public-changes/results-0.7.4.txt): language,
repository, commit, policy, exit code, seconds). Four verdicts changed, each
by a fix this study led to: httparse's `a51172d` from `FAIL` to `UNPROVEN`
(#154, #155), in 21 s instead of 52 s; ufo's `0181677` from `ERROR` to
`FAIL` (#150); commons-cli's `03960a4` and `8010193` from `UNPROVEN` to
`PASS` (#156). No other verdict changed. The 10 `ERROR`s are still
humanize's, now the policy's: the gate's checkout installs it since #151,
and its tests then need the `benchmark` fixture of its test extras, which
the preregistered policy does not install. With them, the 10 come to 4
`PASS`, 1 `FAIL` and 5 `UNPROVEN` with 0.7.4 too: 28 `PASS`, 22 `FAIL`,
50 `UNPROVEN` and no `ERROR` of the 100.

**Agents.** 6 of the 100 changes name an agent as co-author, all in
commons-cli: 5 with Claude (4 `UNPROVEN`, 1 `PASS`) and one Copilot
Autofix, the overflow fix above, a `FAIL` whose one missed mutant is
equivalent.

