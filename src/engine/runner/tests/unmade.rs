//! A mutants step held to a revision whose tester made no mutant: when no
//! file the step reads that changed is source, as in a change to a version
//! or a lock file, its claim stands and the run names those files; a change
//! to source that made none leaves it unverified.

use crate::core::receipt::ClaimStatus;
use crate::engine::baseline::Baseline;

use super::support::{forced, Workspace};

const FLOW: &str = r#"
[flow]
name = "unmade"
budget = { timeout_secs = 5 }

[[step]]
id = "unit"
run = "true"
inputs = ["src/**", "Cargo.toml"]
claims = ["the tests catch every mutant"]
verify = "true"
mutants = { run = "sh mutate.sh", report = "out/outcomes.json" }
"#;

/// A tester that makes no mutant.
const MUTATE: &str = r#"set -e
mkdir -p "$FLOT_MUTANTS_DIR/out"
echo '[]' > "$FLOT_MUTANTS_DIR/out/mutants.json"
printf '{"outcomes": [{"scenario": "Baseline", "summary": "Success"}], "cargo_mutants_version": "27.1.0"}' > "$FLOT_MUTANTS_DIR/out/outcomes.json"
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
fn no_mutant_of_a_change_to_no_source_the_step_reads_leaves_its_claim_standing() {
    let workspace = Workspace::new(FLOW);
    workspace.write("flot.toml", FLOW);
    std::fs::create_dir(workspace.root().join("src")).unwrap();
    workspace.write("src/a.rs", "fn a() {}\n");
    workspace.write("Cargo.toml", "version = \"1\"\n");
    workspace.write("README.md", "a\n");
    workspace.write("mutate.sh", MUTATE);
    workspace.write(".gitignore", ".flot\n");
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
        (claim.status, report.manifest.limitations)
    };

    // A release: the version and the docs, which the step does not read.
    workspace.write("Cargo.toml", "version = \"2\"\n");
    workspace.write("README.md", "b\n");
    let (status, limitations) = run(&workspace);
    assert_eq!(status, ClaimStatus::Verified, "{limitations:?}");
    assert!(
        limitations.iter().any(|limitation| limitation.starts_with(
            "unit: no mutant was made: of the files the step reads, only Cargo.toml changed since "
        )),
        "{limitations:?}"
    );

    // Source changed too, and no mutant was made of it.
    workspace.write("src/a.rs", "// a\nfn a() {}\n");
    let (status, limitations) = run(&workspace);
    assert_eq!(status, ClaimStatus::Unverified, "{limitations:?}");
}
