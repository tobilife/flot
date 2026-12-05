# Trusting the gate

This page is for deciding whether `flot gate` can be a required check on
your pull requests. It answers four questions:

- [What stays fixed](#what-stays-fixed) from one release to the next.
- [Which way it fails](#which-way-it-fails) when it meets something it
  cannot judge, and what it does not see.
- [What an agent can and cannot get past](#what-an-agent-can-and-cannot-get-past).
- [How to check a receipt without flot](#checking-a-receipt-without-flot).

It covers the gate only. Flows (`flot run`, `flot verify`) are a separate
part of flot with their own formats, not covered here.

## What stays fixed

| Surface | Fixed as |
|---|---|
| Verdicts and exit codes | `PASS` 0, `FAIL` 1, `UNPROVEN` 2, `ERROR` 3; `flot gate verify` exits 4 when it refuses a receipt |
| The receipt | the format `flot-gate-receipt-v3`: its fields ([The receipt](gate.md#the-receipt)) and the bytes its digest and signature cover ([below](#checking-a-receipt-without-flot)) |
| The policy file | its keys and what each means ([The policy](gate.md#the-policy)); a key the gate does not know is refused |
| The commands | `flot gate`, `verify`, `report`, `allow`, `key`, `merge` and their flags, as `--help` lists them |
| The gate action | its inputs and outputs ([The gate action](ci.md#the-gate-action)) |

Until 1.0, a release that removes, renames or changes the meaning of any of
these moves the minor version (0.7 to 0.8), and its changelog entry starts
with **Breaking**. Adding a key, a flag or an input does not. A release
that changes the default of a policy key, such as the budget or the version
of PIT the gate runs, also moves the minor version, since the same change
can then get a different verdict. Every other release moves only the patch
version.

What can change in any release: the wording of messages and reasons, how
long the gate takes, and which mutants a mutation tester makes when you
install a newer one.

**Receipts across versions.** A flot reads only receipts of its own format:
`flot gate verify` refuses another and says to run the gate again. No
receipt is ever migrated. Within one format, `verify` judges the verdict
again from the receipt's mutants and scope, and refuses a receipt whose
verdict a later flot would judge differently. So verify a receipt with the
release that wrote it; the action installs the release of its tag unless
told otherwise. A test (`a_receipt_s_bytes_digest_and_signature_are_those_docs_trust_md_publishes`
in `src/core/gate/tests/receipt.rs`) checks the bytes of the
[test vector](#test-vector) below, so a change to the format cannot land by
accident.

## Which way it fails

The gate passes a change only when a test caught a mutant of it, no mutant
got through, none was left untested, and no changed file is one it cannot
judge. Anything it cannot judge is `UNPROVEN` or `ERROR`, never `PASS`.
Property tests check this of the verdict for any mix of results
(`only_a_caught_mutant_counts_for_the_tests` in `src/core/props/gate.rs`,
`no_verdict_passes_a_change_with_a_file_it_cannot_judge` in
`src/core/gate/tests/unjudged.rs`).

| It meets | Verdict |
|---|---|
| code in a language it has no mutation tester for (Ruby, C#, Kotlin, …) | `UNPROVEN`, naming the file |
| code whose project it cannot find (no `package.json`, `pyproject.toml`, `go.mod` or `pom.xml` above it) | `UNPROVEN`, naming the file |
| a build file: `build.rs`, `.cargo/`, a lock file, `package.json`, … (the policy's `review`) | `UNPROVEN`, naming the file |
| a file with `#[mutants::skip]` | `UNPROVEN`, naming the file |
| a change with no mutant, or only deletions | `UNPROVEN` |
| mutants none of which built | `UNPROVEN` |
| the budget running out after some mutants were tested | `FAIL` if one got through, else `UNPROVEN`, listing the untested |
| the budget running out before any mutant was tested | `ERROR` |
| code that does not build, or tests that fail, unmutated | `ERROR` |
| a mutation tester that crashes or writes no results | `ERROR` |
| uncommitted changes, a shallow clone, a base it cannot find | `ERROR` |
| flot's own faster path (schemata) failing | not a verdict: the mutants go to the mutation tester as usual |

In the gate action, `UNPROVEN` passes the job with a warning unless you add
it to `fail-on`: `fail-on: fail,error,unproven`.

### What it does not see

These are the ways a change can pass with part of it untested. Each is
listed in the gate's output, under `left out` or `other`, so read those
lines as you would read the diff.

1. **Changed lines with no mutant.** A file the gate judges can hold
   changed lines no mutation tester mutates, such as a call with a new
   argument or a new string. Those lines count for nothing; the file's
   other mutants decide. `cargo mutants --in-diff` works the same way.
2. **Files in no language it knows.** A `.sh`, `.yaml`, `.sql` or template
   file is listed under `other` and does not affect the verdict, unless the
   policy names it in `review`, which makes it `UNPROVEN`.
3. **Files named like tests.** A file under a directory named `tests`,
   `test` or `__tests__`, or named `tests.rs`, `x_test.go`, `test_x.py`,
   `x.test.ts` or `x.spec.js`, is taken for tests and left out. Code in
   such a file is not judged. A file is taken for tests only when its path
   says so: a property test checks that no other path is
   (`only_a_path_that_says_test_is_left_out_as_one` in
   `src/core/mutants/changes/tests/inert.rs`).
4. **Comments and layout.** In Rust, Java and C#, a changed line that only
   moves code or changes comments or whitespace is left out. In other
   languages every changed line counts.
5. **The Claude Code hook fails open.** The plugin's hook runs
   `flot guard --hook || true`, so if flot is missing or crashes, the
   agent's call goes through. The hook is a convenience for the agent; the
   check that holds is the one in CI.

And the limit of every mutation gate: it shows the tests catch a change to
the code, not that the code is right. A test that asserts the wrong
behavior catches every mutant of it.

### What the verdict depends on

The verdict rests on git, flot's reading of the diff (`src/core/mutants/changes`),
its sorting of changed files (`src/core/gate/scope.rs`), the mutation
testers (cargo-mutants, StrykerJS, mutmut, gremlins, PIT), the schemata
for Rust on Linux and macOS (`src/core/gate/schemata.rs`), the process
limits that time out a mutant's tests (`src/engine/exec`), and the receipt.

It does not use the shell and PowerShell readers, the Landlock sandbox,
the run store or signing keys of flows. The shell readers serve the guard,
which the Claude Code hook and flows use.

## What an agent can and cannot get past

| An agent | What happens |
|---|---|
| weakens or deletes a test | the mutants it caught get through: `FAIL` |
| changes the policy in its pull request, to raise the budget or allow its mutant | the action reads the policy as the base branch has it; the change applies only once a person merges it |
| runs `flot gate` itself with a policy of its own | proves nothing to CI, which runs the gate with your policy |
| adds `.cargo/mutants.toml` or sets `CARGO_MUTANTS_*` | ignored: cargo-mutants runs with `--no-config`, those variables unset |
| marks code `#[mutants::skip]` | the file is `UNPROVEN` |
| changes a build script, `.cargo/` or the toolchain | the file is `UNPROVEN` |
| edits a receipt | its digest no longer matches, and a signed one no longer verifies; `flot gate verify` refuses it |
| hands over a receipt of another commit | `flot gate verify` checks HEAD, its tree, where it left the base, the diff and the policy against the repository |
| says a mutant cannot be caught | only a person can allow it, by adding it to the policy with a reason |
| changes the workflow that runs the gate | **not stopped by flot**: a pull request runs its own workflow file. Make the gate's job a required status check, and protect `.github/` with a `CODEOWNERS` entry |
| moves code into a file named like a test | **not stopped**: the file is listed under `left out` |
| writes tests that assert what the code does, right or wrong | **not stopped**: see the limit above |
| kills the gate | no receipt is written, and the action reports `ERROR` |

**Who needs signatures.** A receipt's signature matters only when the gate
runs somewhere other than where the merge is decided: an orchestrator that
runs agents and collects their receipts, or a CI job whose receipt another
system checks. If you run the gate action on your pull requests and make
its job a required check, the job's result is the check, and you need no
keys.

## Checking a receipt without flot

The gate writes `receipt.json` as an envelope of three fields: `receipt`,
`digest` and `signature`.

- `digest` is `sha256:` followed by the hex SHA-256 of `receipt` as
  canonical JSON: the keys of every object sorted, no whitespace, UTF-8,
  non-ASCII characters as they are, and only `"`, `\` and control
  characters escaped, as JSON requires. Every number is an integer.
- `signature` is `"unsigned"`, or a key and a signature. The key is
  `ed25519:` followed by the 32-byte public key in hex. The signature is
  the 64-byte Ed25519 signature (RFC 8032), in hex, of the UTF-8 text
  `flot-gate-receipt-v3`, a line feed, and the digest.

The digest, with jq and sha256sum:

```bash
printf 'sha256:%s\n' "$(jq -cjS .receipt receipt.json | sha256sum | cut -d' ' -f1)"
jq -r .digest receipt.json
```

The digest and the signature, with Python and its `cryptography` package:

```python
import hashlib, json, sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

envelope = json.load(open(sys.argv[1]))
text = json.dumps(envelope["receipt"], sort_keys=True, separators=(",", ":"), ensure_ascii=False)
digest = "sha256:" + hashlib.sha256(text.encode()).hexdigest()
assert digest == envelope["digest"], "the receipt changed since it was written"
signature = envelope["signature"]
if signature != "unsigned":
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(signature["key"].removeprefix("ed25519:")))
    key.verify(bytes.fromhex(signature["signature"]), f"flot-gate-receipt-v3\n{digest}".encode())
print(envelope["receipt"]["verdict"], signature if signature == "unsigned" else signature["key"])
```

This shows the receipt is as it was written, and by which key. Whether it
is a receipt of your repository's commit, with your policy, is what
`flot gate verify` checks.

### Test vector

This receipt is signed with a secret key of 32 bytes, each 7. Both checks
above accept it.

```json
{
  "receipt": {
    "schema": "flot-gate-receipt-v3",
    "tool": "flot 0.7.0",
    "engines": [
      "cargo-mutants 27.1.0"
    ],
    "base": {
      "rev": "main",
      "commit": "230a34d0e8937b3f4e4c2a7a0b1fb2d0f4c1e6a9",
      "merge_base": "230a34d0e8937b3f4e4c2a7a0b1fb2d0f4c1e6a9"
    },
    "head": {
      "commit": "c0f66b89390d2e7c5a8f0b1d4e6a9c2b3f5d7e8a",
      "tree": "103a7626ed6743af0a7e96ff6a787c8c022728b7"
    },
    "diff_digest": "sha256:df087996d45b03e7eb8c133c0298fd98d35113fca26aaba58612fef3cc212cad",
    "policy_digest": "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "verdict": "FAIL",
    "reasons": [
      "1 of 4 mutants no test catches"
    ],
    "mutants": [
      {
        "file": "src/lib.rs",
        "line": 3,
        "mutation": "replace >= with < in is_adult",
        "language": "rust",
        "code": "sha256:ee19d6f29a1b8df44aeb98bf6805eaa54f543e411e50a3a9ab622efe016ef2bb",
        "result": "caught"
      },
      {
        "file": "src/lib.rs",
        "line": 3,
        "mutation": "replace is_adult -> bool with true",
        "language": "rust",
        "code": "sha256:ee19d6f29a1b8df44aeb98bf6805eaa54f543e411e50a3a9ab622efe016ef2bb",
        "result": "missed",
        "diff": "-    age >= 18\n+    true\n"
      },
      {
        "file": "src/lib.rs",
        "line": 3,
        "mutation": "replace >= with > in is_adult",
        "language": "rust",
        "code": "sha256:ee19d6f29a1b8df44aeb98bf6805eaa54f543e411e50a3a9ab622efe016ef2bb",
        "result": "missed",
        "allowed": "18 is the same either way here"
      },
      {
        "file": "src/lib.rs",
        "line": 3,
        "mutation": "replace is_adult -> bool with Default::default()",
        "language": "rust",
        "code": "sha256:ee19d6f29a1b8df44aeb98bf6805eaa54f543e411e50a3a9ab622efe016ef2bb",
        "result": "unviable"
      }
    ],
    "timed_out": [],
    "unviable": [
      "src/lib.rs:3: replace is_adult -> bool with Default::default()"
    ],
    "untested": [],
    "budget_secs": 3600,
    "scope": {
      "judged": [
        "src/lib.rs"
      ],
      "unproven": [
        {
          "path": "build.rs",
          "reason": "the policy names it for review"
        }
      ],
      "deleted": [
        "src/old.rs"
      ],
      "left_out": [
        "tests/age.rs"
      ],
      "excluded": [
        "src/generated.rs"
      ],
      "other": [
        "README.md"
      ]
    },
    "jobs": 3,
    "duration_ms": 919
  },
  "digest": "sha256:c4f4dc5b710a43b8d27e0ccce5ba1e6d932215244458fc4b5f0d7bde8ab92ed8",
  "signature": {
    "key": "ed25519:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c",
    "signature": "ecc83420f0211189916d985d48c2a769afa475ee174569c292e41a59dfa6ef11965b46f672666cbce5896ae0ca3a3076a5403aa30e2f332ba701b283898cca0a"
  }
}
```
