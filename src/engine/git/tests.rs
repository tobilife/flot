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
    let diff = since(&root);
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
    let below = since(&root.join("src"));
    assert!(below.contains("+++ b/a.rs\n"), "{below}");
}

/// What `root` changed since its commit, its index copied to a directory
/// of its own.
fn since(root: &Path) -> String {
    let scratch = tempfile::tempdir().unwrap();
    let index = scratch.path().join("index");
    Git::open(root).unwrap().diff_since("HEAD", &index).unwrap()
}

/// A repository whose commit has `src/a.rs` holding `MOVED`, its index
/// left as the commit made it.
fn committed() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    write(
        &root.join("src/a.rs"),
        &format!("fn keep() {{}}\n\n{MOVED}"),
    );
    write(&root.join("src/b.rs"), "fn b() {}\n");
    write(&root.join(".gitignore"), "ignored.rs\n");
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "base"]);
    (dir, root)
}

/// The status git gives `root`, short.
fn status(root: &Path) -> String {
    let out = Command::new("git")
        .args(["status", "--short", "--untracked-files=all"])
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_changes_since_a_commit_hold_a_new_file_not_yet_added() {
    let (_dir, root) = committed();
    // a.rs split in two, its second part in a file git does not track yet,
    // and a new file whose name a pathspec would read as a pattern.
    write(&root.join("src/a.rs"), "mod c;\nfn keep() {}\n");
    write(&root.join("src/c.rs"), MOVED);
    write(&root.join("src/[ab].rs"), "fn new() {}\n");
    write(&root.join("src/ignored.rs"), "fn ignored() {}\n");
    // A repository of its own inside this one is none of its files.
    write(&root.join("nested/x.rs"), "fn x() {}\n");
    git(&root.join("nested"), &["init", "-q", "-b", "main"]);
    git(&root.join("nested"), &["add", "-A"]);
    git(&root.join("nested"), &["commit", "-qm", "nested"]);
    let before = status(&root);
    let diff = since(&root);
    assert!(diff.contains("+++ b/src/c.rs\n"), "{diff}");
    assert!(
        diff.contains("+++ b/src/[ab].rs\n@@ -0,0 +1 @@\n+fn new() {}\n"),
        "{diff}"
    );
    assert!(!diff.contains("ignored"), "{diff}");
    assert!(!diff.contains("nested"), "{diff}");
    // The new file holds the moved lines, so no more than the split is left.
    let left = changes(&diff).unwrap();
    let edits: Vec<&str> = left
        .lines()
        .filter(|line| {
            line.starts_with(['+', '-']) && !line.starts_with("+++ ") && !line.starts_with("--- ")
        })
        .collect();
    assert_eq!(edits, ["+fn new() {}", "+mod c;"], "{left}");
    // The index is as it was: the new files are still not added.
    assert_eq!(status(&root), before);
    assert!(before.contains("?? src/c.rs\n"), "{before}");
}

#[test]
fn the_changes_since_a_commit_are_read_with_no_index_at_all() {
    let (_dir, root) = committed();
    std::fs::remove_file(root.join(".git/index")).unwrap();
    write(&root.join("src/b.rs"), "fn b() { b() }\n");
    let diff = since(&root);
    // With no index every file is one git does not track, so each is
    // added to the copy and, the same as at the commit but for b.rs, is
    // no change.
    assert!(diff.contains("+fn b() { b() }\n"), "{diff}");
    assert!(!diff.contains("a.rs"), "{diff}");
    assert!(!root.join(".git/index").exists());
}

#[test]
fn the_changes_below_the_top_hold_only_the_new_files_there() {
    let (_dir, root) = committed();
    write(&root.join("src/new.rs"), "fn new() {}\n");
    write(&root.join("top.rs"), "fn top() {}\n");
    let below = since(&root.join("src"));
    assert!(below.contains("+++ b/new.rs\n"), "{below}");
    assert!(!below.contains("top.rs"), "{below}");
    assert!(!below.contains("deleted file"), "{below}");
}

/// Sets the time `path` was last changed to `at`.
fn touch(path: &Path, at: std::time::SystemTime) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(at).unwrap();
}

#[test]
fn a_file_changed_in_the_second_of_the_index_is_still_read_as_changed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let second = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    write(&root.join("b.rs"), "fn b() {}\n");
    touch(&root.join("b.rs"), second);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "core.trustctime", "false"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "base"]);
    // The index and the file it holds written in one second, and the file
    // changed in that second to as many bytes: only its content tells.
    touch(&root.join(".git/index"), second);
    write(&root.join("b.rs"), "fn c() {}\n");
    touch(&root.join("b.rs"), second);
    let plain = Command::new("git")
        .args(["diff", "HEAD"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&plain.stdout).contains("+fn c() {}\n"));
    let diff = since(&root);
    assert!(diff.contains("+fn c() {}\n"), "{diff}");
}
