//! What a mutation run is given: the memory each of its processes may
//! hold, how many mutants to test at once, and its report read with the
//! logs it names.

use super::support::{forced, Workspace};

/// A mutants step whose tester names its one survivor after what it was
/// given, and says of two caught mutants that one ran out of memory, once
/// by a log beside its report and once by one outside it.
fn workspace(env: &str) -> Workspace {
    listed(env, "true", "")
}

/// [`workspace`], its step given `env` and proved by `verify`, its mutants
/// listed by `list`.
fn listed(env: &str, verify: &str, list: &str) -> Workspace {
    let workspace = Workspace::new(&format!(
        r#"
[flow]
name = "mutated"
budget = {{ timeout_secs = 5 }}

[[step]]
id = "unit"
run = "true"
inputs = ["src/**"]
claims = ["the tests catch every mutant"]
verify = "{verify}"
{env}
mutants = {{ run = "sh mutate.sh", report = "out/outcomes.json"{list} }}
"#
    ));
    std::fs::create_dir(workspace.root().join("src")).unwrap();
    workspace.write("src/a.rs", "fn a() {}\n");
    workspace.write("outside.log", "memory allocation of 8 bytes failed\n");
    workspace.write(
        "mutate.sh",
        r#"set -e
echo ran > ran.txt
out="$FLOT_MUTANTS_DIR/out"
mkdir -p "$out/log"
echo 'memory allocation of 3221225472 bytes failed' > "$out/log/oom.log"
given="jobs=${CARGO_MUTANTS_JOBS:-unset} data=$(ulimit -d)"
mutant() {
  printf '{"name": "src/a.rs:1:1: %s", "package": "a", "file": "src/a.rs", "span": {"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 10}}}' "$1"
}
printf '[%s, %s, %s]' "$(mutant "$given")" "$(mutant oom)" "$(mutant escaped)" > "$out/mutants.json"
printf '{"outcomes": [{"scenario": "Baseline", "summary": "Success"},
  {"scenario": {"Mutant": %s}, "summary": "MissedMutant"},
  {"scenario": {"Mutant": %s}, "summary": "CaughtMutant", "log_path": "log/oom.log"},
  {"scenario": {"Mutant": %s}, "summary": "CaughtMutant", "log_path": "../../../../outside.log"}],
  "cargo_mutants_version": "27.1.0"}' "$(mutant "$given")" "$(mutant oom)" "$(mutant escaped)" > "$out/outcomes.json"
"#,
    );
    workspace
}

/// What the tester was given, as its survivor is named, and the mutants
/// it says ran out of memory.
fn given(workspace: &Workspace) -> (String, Vec<String>) {
    let report = workspace.run(&forced());
    let receipt = workspace.receipt(&report, "unit");
    let mutants = receipt.identity.claims[0].mutants.clone().unwrap();
    assert_eq!(mutants.caught, 1, "{mutants:?}");
    let [survivor] = &mutants.survived[..] else {
        panic!("{mutants:?}");
    };
    let out = mutants
        .out_of_memory
        .iter()
        .map(|m| m.mutation.clone())
        .collect();
    (survivor.mutation.clone(), out)
}

#[test]
fn a_mutation_run_tests_what_fits_at_once_each_process_held_to_its_memory() {
    let (given, out_of_memory) = given(&workspace(""));
    let (jobs, data) = given
        .strip_prefix("jobs=")
        .and_then(|given| given.split_once(" data="))
        .unwrap_or_else(|| panic!("{given}"));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    assert!(
        jobs.parse::<usize>()
            .is_ok_and(|jobs| (1..=cores).contains(&jobs)),
        "{given}"
    );
    if cfg!(target_os = "linux") {
        assert_eq!(data, (3u64 << 30 >> 10).to_string());
    }
    // Only the log beside the report is read.
    assert_eq!(out_of_memory, ["oom"]);
}

#[test]
fn a_step_that_says_how_many_mutants_at_once_and_how_much_memory_is_taken_at_its_word() {
    let (given, _) = given(&workspace(
        r#"env = { CARGO_MUTANTS_JOBS = "7", FLOT_MUTANT_MEMORY_MB = "1024" }"#,
    ));
    assert!(given.starts_with("jobs=7 "), "{given}");
    if cfg!(target_os = "linux") {
        assert!(given.ends_with(" data=1048576"), "{given}");
    }
}

/// A proof of a second, so each mutant counts a second.
const SLOW: &str = "sleep 1";

#[test]
fn a_mutation_run_its_listing_puts_past_its_budget_is_not_started() {
    // 20 mutants, 2 at a time, a second each: 10s of a budget of 5.
    let list = r#", list = "for n in $(seq 20); do echo \"src/a.rs:$n:1: replace a with ()\"; done; echo src/b.rs:1:1: b""#;
    let workspace = listed(r#"env = { CARGO_MUTANTS_JOBS = "2" }"#, SLOW, list);
    let started = std::time::Instant::now();
    let report = workspace.run(&forced());
    // The proof's second and the listing: no mutant, nor the budget.
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    let receipt = workspace.receipt(&report, "unit");
    let claim = &receipt.identity.claims[0];
    assert_eq!(claim.mutants, None);
    let reason = claim.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("the mutation run would take about 1"),
        "{reason}"
    );
    assert!(
        reason.contains(
            ", past its budget of 5s, so no mutant was tested: 21 mutants, 2 at a time, 1."
        ) && reason.contains("s each as the proof took; most are in src/a.rs 95%, src/b.rs 4%;"),
        "{reason}"
    );
    assert!(!workspace.root().join("ran.txt").exists());
}

#[test]
fn a_mutation_run_its_listing_keeps_within_its_budget_runs_as_it_did() {
    let workspace = listed("", SLOW, r#", list = "echo src/a.rs:1:1: a""#);
    let (given, out_of_memory) = given(&workspace);
    assert!(given.starts_with("jobs="), "{given}");
    assert_eq!(out_of_memory, ["oom"]);
    assert!(workspace.root().join("ran.txt").exists());
}

#[test]
fn a_listing_that_fails_tests_no_mutant() {
    let workspace = listed(
        "",
        "true",
        r#", list = "echo no cargo-mutants >&2; exit 3""#,
    );
    let report = workspace.run(&forced());
    let receipt = workspace.receipt(&report, "unit");
    let reason = receipt.identity.claims[0]
        .reason
        .clone()
        .unwrap_or_default();
    assert_eq!(
        reason,
        "could not test the proof against mutants (the mutants' listing exited 3: no cargo-mutants)"
    );
    assert!(!workspace.root().join("ran.txt").exists());
}
