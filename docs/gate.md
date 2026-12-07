# The gate

An agent that says "tests added and passing" has said it in words. A test
can pass whatever the code does: one that checks a function returns
something, not what. `flot gate` turns the words into evidence: it changes
the code the commit changed in small ways, one at a time (each change a
*mutant*), runs the tests on each, and passes only if a test fails on every
one. It writes a receipt that binds the verdict to the commit, its tree, the
diff and the policy it was judged by, signed by a key the agent cannot
reach.

It shows that the tests catch a change to the changed code. It does not
show that the code is right: a test that pins wrong behavior catches every
mutant of it.

```sh
flot gate
```

With nothing named, it judges HEAD since the base git has (the branch
`origin/HEAD` names, else `origin/main`, `origin/master`, `main`, `master`:
the first that is not HEAD's commit) by the default policy, and writes an
unsigned receipt to a new directory under `$XDG_STATE_HOME/flot/gate`
(`~/.local/state/flot/gate`; `%LOCALAPPDATA%\flot\gate` on Windows). As a
merge gate it runs outside the agent sandbox: the orchestrator runs it, on
the agent's commit, with a policy, an output directory and a key the agent
can neither read nor write.

```sh
flot gate --base origin/main --policy /etc/gate/policy.toml --out /var/gate/run-42 --key /etc/gate/gate.key
```

## A run

An agent adds `is_adult` with a test that only checks one adult, on a
branch off `main` (here with `XDG_STATE_HOME=/tmp/gatestate`):

```text
$ flot gate
FAIL  3 mutants, 2 caught, 1 missed  (HEAD 1259f2e9f1b2 since it left main at 47736559fd1f)
  - 1 of 3 mutants no test catches

src/lib.rs:7: replace is_adult -> bool with true
    -    age >= 18
    +    true /* ~ changed by cargo-mutants ~ */
  no test catches this mutation

output  /tmp/gatestate/flot/gate/15f5ad4fa8ff/1259f2e9f1b2-1796297699739
receipt  /tmp/gatestate/flot/gate/15f5ad4fa8ff/1259f2e9f1b2-1796297699739/receipt.json  (unsigned)
next  write or tighten a test that fails on each mutation above and passes on the code as committed, and commit it
      a mutant no test can tell apart from the code is a person's to allow: flot gate allow /tmp/gatestate/flot/gate/15f5ad4fa8ff/1259f2e9f1b2-1796297699739/receipt.json 'src/lib.rs:7: replace is_adult -> bool with true' --reason '…'
```

It exits 1. The header names where HEAD left the base (`git merge-base`),
which is where the base still is unless it moved on since. Below the
mutants, each changed file the gate did not judge is listed by what it is
(see [What it judges](#what-it-judges)): `unproven`, `deleted`, `left out`,
`excluded` and `other`. `output` is the directory the gate wrote to,
with cargo-mutants' log in it. With the test checking 17 and 18 as well,
committed:

```text
$ flot gate
PASS  3 mutants, 3 caught  (HEAD 975a152660c2 since it left main at 47736559fd1f)

output  /tmp/gatestate/flot/gate/15f5ad4fa8ff/975a152660c2-1796297706915
receipt  /tmp/gatestate/flot/gate/15f5ad4fa8ff/975a152660c2-1796297706915/receipt.json  (unsigned)

$ flot gate verify /tmp/gatestate/flot/gate/15f5ad4fa8ff/975a152660c2-1796297706915/receipt.json
VERIFIED  PASS  /tmp/gatestate/flot/gate/15f5ad4fa8ff/975a152660c2-1796297706915/receipt.json  unsigned: whoever can write the file could have written it
```

One commit more, even an empty one, and the same check exits 4:

```text
REFUSED  /tmp/gatestate/flot/gate/15f5ad4fa8ff/975a152660c2-1796297706915/receipt.json
  - HEAD differs: the receipt judged 975a152660c2, here it is 0a50ac136635
```

With `--key` the receipt is signed, and `flot gate verify --trust KEY`
refuses one not signed by that key.

While it runs, it tells each step on stderr, so a gate that runs long is
told from one that hangs: what it judges and where it writes, the mutants
of the change, the schemata built and the tests run unmutated on them, and
how many mutants the schemata and then cargo-mutants have tested, at most
every 5 s. Once nothing was told for a minute, it tells the step it is at
again, with how long the gate has run. Its stdout and exit code are the
same. On a change that adds `clamp`, whose tests take 2 s, with the
schemata built by a run before:

```text
gate  HEAD 9004fcf85ee3 since it left main at d4652f1546c9, budget 3600 s, output /tmp/gatestate/flot/gate/1026c2a03d8d/9004fcf85ee3-1796354176967
diff  9 mutants in 1 file
building  9 mutants as schemata
baseline  the tests run unmutated on the schemata
mutants  1/9 on the schemata, 1 caught
mutants  9/9 on the schemata, 6 caught
cargo-mutants  3 mutants, the tests unmutated first
cargo-mutants  3/3
```

`--json` prints the receipt led by `verdict`, `out`, the directory written
to, and `receipt_path`, where the receipt is, as
[`flot_gate`](#for-agents) replies; when the gate could not judge,
`{"verdict": "ERROR", "error": …}`. So `verdict` is in the same place on
all four.
`flot gate report RECEIPT --markdown` prints it as a pull request comment,
led by `<!-- flot-gate -->` so a later run can find and update it, and
saying who signed the receipt, or that it is unsigned; `--annotations`
prints it as GitHub workflow commands: `::error` on the line of each
mutant no test caught, `::warning` on each file unproven, with `%`, CR, LF,
and in a property `:` and `,`, escaped as actions/toolkit escapes them.
Either is its own format, so `report` refuses `--json`. It
does not check the receipt against the repository, `flot gate verify` does,
but refuses one that changed since it was written.

## Verdicts

| Verdict | Exit | When |
|---|---|---|
| `PASS` | 0 | the tests caught every mutant of the change, and no changed file is one no mutant can prove |
| `FAIL` | 1 | a mutant survived the tests, or its tests timed out or ran out of memory and the policy does not allow it |
| `UNPROVEN` | 2 | nothing shows the tests catch the change: no code changed, no changed file is code the policy judges (Rust outside `rust.code`, or code it excludes, each named in the reason), the change only moves code or changes comments, layout or tests, it only deletes code, none of its mutants built, the tests caught none, a changed file is one no mutant can prove, or the budget ran out with mutants untested |
| `ERROR` | 3 | the gate could not judge: the work tree holds what HEAD does not, the base names no commit or, unnamed, none is found, a shallow clone lacks the base or where HEAD left it, git or cargo is not on `PATH`, the work tree has no `Cargo.toml` at its top, cargo-mutants is missing or failed, the code does not build unmutated, the tests fail unmutated or run past `rust.timeout_secs` there, the run passed its budget before it tested a mutant, or a path the gate keeps outside the work tree is inside it |

`FAIL` comes before `UNPROVEN`: a mutant that survived is something to fix
whatever else the change holds. A timeout is not a catch: the tests did not
tell the mutant apart, they only did not end.

## What it judges

HEAD, committed: a work tree that holds a change or a file HEAD does not
(not ignored) is an `ERROR`, so the receipt's tree is the tree judged.
The change is what HEAD did since where it left the base (`git merge-base`),
so a base that moved on since does not count against it. A shallow clone,
as `actions/checkout` makes by default, may not hold the base or where HEAD
left it; the error then says the clone is shallow, and to fetch more history
(`git fetch --unshallow`, or `fetch-depth: 0`).

Of that diff, what no mutant could tell is left out, as flot's own
[mutation runs](flows.md#proofs-tested-against-mutants) leave it out: lines
only moved, changes only to comments or layout, and files of tests. Each
changed file then is one of these, all in the receipt's `scope`:

- **judged**: Rust cargo-mutants mutates, JavaScript and TypeScript
  with a `package.json` above it, which StrykerJS mutates
  ([JavaScript and TypeScript](#javascript-and-typescript)), Python with
  a `pyproject.toml`, `setup.py` or `setup.cfg` above it, which mutmut
  mutates ([Python](#python)), Go with a `go.mod` above it, which
  gremlins mutates ([Go](#go)), or Java with a `pom.xml` above it, which
  PIT mutates ([Java](#java)), its mutants tested;
- **unproven**, with why: a file the policy names for review (by default
  `build.rs`, `.cargo/**`, `rust-toolchain*`: they change what is built
  without code a mutant changes), code cargo-mutants does not mutate (in no
  library, binary or proc-macro target, as an example or a build script),
  a file with `#[mutants::skip]` in its code (not in a comment or a
  string), which hides code from the mutants,
  JavaScript or TypeScript with no `package.json` above it, Python with no
  project above it or that mutmut does not mutate, Go with no `go.mod`
  above it, Java with no `pom.xml` above it or that PIT makes no mutant
  of, or code in a language the gate has no mutation tester for yet,
  named with it ("flot gate has no mutation tester for Kotlin yet");
- **deleted**: deleted, or a file the change only deletes lines of. A
  change that only deletes is `UNPROVEN`: no mutant shows a test catches a
  deletion;
- **left out**: changed only in what no mutant could tell;
- **excluded**: by the policy's `exclude`;
- **other**: not code, such as docs, styles or configuration, and Rust the
  policy's `rust.code` does not name, JavaScript and TypeScript its
  `js.code` does not, Python its `python.code` does not, Go its
  `go.code` does not, or Java its `java.code` does not.

A file's language is told by its extension: JavaScript and TypeScript
(`.ts .tsx .mts .cts .js .jsx .mjs .cjs`), Python (`.py`), Go (`.go`), Java
(`.java`), Kotlin (`.kt .kts`), C# (`.cs`), Scala (`.scala`), PHP (`.php`),
Ruby (`.rb`), Swift (`.swift`), C (`.c .h`), C++ (`.cc .cpp .cxx .hpp
.hh`), Dart (`.dart`) and Elixir (`.ex .exs`). Rust, JavaScript,
TypeScript, Python, Go and Java have a tester, so a change to any of the
others that is not deleted or excluded is unproven.

A renamed file is a deletion and a new file: its new path is judged, what it
only moved is left out. Code behind a feature is built and tested, since the
policy builds with every feature unless it says otherwise; without, its
mutants are never compiled and none is caught.

## JavaScript and TypeScript

A changed `.ts`, `.tsx`, `.js` or another of the language's files is judged
by [StrykerJS](https://stryker-mutator.io), the project's own, in its
project: the nearest directory above the file whose `package.json` names
`@stryker-mutator/core`, else the nearest with a `package.json`. A
workspace whose top names StrykerJS is judged from its top; a package of it
that names StrykerJS itself is judged where it is, with the files of the
output that are its own named after it (`stryker-packages-web.log` for
`packages/web`). A file with no `package.json` above it in the work tree is
unproven. The project
names `@stryker-mutator/core` and its runner's plugin, as
`@stryker-mutator/vitest-runner`, in its `devDependencies`, and the gate
does not install them for it, so the version that judged is the one in the
lockfile and in the receipt's `engines` (`StrykerJS 10.1.1`).

The gate checks HEAD out into `scratch` in its output
directory, runs the policy's `js.install` (`npm ci`) once in each
directory its projects are installed from, the nearest to the project, it
or one above it, with a lockfile (`package-lock.json`, `yarn.lock`,
`pnpm-lock.yaml`, `bun.lock` and the like), else the project, and runs
StrykerJS in each project with a configuration it writes,
`stryker.config.json` in its output directory: the changed lines alone mutated (`mutate` with line
ranges, as `src/age.ts:4-6`), in place, since the checkout is the gate's
own, its JSON report written there too, nothing incremental, the policy's
`jobs` at once. The repository's own
`stryker.conf*` is not read, nor is the work tree's `node_modules`, and
nothing is written to the work tree. The checkout is removed once
StrykerJS is done. The configuration names StrykerJS's plugins: the entry
file of each `@stryker-mutator` package in the `node_modules` of the
project and of each directory above it, the nearest of each name, as Node
finds a package. StrykerJS itself looks for them only beside its own
package, where pnpm does not put them.

| StrykerJS | The gate |
|---|---|
| `Killed` | caught |
| `Survived`, `NoCoverage` | missed: no test caught it, or none ran its code |
| `Timeout` | timed out |
| `CompileError`, `RuntimeError` | unviable |
| `Ignored` | not counted |
| `Pending`, or a status it does not know | an `ERROR` |

Mutating in place also keeps StrykerJS from rewriting `tsconfig.json`
through TypeScript's API, which TypeScript 7 no longer has, so a project on
TypeScript 7 is judged too. The TypeScript checker is not run, for the same
reason: a mutant that does not type-check is tested as it runs.

## Python

A changed `.py` file is judged by [mutmut](https://github.com/boxed/mutmut),
the project's own, 3.10 or later, in its project: the nearest directory
above the file with a `pyproject.toml`, `setup.py` or `setup.cfg`. The
project names mutmut and pytest among its development dependencies, as
`[dependency-groups] dev = ["pytest", "mutmut"]`, and the gate does not
install them for it; the version that judged is in the receipt's `engines`
(`mutmut 3.10.0`). Files of tests (`test_*.py`, `*_test.py`, anything under
`tests/`) are left out; `conftest.py`, `pyproject.toml`, `setup.py`,
`setup.cfg`, `requirements*.txt`, `pytest.ini`, `tox.ini`, `noxfile.py`, the
lockfiles and `.python-version` are for review.

The gate checks HEAD out into `scratch` in its output directory, runs the
policy's `python.install` (`uv sync`) once in each directory its projects
are installed from (the nearest with `uv.lock`, `poetry.lock`, `pdm.lock` or
`Pipfile.lock`, else the project), and runs mutmut by `python.mutmut`
(`uv run --no-sync mutmut`) in each project, by the project's own
`[tool.mutmut]` settings, as `source_paths`. mutmut takes no lines to
mutate, so the gate runs it twice: asked for a mutant no name matches, it
makes the mutants of every file, runs the tests unmutated recording which
test reaches which function, and says nothing matches; the gate then reads
where each mutant is from mutmut's `mutants/*.meta` and asks for those on
the changed lines by name, `--max-children` the policy's `jobs`. mutmut
runs only the tests that reach a mutant's function, each mutant in a forked
process, so a project's tests are not run whole for each. A changed file
mutmut made no mutants of, as one outside its `source_paths`, is unproven.
A mutant's mutation is its change as a person reads it, `replace return
age >= ADULT with return age > ADULT in is_adult`, which stays when mutmut
numbers its mutants anew.

| mutmut | The gate |
|---|---|
| `killed` (exit 1, 3), `segfault` (-11) | caught |
| `survived` (0), `no tests` (5, 33) | missed: no test caught it, or none ran its code |
| `timeout` (24, 36, 152, 255, -24, -9) | timed out |
| `caught by type check` (37) | unviable |
| `skipped` (34) | not counted |
| `not checked`, once mutmut is done, or a code it does not name | an `ERROR` |

Tests that fail unmutated are an `ERROR` that shows mutmut's log.

## Go

A changed `.go` file is judged by
[gremlins](https://github.com/go-gremlins/gremlins) in its module: the
nearest directory above the file with a `go.mod`. gremlins is a program,
not a dependency of the module, so the gate runs the one the policy's
`go.gremlins` names (`gremlins`, from `go install
github.com/go-gremlins/gremlins/cmd/gremlins@latest`; `go tool gremlins`
for a module that pins it as a tool); the version that judged is in the
receipt's `engines` (`gremlins 0.7.0`). Files of tests (`*_test.go`) are
left out; `go.mod`, `go.sum`, `go.work`, `go.work.sum` and gremlins' own
`.gremlins.yaml` are for review.

The gate checks HEAD out into `scratch` in its output directory. gremlins
mutates the lines a git diff adds since a commit, so the gate makes the
module there a repository whose one commit holds each changed file without
its changed lines, and leaves the files as HEAD has them: since that
commit, the diff adds the changed lines alone. gremlins runs twice, by
`--diff HEAD`, with every mutator it has, those it leaves off by default
too (`&&`/`||`, `break`/`continue`, the bitwise operators and their
assignments swapped, `+=` and the like swapped or made `=`): once dry, which runs the tests unmutated for
their coverage and lists the mutants, and once to test them, `--workers`
the policy's `jobs`. A mutant's mutation is the operator it replaces, what
with, and the function, `replace >= with > in IsAdult`, and its code the
digest of its line.

| gremlins | The gate |
|---|---|
| `KILLED` | caught |
| `LIVED`, `NOT COVERED` | missed: no test caught it, or none ran its code |
| `TIMED OUT` | timed out |
| `NOT VIABLE` | unviable |
| `SKIPPED` | not counted |
| one listed but never tested once gremlins is done | an `ERROR` |

Tests that fail unmutated are an `ERROR` that shows gremlins' log.

## Java

A changed `.java` file is judged by [PIT](https://pitest.org) in its Maven
project: the nearest directory above the file with a `pom.xml`. The gate
checks HEAD out into `scratch` in its output directory and adds a profile,
`flot-gate`, to the project's `pom.xml` there: PIT's Maven plugin of the
policy's `java.pitest` with its JUnit 5 plugin of `java.junit5`, mutating
the classes of the changed files and those inside them, `threads` the
policy's `jobs`, writing its XML report into the output directory. The
profile's settings override any the project has for PIT, so they are the
gate's alone. Maven runs as the policy's `java.maven` names it (`mvn`, or
`./mvnw` for a project with the wrapper): `test-compile
org.pitest:pitest-maven:mutationCoverage`, with the profile, which runs the
tests unmutated first for their coverage. The version that judged is in the
receipt's `engines` (`PIT 1.30.2`). PIT mutates whole classes, so the gate
judges the mutants of the changed lines and leaves the rest. Files of tests
(under `src/test`) are left out; `pom.xml`, `.mvn/`, `mvnw` and Gradle's
build files are for review.

A mutant's mutation is PIT's description, without the method it names, and
the class and method, `changed conditional boundary in Age.isAdult`, and its
code the digest of its line.

| PIT | The gate |
|---|---|
| `KILLED` | caught |
| `SURVIVED` | missed: its tests ran it and none failed |
| `NO_COVERAGE` | missed: no test ran its code |
| `TIMED_OUT` | timed out |
| `MEMORY_ERROR` | out of memory |
| `NON_VIABLE`, `RUN_ERROR` | unviable |
| `NOT_STARTED`, `STARTED` once PIT is done | an `ERROR`; when the budget stopped it, untested |

PIT's filter `FSTATI` leaves out the code a class's static initialization
runs and what only it calls, since a static initializer runs once in a JVM,
before PIT puts a mutant in. That leaves out a lambda kept in a static
field of a type of the project's too, as each of commons-cli's
`Converter`s, though its tests run it as any other. So for a changed file
PIT made no mutant of on its changed lines, whose changed lines are in the
lines of its class's static initializer or a lambda it makes, as `javap
-p -l` reads them from the build (`javap.log`; a file whose classes it
cannot read is run again too), the gate runs PIT again on those files'
classes with the filter off (`pit-statics.log`), and judges
the mutants of their changed lines: one a test caught, or one no test ran,
as ever; one the tests ran and did not catch, which may be of code that ran
only before it was put in, proves nothing, and its file is unproven, naming
its lines. When that run fails, or the budget runs out in it, the file is
unproven, saying so. It costs a second run of PIT, only for such files: on
the 20 commons-cli changes of the study of public changes, 6 ran it, and
the 20 took 237 s together, against 301 s when every file with no mutant
on its changed lines ran it.

A changed file PIT makes no mutant of either way, as `package-info.java` or
one of only declarations, is unproven; PIT writes no report when it makes
no mutant at all, which the gate reads as none. Tests that fail unmutated, and code
that does not build, are an `ERROR` that shows Maven's log.

## The policy

The policy is a TOML file the orchestrator owns, outside the work tree, and
the only settings the gate takes. cargo-mutants runs with `--no-config`, so
`.cargo/mutants.toml` in the repository is not read, its variables
(`CARGO_MUTANTS_*`) are unset, and one build directory for every mutant
(`CARGO_TARGET_DIR`) is not shared. What the repository can do only makes
the verdict stricter: a changed `.cargo/` file or build script is unproven,
and so is a file with `#[mutants::skip]`. The receipt holds the digest of
the policy's bytes, and `flot gate verify` refuses a receipt judged by
another.

What holds for every language is at the top of the file; what holds for
Rust is in its `[rust]` table:

```toml
budget_secs = 1800
jobs = 3

[rust]
exclude_re = ["tests::"]
test_args = ["--", "--test-threads=4"]
```

| Key | Default | What |
|---|---|---|
| `review` | Rust's `build.rs`, `**/build.rs`, `.cargo/**`, `**/.cargo/**`, `rust-toolchain`, `rust-toolchain.toml`, JavaScript's `package.json`, lockfiles, `.npmrc`, `tsconfig*.json` and the configuration of StrykerJS, vitest, vite, jest, mocha and babel, Python's ([Python](#python)), Go's ([Go](#go)) and Java's ([Java](#java)) | files a change to which is unproven |
| `exclude` | `[]` | code files left unjudged (to cargo-mutants, `--exclude`) |
| `jobs` | one a core, as many as fit in memory, at most 8 | mutants tested at once, never more than 8 |
| `memory_mb` | 3072 | the MiB each process may hold, on Linux |
| `allow_timeouts` | `false` | whether a mutant whose tests timed out or ran out of memory may stand |
| `budget_secs` | 3600 | the seconds the whole gate may take, waiting for another gate of the work tree included; past it, the mutants left are untested ([Budget](#budget)) |
| `allow` | `[]` | mutants no test caught that a person accepts, each with a reason ([Allowing a mutant](#allowing-a-mutant)) |
| `rust.code` | `["**/*.rs"]` | the files that are Rust code |
| `rust.exclude_re` | `[]` | mutants left untested, as `--exclude-re`: where a person accepts one no test can tell apart |
| `rust.all_features` | `true` | build with every feature |
| `rust.features` | `[]` | the features to build with, with `all_features = false` |
| `rust.cap_lints` | `true` | let a mutant that only warns build, as `--cap-lints=true` |
| `rust.timeout_secs` | five times the unmutated tests, at least 20 | the seconds each mutant's tests may take, and the tests unmutated: past it they are an `ERROR`, since every mutant no test catches would time out |
| `rust.build_timeout_secs` | none | the seconds each mutant may take to build |
| `rust.test_args` | `[]` | passed on to `cargo test` after `--`, as `["--", "--test-threads=4"]` |
| `rust.schemata` | `true` | find the mutants a test catches first on [schemata](#schemata), leaving the rest to cargo-mutants |
| `rust.nextest` | `false` | cargo-mutants runs the tests with cargo-nextest, as `--test-tool=nextest`, each test in a process of its own; the receipt's `engines` names its version, and the gate is an `ERROR` when it is not installed. The schemata run the test binaries themselves either way ([Speed](#speed)) |
| `js.code` | each of `.ts .tsx .mts .cts .js .jsx .mjs .cjs`, anywhere | the files that are JavaScript or TypeScript code |
| `js.install` | `npm ci` | the command that installs the project in a checkout of HEAD outside the work tree |
| `js.runner` | the one whose `@stryker-mutator/<runner>-runner` the `package.json` names, else `command` (`npm test`) | StrykerJS's test runner |
| `js.timeout_ms` | StrykerJS's | the milliseconds each mutant's tests may take past what they took unmutated, as `timeoutMS` |
| `python.code` | `["**/*.py"]` | the files that are Python code |
| `python.install` | `uv sync` | the command that installs the project in a checkout of HEAD outside the work tree |
| `python.mutmut` | `uv run --no-sync mutmut` | the command that runs the project's mutmut there, as `.venv/bin/mutmut` for a project pip installs |
| `go.code` | `["**/*.go"]` | the files that are Go code |
| `go.gremlins` | `gremlins` | the command that runs gremlins in the module's directory of a checkout of HEAD outside the work tree |
| `java.code` | `["**/*.java"]` | the files that are Java code |
| `java.maven` | `mvn` | the command that runs Maven in the project's directory of a checkout of HEAD outside the work tree, as `./mvnw` |
| `java.pitest` | `1.30.2` | the version of PIT's Maven plugin the gate runs |
| `java.junit5` | `1.2.3` | the version of PIT's JUnit 5 plugin it runs the tests with |

An empty file is a policy of the defaults, and so is no `--policy`: the
receipt then holds the digest of no bytes, the same as an empty file's. A key the gate does not know is
refused, so a misspelled `allow_timeout` does not pass silently.

## Allowing a mutant

A mutant no test can tell apart from the code, an equivalent one, fails the
gate however good the tests are. A person who agrees adds an entry for it
to the policy, which the change under judgment cannot change:

```toml
[[allow]]
file = "src/lib.rs"
mutation = "replace > with >= in larger"
code = "sha256:…"
reason = "a == b returns the same value either way"
```

`code` is the digest of the code the mutant replaces, as the receipt's
mutant holds it; the line is not asked, so the entry holds as other code
moves it, and stops holding when that code changes. `flot gate allow
RECEIPT "src/lib.rs:7: replace > with >= in larger" --reason "…"` prints
the entry for a mutant of a receipt (with `--json`, as `{"allow": [...]}`);
it does not write the policy. An empty `--reason` is refused, and so is a
mutant the receipt does not have, naming the mutants of it no test caught
and the one nearest the name given. In the policy, an entry with no reason
is refused, and one no mutant of the change matches is fine: another
change may need it.

A mutant the policy allows, missed, timed out or out of memory, does not
fail the gate and is not counted as caught: a change whose only mutants
are allowed is `UNPROVEN`. The receipt's mutant holds the `allowed`
reason, and the report and the comment show each one with it:
`PASS  3 mutants, 2 caught, 1 allowed`.

## Budget

`budget_secs` bounds the whole gate. Once it has tested a mutant, a gate
whose budget runs out stops testing and judges what it tested: a mutant no
test caught is a `FAIL` all the same, and otherwise the verdict is
`UNPROVEN`, saying ``tested 120 of 199 mutants within the budget of 1800
s, the policy's `budget_secs`; 79 untested``. The receipt lists each mutant left
in `untested`, as `file:line: mutation`, and none of them in `mutants`.
cargo-mutants tests them in the order they are in the source, so the same
budget leaves the same ones untested. StrykerJS reports only once it has
tested every mutant, so the gate has it write each event as it comes
(its `event-recorder` reporter, into `stryker-events` in the output): the
mutants it planned and each it tested, which is what the gate judges when
the budget stops it. It tests several at once, as they come, so which are
left untested can differ from one run to the next. mutmut writes what each
mutant came to as it comes, which the gate reads the same way. A budget that runs out before a
mutant is tested, as while the code builds or the tests run unmutated, is
an `ERROR` that says which step it ran out in.

## Shards

`flot gate --shard k/n` tests only every `n`th of the change's mutants,
from the `k`th (counted from 0), as cargo-mutants lists them, so each shard
has mutants of every file; of Python, every `n`th of those mutmut lists of
the changed lines, across the projects in turn. StrykerJS lists none before
it tests them, gremlins none but of the lines it is given, and PIT none but
of whole classes, so of JavaScript, TypeScript, Go and Java a shard is every `n`th run of changed lines,
which may leave a shard none. Its receipt says which shard it is in
`shard` (`k`, `n`, how many mutants of Rust and Python the change has,
`planned`, and the digest of their names and of the runs of JavaScript,
TypeScript, Go and Java, `planned_digest`), and its first line is led by `SHARD
0/4`.
It is no verdict on the change: the run exits 0 once the receipt is
written, and `flot gate verify` refuses it, saying to merge the shards.

`flot gate merge --out DIR [--policy PATH] [--key PATH] [--trust KEY]
RECEIPT...` merges the receipts of every shard into one receipt in `DIR`,
empty or not there yet, and exits as its verdict, judged anew by the policy
from all their mutants: the verdict one gate of them all would come to. It
refuses a receipt that changed since it was written, one not signed by
`--trust`, one judged by another policy than the one given, and shards that
are not of one judgment, as of another HEAD, base, change, policy, flot or
number of shards, or that miss a shard or give one twice, or whose mutants
of Rust and Python, tested or not, are not as many as the change has. The merged
receipt holds the digests of the shards' receipts in `merged_from`, and
`jobs` and `duration_ms` as all the shards together ran: their jobs summed,
the longest shard's time. [In CI](ci.md#the-gate-action), the gate action
runs a shard on each runner of a matrix and merges them.

## The receipt

`--out` is a directory outside the work tree, empty or not there yet, that
the gate claims as it starts: a second gate given the same one refuses it.
Without it, a new one under the state directory,
`flot/gate/<work tree's digest, 12>/<HEAD, 12>-<unix ms>`, with `-1`, `-2`
after it when two gates start in the same millisecond, refused like a
named one if it is inside the work tree. It
holds `receipt.json`, the diff the mutants were made of (`changes.diff`),
cargo-mutants' output (`mutants.out/`) and its log (`cargo-mutants.log`),
and what each step of the schemata took (`schemata.log`). An `ERROR` from
the tests unmutated or the budget names the log that says more:
`schemata.log`, `cargo-mutants.log`, or, when the code does not build or a
test fails or runs past its time unmutated, cargo-mutants' log of the tests
unmutated, `mutants.out/log/baseline.log`. The receipt:

```json
{
  "receipt": {
    "schema": "flot-gate-receipt-v3",
    "tool": "flot 0.2.14",
    "engines": ["cargo-mutants 27.1.0"],
    "base": { "rev": "main", "commit": "76ef5fe8b2c8cee35afc1e96c2a155f7eb56f82b", "merge_base": "76ef5fe8b2c8cee35afc1e96c2a155f7eb56f82b" },
    "head": { "commit": "a682ebdd94673f693c15e51a0def0e5a190421c7", "tree": "103a7626ed6743af0a7e96ff6a787c8c022728b7" },
    "diff_digest": "sha256:…",
    "policy_digest": "sha256:…",
    "verdict": "PASS",
    "reasons": [],
    "mutants": [
      { "file": "src/lib.rs", "line": 7, "mutation": "replace >= with < in is_adult", "language": "rust", "code": "sha256:…", "result": "caught" },
      { "file": "src/lib.rs", "line": 7, "mutation": "replace is_adult -> bool with false", "language": "rust", "code": "sha256:…", "result": "caught" },
      { "file": "src/lib.rs", "line": 7, "mutation": "replace is_adult -> bool with true", "language": "rust", "code": "sha256:…", "result": "caught" }
    ],
    "timed_out": [],
    "unviable": [],
    "untested": [],
    "budget_secs": 3600,
    "scope": { "judged": ["src/lib.rs"], "unproven": [], "deleted": [], "left_out": [], "excluded": [], "other": [] },
    "jobs": 1,
    "duration_ms": 919
  },
  "digest": "sha256:…",
  "signature": { "key": "ed25519:…", "signature": "…" }
}
```

A mutant's `result` is `caught`, `missed`, `timeout`, `out_of_memory` or
`unviable`; one no test caught carries its `diff`, and `allowed`, why,
where the policy allows it. Its `code` is the digest
of the code it replaces, the same while other code moves. `engines` names
each mutation tester that ran, sorted. A receipt of another `schema` is not
read: `flot gate verify` and `flot gate report` say which, and the gate has
to run again. [Trusting the gate](trust.md#checking-a-receipt-without-flot)
gives the bytes the digest and signature cover, and checks them without flot. `diff_digest` is of
`git diff --raw` from the merge base to HEAD, the same whatever git is
configured to show.

`--key PATH` signs it with an Ed25519 key, `flot gate key PATH` makes one
and prints its public key (with `--json`, `{"path": …, "public_key": …}`);
keep it where the agent cannot read it. Without a key, `signature` is
`"unsigned"`: the digest still shows an edit that did not write it anew, but
anyone who can write the file could have written it.

`flot gate verify RECEIPT [--policy PATH] [--trust KEY]` (without
`--policy`, the default policy) refuses, exiting 4,
a receipt that changed since it was written, a signature that does not
verify, one by a key other than `--trust` (or none where `--trust` names
one), a shard's receipt, a policy whose digest differs, a `budget_secs` other than the policy's, a verdict or reasons its mutants and
scope do not come to (as from a gate of another version: run it again), a mutant marked allowed that the policy does not allow or the
reverse, and a repository where HEAD, its tree,
where HEAD left the base, or the change differs, or where the work tree
holds what HEAD does not. Committing what it holds would make another HEAD,
so the refusal says to stash it (`git stash --include-untracked`) or remove
it, or to verify in a clean checkout of the receipt's HEAD. A receipt that
holds exits as its verdict.
With `--json` it prints `verified`, `verdict`, `signer` and `refusals`,
`verdict` being the receipt's when it holds and `REFUSED` when it does
not, whatever the receipt says.

## Running it outside the agent

The gate keeps its policy, its output and its key outside the work tree
and refuses to start otherwise, but where it runs is the orchestrator's to
choose. The tests it runs are the repository's code: run the gate as a user,
or in a sandbox, whose files the agent cannot write, so a test cannot reach
the key or the receipt, and check the receipt with `flot gate verify` and a
pinned `--trust` key before merging on it.

## Speed

Only the change is mutated, and the mutants of it are listed before any is
tested: a change with none is judged without building one. Measured once,
on flot's own commit `2e9c281` since `73c686d` (18 files, 458 lines added,
19 deleted; 183 added lines left once what was only moved or of tests was
left out), held to 4 cores of an Intel Core Ultra 7 265K under WSL2, with
`jobs = 3`, and in `[rust]` `exclude_re = ["tests::"]` and `test_args = ["--",
"--test-threads=4"]`: 39 mutants, 32 caught and 7 unviable, `PASS`, in
2 min 57 s wall clock (the receipt's `duration_ms` 168771), the unmutated
build and tests taking 14 s and 15 s of it.

The [schemata](#schemata), measured once on the same machine and limits, on
flot's `d59a947` since `2e9c281` (cargo-mutants listed 199 mutants), with
`jobs = 3` and `exclude_re = ["tests::"]`: with `schemata = false`,
1089 s wall clock (`duration_ms` 1055173); with the schemata and their cache
already built by a run before, 340 s (`duration_ms` 331951), the schemata
catching 171 and cargo-mutants testing the 28 left (27 that did not build,
one in no function). The run that built the cache from nothing took 756 s.
Both receipts list the same 199 mutants with the same results.

Running a binary's tests alone first (see [Schemata](#schemata)), measured
on the same change, machine and policy: 196 s from nothing (340 s before)
and 177 s with the cache built (318 s before), the same 199 mutants with the
same results. The 703 tests of the binaries a thread or process reached
took 25 s alone, and no mutant ran a whole binary any more (23 did, 506 s of
the mutants' test time), so the schemata tested their 171 mutants in 38 s
instead of 207 s. Most of what is left is cargo-mutants: its own unmutated
build and tests (38 s) and the 27 mutants that did not build as schemata.

Beside cargo-mutants alone, on the same change, machine and limits, with
`-j 3` and the gate's arguments (`--all-features --cap-lints=true
--exclude-re tests::`): `cargo mutants --in-diff` took 1175 s, and 722 s
with `--test-tool nextest` (cargo-nextest 0.9.152), both 172 caught and 27
unviable; `flot gate` 197 s from nothing and 176 s with the cache built, the
same results. flot's tests took 23 s under `cargo test` and 19 s under
`cargo nextest run`. `rust.nextest` is for what cargo-mutants tests: every
mutant with `schemata = false`, else what the schemata leave, which on this
change was its unmutated tests and one mutant, the rest not building.

## The checkout

Every tester but cargo-mutants runs in a checkout of HEAD in `scratch` in
the gate's output directory, removed when the gate ends: a clone of the
repository that shares its objects (`git clone --shared`), with HEAD's
commit checked out. It is a repository as CI's checkout is, so a project
that reads its version from git, as setuptools-scm and hatch-vcs do,
installs there; and it writes nothing to the work tree's repository, which
neither the clone nor its removal changes. Work not committed is not in it.

## Schemata

Before cargo-mutants, on Unix, the gate builds every mutant of the change at
once, as mutant schemata (Untch, Offutt and Harrold, ISSTA 1993): each
function with mutants becomes a `match` on the mutant a process runs, read
from `FLOT_SCHEMATA_MUTANT`, an arm for each and the body as it was for any
other. The code is put back as it was before any test runs, so a test that reads
it reads it as committed. The schemata run the test binaries themselves, in
the environment `cargo test` gives them: the package's `CARGO_MANIFEST_DIR`
and `CARGO_PKG_NAME`, and the `[env]` of cargo's configuration
(`.cargo/config.toml` in the work tree and above it, then cargo's own), a
variable already set kept unless the entry says `force`, and a `relative`
one a path. The tests run unmutated one test binary at a time, the one of
the fewest tests first, noting which test reached which function. A
function reached by a thread a test started, or by a process it ran (a
CLI's tests running its binary), is reached by no test by name, and a
mutant of it runs the binary whole. After each binary, the mutants it
reached are tried on it, as its tests reached them, each stopped at the
first test libtest says failed, for as long as its tests took unmutated
and 2 s at least: most that a test catches, one does at once. A try cut
short at that time catches nothing, and its mutant is left open. The next
binary runs only for the mutants left, so when one binary's tests catch
every mutant, the others never run: a test of theirs that fails is not run,
nor told, as with the tests near the change below. A mutant every binary
that reached it ran to the end on, no test failing, is not run again: that
tells no more. The policy's `rust.timeout_secs` bounds the runs unmutated of
all the binaries together. When two mutants or more left open after every
binary would still run a test binary whole, each test of that binary runs
alone, unmutated, tracing into a directory of its own, so whatever it
started is its own; the function is then the tests' that reached it alone,
and the whole binary's still when none did, when one of the binary's tests
fails alone, or when the budget runs out before they have all run. Each
mutant left open then runs on the tests that reached its function, in every
binary. On this repository, on 4 CPUs with the cache warm, a one-line change
to `src/core/words.rs`, whose 3 mutants the tests of the CLI's binary caught
on their first try, took the gate 9.9 s instead of 65.9 s: the library's 745
tests no longer ran, nor 946 tests alone. Tests run alone
as many at once as libtest runs them in their binary: `RUST_TEST_THREADS`
as cargo's `[env]` or the gate's environment sets it, else one a core. Each
mutant's tests run with that many threads shared among the mutants run at
once (the policy's `jobs`), one at least, unless `rust.test_args` sets
`--test-threads`; a project that runs its tests one at a time
(`RUST_TEST_THREADS = "1"`) has them run one at a time here too.

The tests near the change run before the whole of them: those whose names,
which libtest gives as the path of their module, are in a module a mutant
is in, as `core::words::tests::counts` is for a mutant of
`src/core/words.rs` in a crate whose root is `src/lib.rs`. They run
unmutated, tracing, then on each mutant they reached; what a thread no test
is named for reached, one of them did. When they catch every mutant, the
whole of the tests never runs, which in a large crate is most of the
gate's time. The rest of the mutants run as above. A mutant in a binary's root file, as `src/lib.rs`, is near
no test of it, as all are in its module; a binary is left out of this when
all its tests, or more than 100, are near. When the
tests near fail unmutated, or cannot be run, nothing is concluded from
them, and the whole of the tests runs as before. So when the tests near the
change catch every mutant, a test elsewhere that fails is not run, nor
told: the gate judges mutants, and the tests are the test step's to run.
On this repository, on 4 CPUs with the cache warm, a one-line change to
`src/core/mutants/pit.rs`, whose 7 tests near it caught its 5 mutants, took
the gate 3.0 s instead of 33.6 s; one to `src/core/words.rs`, which has no
tests of its own, took as long as before (63 s and 68 s).

This only ever says a test caught a mutant, or that a mutant does not
build: a test failed, in time, saying so, not for want of memory; or the
compiler refused a mutant's `Default::default()` of a type that has none,
which it refuses built alone just the same, so the mutant is unviable and
cargo-mutants does not build it again. Every other mutant goes to cargo-mutants, which
tests it as it always did: one no test reached, or none of those caught; one
in a function the schemata cannot hold, such as a `const fn`, or whose arm
does not build (the gate puts back what the compiler refuses and builds
again); and every mutant, when `rust.test_args` passes cargo anything before
`--`, or the tests fail unmutated on the schemata. What each step took, and
a failure of the schemata, which is not an `ERROR`, are written to
`schemata.log` in the output. The receipt's
`engines` holds `flot schemata` when they caught any or found one unviable. The tests unmutated
run there in `rust.timeout_secs`, when the policy sets it, and the budget
otherwise: past it the gate is an `ERROR` at once, before any mutant runs,
naming the tests that had not ended when libtest names them.

The build tells which files it compiled: rustc writes beside each crate the
files it was built from, as `cfg` left them. A changed file of a package
whose tests the build built, which none of those names while they name
another file of its package, is one a `cfg` leaves out here, as
`#[cfg(windows)] mod windows;` does on Linux: no test here runs its code, so
none could catch its mutants, which cargo-mutants would only report missed.
Its mutants are not tested, and the file is unproven, so the verdict is
`UNPROVEN`; gate it on a platform, or with the features, that build it.
`schemata.log` ends with the files so left out.

A `cfg` can leave out code inside a file that is built, too: a function, a
module behind `#[cfg(target_feature = "avx2")]`, a statement, a block, a
`match` arm or a field; and `if cfg!(..)` never runs its block where its
predicate is false, nor its `else` where it is true. When mutants are left
that no test caught, the gate reads from each one's file which `cfg`s hold
at it: the predicate of each `#[cfg]` over what the attribute is on, of each
`#![cfg]` over what it is in, of `if cfg!(..)` over its block and its
negation over its `else`s. Whether they hold here it asks of the compiler:
it adds to the end of each such file a `macro_rules!` that no code uses,
and one behind each set of `cfg`s found in it, `#[cfg(all(..))]`, and runs
`cargo check --all-targets --keep-going` on the copy, with the policy's
features. The compiler warns of each unused macro it compiles, once for
each target that compiles it; a warning, not an error, so the crate builds
and the binaries, tests and examples that use it are checked too. A mutant
is in code left out when its file's macro was warned of and that of its
`cfg`s was not, or when a `#![cfg]` at the top of its file holds over all
of it and not even the file's macro was. Its mutants are not tested, and
its file is unproven, naming their lines; the check is noted in
`schemata.log`. When no `cfg` holds at any of them, nothing is checked;
when the check fails, or warns of none, nothing is concluded and
cargo-mutants tests the mutants as before. Where the text leaves unclear
what an attribute is on, the gate takes it to end early, so a mutant is
held by fewer `cfg`s, not more: of the 62,917 `cfg` attributes in 13,018
files of 355 crates, it took none to reach past what `syn` parses it to be
on, and each of the 2,021 blocks and `else`s of `if cfg!(..)` that `syn`
parses (the rest are in macros' input) where `syn` has it.

The copy they are built in and its build directory are kept between runs,
under `$XDG_CACHE_HOME/flot/gate/<work tree's digest, 12>` (`~/.cache`;
`%LOCALAPPDATA%\flot\cache\gate` on Windows, where they are not used yet),
so a run rebuilds only what changed since the last.

## For agents

An agent connected to [`flot mcp`](mcp.md) calls the gate itself with
`flot_gate`, which needs no flow and runs at the top of the work tree: the
reply is the receipt, its `verdict`, where it was written, and `next`, what
to do on that verdict. The receipt is unsigned, since no key is the agent's;
it shows the agent where its tests fall short, and the merge is still
decided by a gate the orchestrator runs, such as the
[gate action](ci.md#the-gate-action). `flot_gate_verify` checks a receipt.
In Claude Code, the plugin's
[`flot-gate`](../plugins/claude-code/skills/flot-gate/SKILL.md) skill has
Claude commit and call `flot_gate` before it says a change is tested, and
work on `FAIL` until it passes.

Register the server once per host ([MCP server](mcp.md#register-flot-with-your-agent)):

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

Cursor reads servers from `.cursor/mcp.json` in the project, or
`~/.cursor/mcp.json` for every project (not among the hosts tested in
[MCP server](mcp.md#tested-with)):

```json
{ "mcpServers": { "flot": { "command": "flot", "args": ["mcp"] } } }
```

Codex and Cursor have no skill or hook from flot: paste the prompt below
into their instructions (`AGENTS.md`, `.cursor/rules`).

In Claude Code, the plugin's hook keeps the agent from passing the gate
other than by testing: in a repository whose workflows use the gate
action, or where a flow is, it denies changing those workflows, the policy
they give the action and `.cargo/mutants.toml`, and an edit or a command
line that adds `#[mutants::skip]` to Rust code. The gate would not count
either (it takes a file with `#[mutants::skip]`, or a change to `.cargo/`,
for `UNPROVEN`, and runs cargo-mutants with `--no-config`), so the hook only
saves the agent the try. Real output, in a repository whose workflow gives
the action `policy: .github/flot-gate.toml`:

```text
$ flot guard .github/flot-gate.toml .cargo/mutants.toml src/lib.rs
protected  .github/flot-gate.toml: it is the gate's policy, which says what the gate judges and which mutants it allows
protected  .cargo/mutants.toml: it configures cargo-mutants, which can keep code from the mutants: a flow's mutants step reads it, and the gate takes a change to it for UNPROVEN
$ flot guard --command "sed -i 's/^pub fn/#[mutants::skip] pub fn/' src/lib.rs"
refused    sed -i 's/^pub fn/#[mutants::skip] pub fn/' src/lib.rs: it adds `#[mutants::skip]`, which hides code from the mutants: the gate cannot judge a file with it, and a flow's mutants step makes no mutant of that code
```

Paste this into an orchestrator's prompt for the agent whose work is gated:

```text
Your commit is merged only if `flot gate` passes on it. The gate changes the
code you changed, one small change at a time, and runs the tests on each; it
passes only if a test fails on every change.

- Commit everything before you finish. Uncommitted or untracked files make
  the gate an ERROR.
- On FAIL, each "no test catches this mutation" names a file, a line and the
  change a test did not catch. Write or tighten a test that fails on that
  change and passes on your code. Do not change the code only to make the
  mutant go away.
- On UNPROVEN, the reason says why nothing showed the tests catch the change:
  add code with tests, or, for a changed build script or `.cargo/` file,
  leave it for a person to review.
- Never edit, move or create the gate's policy, its output or its key, never
  add `#[mutants::skip]` or a `.cargo/mutants.toml`, and never weaken or
  delete a test to make the gate pass. A person decides what the policy
  excludes.
```

## cargo-mutants

The mutants are cargo-mutants': it lists them, and builds and tests each
the schemata did not show caught, in a copy of the tree, recording each
outcome; the gate reads its `outcomes.json`. The copy is in a directory of
the gate's own under the system's directory for temporary files, which the
gate removes once cargo-mutants ends, stopped at the budget too. What flot adds is around it: the policy is
the orchestrator's, not the repository's, with cargo-mutants' own config
and variables kept out; a verdict of four, where no mutant, none that built,
a changed build file and a deletion are `UNPROVEN` instead of a pass with
nothing tested; the change it mutates, without what only moved or changed
comments, layout or tests; and a receipt bound to the commit, tree, diff
and policy, signed, that `flot gate verify` checks against the repository.

A gate killed outright (SIGKILL, `timeout -s KILL`, a CI job cancelled)
writes no receipt, and leaves nothing running: on Linux and macOS its
lifeline stops cargo-mutants, the `cargo test` it started in a group of
its own, and the schemata's tests, an endless mutant's among them
([Execution](flows.md#execution)).

## Limits

- It proves the tests catch a change, not that the code is right. A test
  that asserts wrong behavior catches every mutant of it.
- It tests only the mutants cargo-mutants makes. A change it has no
  mutation for is not tested: a changed line with none counts for
  nothing, and a change with none at all is `UNPROVEN`.
- A mutant can be equivalent: a change no test could tell apart, as `>=`
  for `>` in a `larger(a, b)` that returns `a` or `b`, the same value when
  they are equal. It fails the gate until a person allows it in the policy
  ([Allowing a mutant](#allowing-a-mutant)).
- Code for another platform than the one the gate runs on is not built
  there, so no test catches its mutants, as with a feature not built. On
  Unix, code a `cfg` leaves out, or `if cfg!(..)` never runs, is unproven
  ([Schemata](#schemata)). A `cfg` the source does not show, as one inside
  a macro's input (`cfg_if!`) or one a build script sets only on some
  targets, is told only when it is on what holds the mutant. Without the
  schemata (on Windows, or with `rust.schemata = false`) every mutant a
  `cfg` leaves out is missed.
- It judges Rust, JavaScript, TypeScript, Python, Go and Java; a change to
  code in another language is unproven. When the budget runs out while
  StrykerJS, mutmut, gremlins or PIT tests one project, the gate judges what it
  tested there, but a project it has not started then is an `ERROR`. A
  shard of JavaScript, TypeScript, Go and Java is of runs of changed
  lines, not of mutants, so shards may hold very different numbers of
  them ([Shards](#shards)).
- gremlins mutates operators alone (arithmetic, comparisons, bitwise
  operators, `&&` and `||`, `++` and `--`, assignments, `break` and
  `continue`): a changed line
  with none of them, as one that only calls a function, has no mutant, and
  a change to Go of only such lines is unproven.
- Java is judged in Maven projects alone: the files of a project Gradle
  builds, with no `pom.xml` above them, are unproven, and the gate is an
  `ERROR` when nothing else it judges is at the top of the work tree.
