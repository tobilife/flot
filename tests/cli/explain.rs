//! Why a run did not pass, as `flot explain` prints it.

use crate::support::Project;

const BROKEN: &str = r#"
[flow]
name = "broken"

[[step]]
id = "build"
run = "echo compiling; exit 3"

[[step]]
id = "test"
run = "true"
needs = ["build"]
claims = ["the tests pass"]
verify = "true"

[[step]]
id = "docs"
run = "true"
claims = ["the docs build"]
verify = "echo missing page; exit 1"
"#;

#[test]
fn explain_names_each_cause_and_the_command_to_read_next() {
    let project = Project::new(BROKEN);
    project.flot(&["run"]);
    let explained = project.flot(&["explain"]);
    assert_eq!(explained.code, 1, "{}", explained.stdout);
    explained
        .has("FAILED ")
        .has("build                failed    ran\n  - failed: its command exited 3\n    next: flot log build --stderr\n")
        .has("  - refuted: its proof exited 1\n    next: flot log docs --proof\n")
        .has("  - not run: dependency build (failed) did not hold\n    next: flot explain\n")
        .lacks("nothing to explain");

    // One step, whether it held or not, first as `flot log` takes it; the
    // same over --json.
    let one = project.flot(&["explain", "docs"]);
    one.has("docs ").lacks("build ");
    let json = project.flot(&["--json", "explain", "docs"]).json();
    assert_eq!(json["steps"][0]["causes"][0]["kind"], "refuted", "{json}");
    assert_eq!(
        json["steps"][0]["causes"][0]["next"],
        "flot log docs --proof"
    );
    let unknown = project.flot(&["explain", "deploy"]);
    assert_eq!(unknown.code, 3, "{}", unknown.stderr);
    assert!(unknown
        .stderr
        .contains("has no step `deploy`; its steps are build, docs, test"));
    let unknown = project.flot(&["explain", "deploy", "latest"]);
    assert!(
        unknown.stderr.contains("has no step `deploy`"),
        "{}",
        unknown.stderr
    );

    // A run named alone, or after a step: an older run is explained by its id.
    let failed = json["run_id"].as_str().unwrap().to_string();

    // A run that passed has nothing to explain.
    project.write(
        "flot.toml",
        &BROKEN.replace("exit 3", "true").replace("exit 1", "true"),
    );
    project.flot(&["run"]).ok();
    project
        .flot(&["explain"])
        .ok()
        .has("PASSED ")
        .has("nothing to explain: every step held");
    let older = project.flot(&["explain", &failed]);
    assert_eq!(older.code, 1, "{}", older.stdout);
    older
        .has(&format!("FAILED {failed}"))
        .has(&format!("    next: flot log build --stderr {failed}\n"))
        .has(&format!("    next: flot explain {failed}\n"));
    project
        .flot(&["explain", "docs", &failed])
        .has(&format!("    next: flot log docs --proof {failed}\n"))
        .lacks("build ");
}
