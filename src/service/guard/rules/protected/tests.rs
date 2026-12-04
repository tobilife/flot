//! The places the guard knows of, the names it gives them, the binary
//! known by its path, what a directory is said to hold and a hard link's
//! other name.

use super::*;
use crate::service::guard::paths::spellings;
use crate::service::Workspace;

/// A flow whose proof reads `check.sh` and `tests/accept.sh`.
const FLOW: &str = r#"[flow]
name = "g"

[[step]]
id = "work"
run = "true"
claims = ["it works"]
verify = "sh check.sh && sh tests/accept.sh"
verify_inputs = ["check.sh", "tests/accept.sh"]
"#;

/// Why a flow file below the flow's directory is guarded.
const ANOTHER_FLOW: &str = "it would be another flow file in this flow's project, which can change what proves the work and which flow guards it";

/// `text` written to `path`, with the directories above it.
fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A temporary directory, resolved, that holds a project with its flow
/// file in `project`, a home directory in `home` and the flot binary's
/// place in `bin/flot`.
fn scene() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    write(&base.join("project/flot.toml"), FLOW);
    std::fs::create_dir_all(base.join("home")).unwrap();
    (dir, base)
}

/// The guard of `base`'s project, for the user whose home is `base`'s, run
/// by the flot binary at `base`'s `bin/flot`.
fn guard(base: &Path) -> Guard {
    let root = base.join("project");
    let mut guard = Guard {
        flows: Vec::new(),
        looked: std::collections::HashSet::new(),
        home: spellings(&base.join("home")),
        exe: Some(base.join("bin/flot")),
        key: spellings(&base.join("home/.config/flot/signing.key")),
        gated: Vec::new(),
    };
    guard.add(&Workspace::at(&root, &root.join("flot.toml")));
    guard
}

#[test]
fn the_places_are_the_guarded_files_that_exist_each_named_once() {
    let (_dir, base) = scene();
    let root = base.join("project");
    write(&root.join("check.sh"), "exit 0\n");
    write(&root.join(".claude/settings.json"), "{}\n");
    write(&base.join("bin/flot"), "");
    // The store, `tests/accept.sh`, the repository's harness and the
    // user's Claude Code settings and plugins are not there. The
    // settings are looked for in the repository and in the flow's
    // directory, which are one here.
    assert_eq!(
        guard(&base).places(),
        [
            root.join("flot.toml"),
            root.join("check.sh"),
            root.join(".claude/settings.json"),
            base.join("bin/flot"),
        ]
    );
}

#[test]
fn the_flow_and_home_directories_are_named_dot_and_tilde() {
    let (_dir, base) = scene();
    let guard = guard(&base);
    let home = base.join("home");
    assert_eq!(guard.name(&base.join("project")), ".");
    assert_eq!(guard.name(&base.join("project/tests")), "tests");
    assert_eq!(guard.name(&home), "~");
    assert_eq!(
        guard.name(&home.join(".claude/settings.json")),
        "~/.claude/settings.json"
    );
    let elsewhere = base.join("elsewhere");
    assert_eq!(guard.name(&elsewhere), elsewhere.display().to_string());
}

#[test]
fn the_flot_binary_is_guarded_by_its_path_and_not_by_its_name() {
    let (_dir, base) = scene();
    let exe = base.join("bin/flot");
    write(&exe, "");
    write(&base.join("project/tools/flot"), "");
    let guard = guard(&base);
    let found = guard.judge(&exe).unwrap();
    assert_eq!(
        (found.path, found.reason.as_str()),
        (
            exe.display().to_string(),
            "it is the flot binary that enforces this guard"
        )
    );
    assert!(guard.judge(&base.join("project/tools/flot")).is_none());
}

#[test]
fn a_directory_is_said_to_hold_its_first_guarded_file_and_six_more_by_name() {
    let (_dir, base) = scene();
    let root = base.join("project");
    write(&root.join("check.sh"), "exit 0\n");
    let flow_file = "it holds flot.toml: it is the flow file, which says what proves the work";
    assert_eq!(
        guard(&base).holds(&root),
        Some(format!("{flow_file}; also check.sh"))
    );
    for path in [
        ".flot/runs/r",
        "tests/accept.sh",
        ".git/config",
        ".git/hooks/pre-commit",
        ".github/workflows/ci.yml",
        ".claude/settings.json",
    ] {
        write(&root.join(path), "");
    }
    assert_eq!(
        guard(&base).holds(&root),
        Some(format!(
            "{flow_file}; also .flot, check.sh, tests/accept.sh, .git/config, .git/hooks, .github/workflows and 1 more"
        ))
    );
}

#[test]
fn the_walk_below_a_directory_looks_in_every_directory_but_git() {
    let (_dir, base) = scene();
    let data = base.join("project/data");
    write(&data.join("sub/flot.toml"), "");
    write(&data.join(".git/flot.toml"), "");
    assert_eq!(
        guard(&base).holds(&data),
        Some(format!("it holds data/sub/flot.toml: {ANOTHER_FLOW}"))
    );
}

#[test]
fn the_walk_below_a_directory_reads_as_many_entries_as_its_limit_and_no_more() {
    let (_dir, base) = scene();
    let data = base.join("project/data");
    // The directory's own entries, the directory `z` among them, then the
    // flow file in `z`: the last entry the walk may read.
    std::fs::create_dir_all(&data).unwrap();
    for at in 0..GUARD_WALK_LIMIT - 2 {
        std::fs::write(data.join(format!("f{at}")), "").unwrap();
    }
    write(&data.join("z/flot.toml"), "");
    let guard = guard(&base);
    assert_eq!(
        guard.holds(&data),
        Some(format!("it holds data/z/flot.toml: {ANOTHER_FLOW}"))
    );
    std::fs::write(data.join("one-more"), "").unwrap();
    assert_eq!(guard.holds(&data), None);
}

#[cfg(unix)]
#[test]
fn a_file_is_a_hard_link_to_a_guarded_file_only_when_it_has_another_name() {
    let (_dir, base) = scene();
    let root = base.join("project");
    let check = root.join("check.sh");
    write(&check, "exit 0\n");
    let guard = guard(&base);
    assert_eq!(guard.hard_link(&check), None);
    // Three names of one file: a second link is no less one.
    std::fs::hard_link(&check, root.join("a.sh")).unwrap();
    std::fs::hard_link(&check, root.join("b.sh")).unwrap();
    let found = guard.judge(&root.join("a.sh")).unwrap();
    assert_eq!(
        (found.path.as_str(), found.reason.as_str()),
        (
            "a.sh",
            "it is a hard link to check.sh: the proof of step `work` reads it"
        )
    );
}
