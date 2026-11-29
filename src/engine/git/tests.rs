use std::path::Path;
use std::process::Command;

use super::*;
use crate::core::mutants::changes;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const MOVED: &str = "fn moved(x: u32) -> u32 {\n    let doubled = x * 2;\n    doubled + 1\n}\n";
const RENAMED: &str =
    "fn renamed(value: u32) -> u32 {\n    let tripled = value * 3;\n    tripled + 1\n}\n";

#[test]
fn the_changes_since_a_commit_leave_out_a_split_and_a_rename() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    write(
        &root.join("src/a.rs"),
        &format!("fn keep() {{}}\nfn also() {{}}\n\n{MOVED}"),
    );
    write(&root.join("src/c.rs"), RENAMED);
    git(&root, &["init", "-q", "-b", "main"]);
    // However git is told to show a diff here, it is read the same way.
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.renames", "copies"),
        ("color.diff", "always"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.algorithm", "minimal"),
    ] {
        git(&root, &["config", key, value]);
    }
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "base"]);
    // a.rs split in two, and c.rs renamed with one line changed.
    write(
        &root.join("src/a.rs"),
        "mod b;\n\nfn keep() {}\nfn also() {}\n",
    );
    write(&root.join("src/b.rs"), MOVED);
    git(&root, &["mv", "src/c.rs", "src/d.rs"]);
    write(
        &root.join("src/d.rs"),
        &RENAMED.replace("tripled + 1", "tripled - 1"),
    );
    git(&root, &["add", "-A"]);
    let diff = Git::open(&root).unwrap().diff_since("HEAD").unwrap();
    let left = changes(&diff).unwrap();
    let changes: Vec<&str> = left
        .lines()
        .filter(|line| {
            line.starts_with(['+', '-']) && !line.starts_with("+++ ") && !line.starts_with("--- ")
        })
        .collect();
    assert_eq!(changes, ["+mod b;", "+", "+    tripled - 1"], "{left}");
    assert!(left.contains("+++ b/src/a.rs\n"), "{left}");
    assert!(left.contains("+++ b/src/d.rs\n"), "{left}");
    // Below the top of the repository, paths start where git is run.
    let below = Git::open(&root.join("src"))
        .unwrap()
        .diff_since("HEAD")
        .unwrap();
    assert!(below.contains("+++ b/a.rs\n"), "{below}");
}
