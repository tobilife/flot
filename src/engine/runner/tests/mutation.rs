//! What a mutation run is given: the memory each of its processes may
//! hold, how many mutants to test at once, and its report read with the
//! logs it names.

use super::support::{forced, Workspace};

/// A mutants step whose tester names its one survivor after what it was
/// given, and says of two caught mutants that one ran out of memory, once
/// by a log beside its report and once by one outside it.
fn workspace(env: &str) -> Workspace {
    let workspace = Workspace::new(&format!(
        r#"
[flow]
name = "mutated"

[[step]]
id = "unit"
run = "true"
inputs = ["src/**"]
claims = ["the tests catch every mutant"]
verify = "true"
{env}
mutants = {{ run = "sh mutate.sh", report = "out/outcomes.json" }}
"#
    ));
    std::fs::create_dir(workspace.root().join("src")).unwrap();
    workspace.write("src/a.rs", "fn a() {}\n");
    workspace.write("outside.log", "memory allocation of 8 bytes failed\n");
    workspace.write(
        "mutate.sh",
        r#"set -e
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
