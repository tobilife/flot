//! A mutants step held to a revision: with no file it reads changed since,
//! its tester is not run and its claim stands, its record saying there was
//! nothing to judge and the run that no mutant was made; a change to what it
//! reads runs it again.

use crate::core::receipt::ClaimStatus;
use crate::engine::baseline::Baseline;

use super::support::{forced, Workspace};

const FLOW: &str = r#"
[flow]
name = "unchanged"
budget = { timeout_secs = 5 }

[[step]]
id = "unit"
run = "true"
inputs = ["src/**"]
claims = ["the tests catch every mutant"]
verify = "true"
mutants = { run = "sh mutate.sh", report = "out/outcomes.json" }
"#;

/// A tester that notes it ran and says the proof caught the one mutant.
const MUTATE: &str = r#"set -e
echo ran >> ran.txt
out="$FLOT_MUTANTS_DIR/out"
mkdir -p "$out"
mutant='{"name": "src/a.rs:1:1: replace a", "package": "a", "file": "src/a.rs", "span": {"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 10}}}'
printf '[%s]' "$mutant" > "$out/mutants.json"
printf '{"outcomes": [{"scenario": "Baseline", "summary": "Success"},
  {"scenario": {"Mutant": %s}, "summary": "CaughtMutant"}],
  "cargo_mutants_version": "27.1.0"}' "$mutant" > "$out/outcomes.json"
"#;

fn git(workspace: &Workspace, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(workspace.root())
        .env("GIT_CONFIG_GLOBAL", workspace.root().join("no-global"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn a_mutants_step_with_nothing_it_reads_changed_is_not_run_and_stands() {
    let workspace = Workspace::new(FLOW);
    workspace.write("flot.toml", FLOW);
    std::fs::create_dir(workspace.root().join("src")).unwrap();
    workspace.write("src/a.rs", "fn a() {}\n");
    workspace.write("README.md", "a\n");
    workspace.write("mutate.sh", MUTATE);
    workspace.write(".gitignore", ".flot\nran.txt\n");
    git(&workspace, &["init", "-q"]);
    git(&workspace, &["add", "-A"]);
    git(&workspace, &["commit", "-qm", "base"]);
    let run = |workspace: &Workspace| {
        let baseline = Baseline::load(workspace.root(), "flot.toml", "HEAD").unwrap();
        let report = workspace
            .runner()
            .with_baseline(Some(&baseline))
            .run(&forced())
            .unwrap();
        let claim = workspace.receipt(&report, "unit").identity.claims[0].clone();
        let ran = std::fs::read_to_string(workspace.root().join("ran.txt")).unwrap_or_default();
        let unmutated = report
            .manifest
            .limitations
            .iter()
            .any(|limitation| limitation.starts_with("unit: no mutant was made: "));
        (claim, ran.lines().count(), unmutated)
    };

    // Only a file the step does not read changed.
    workspace.write("README.md", "b\n");
    let (claim, ran, unmutated) = run(&workspace);
    assert_eq!(ran, 0);
    assert!(unmutated, "the run says no mutant was made");
    assert_eq!(claim.status, ClaimStatus::Verified, "{claim:?}");
    let mutants = claim.mutants.unwrap();
    assert!(mutants.unchanged, "{mutants:?}");
    assert_eq!(mutants.caught, 0);
    assert_eq!(mutants.exit_code, None);

    // A file it reads changed, not yet added: the tester runs.
    workspace.write("src/b.rs", "fn b() {}\n");
    let (claim, ran, unmutated) = run(&workspace);
    assert_eq!(ran, 1);
    assert!(!unmutated);
    assert_eq!(claim.status, ClaimStatus::Verified, "{claim:?}");
    let mutants = claim.mutants.unwrap();
    assert!(!mutants.unchanged, "{mutants:?}");
    assert_eq!(mutants.caught, 1);
}
