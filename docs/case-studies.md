# Case studies

Measured runs of `flot gate`: on flot's own changes, and on fixes from
well-known projects in each language it judges. What the gate costs on a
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
