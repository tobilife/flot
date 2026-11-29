//! Tests of the Markdown report's text.

use super::md;

/// Control characters other than line breaks, which a claim from an agent
/// may carry, are dropped: a tab, a bell, DEL, an escape and a C1 control
/// reach the report as nothing.
#[test]
fn control_characters_are_dropped_from_markdown_text() {
    assert_eq!(md("tab\there\u{7}\u{7f}\u{9b}\u{1b}[0m"), "tabhere\\[0m");
    assert_eq!(md("two\nlines\r"), "two lines ");
}

/// A stale run reads as such, each step with why; a current one says
/// nothing of it.
#[test]
fn a_stale_run_says_so_and_names_each_step_with_why() {
    use crate::service::{RunOptions, Workspace};
    let dir = tempfile::tempdir().unwrap();
    let flow = dir.path().join("flot.toml");
    std::fs::write(
        &flow,
        "[flow]\nname = \"t\"\n\n[[step]]\nid = \"a\"\nrun = \"true\"\ninputs = [\"a.txt\"]\nclaims = [\"it holds\"]\nverify = \"true\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    let workspace = Workspace::at(dir.path(), &flow);
    workspace.run(&RunOptions::default()).unwrap();
    let report = || {
        let audit = workspace.verify("latest", None).unwrap();
        super::markdown_report(&audit, &workspace.show("latest").unwrap())
    };
    let current = report();
    assert!(current.starts_with("### flot: passed\n"), "{current}");
    assert!(!current.contains("Stale"), "{current}");
    std::fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
    let stale = report();
    assert!(stale.starts_with("### flot: stale\n"), "{stale}");
    assert!(
        stale.contains(&format!(
            "- Stale: **{}**\n  - `a`: {}\n",
            super::md(super::STALE),
            super::md("inputs changed: a.txt")
        )),
        "{stale}"
    );
}
