//! What the guard says of whole calls on a real project: the whole-tree git
//! commands it asks git about, once and where they run, and the scripts it
//! reads, up to how many and how large, in the language that runs them.

use std::path::Path;
use std::process::Command;

use super::*;

const FLOW: &str = "[flow]\nname = \"g\"\n\n[[step]]\nid = \"work\"\nrun = \"true\"\nclaims = [\"it holds\"]\nverify = \"sh check.sh\"\nverify_inputs = [\"check.sh\"]\n";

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

/// A committed project whose proof reads check.sh, with a branch `other`
/// at the same commit and runs recorded in its store.
fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("flot.toml"), FLOW).unwrap();
    std::fs::write(root.join("check.sh"), "true\n").unwrap();
    std::fs::write(root.join(".gitignore"), ".flot/\n").unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    git(root, &["branch", "other"]);
    std::fs::create_dir_all(root.join(".flot/runs")).unwrap();
    std::fs::write(root.join(".flot/runs/r"), "{}\n").unwrap();
    for (path, text) in files {
        std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        std::fs::write(root.join(path), text).unwrap();
    }
    let workspace = Workspace::at(root, &root.join("flot.toml"));
    (dir, workspace)
}

/// What the guard protects and refuses of `command` run at the root, as
/// `path` and `shape: why`.
fn said(workspace: &Workspace, command: &str) -> (Vec<String>, Vec<String>) {
    let judged = judge(
        workspace,
        false,
        Call {
            targets: Vec::new(),
            commands: vec![(workspace.root().to_path_buf(), command.into(), Shell::Posix)],
            named: Vec::new(),
            edits: Vec::new(),
        },
    )
    .unwrap();
    (
        judged
            .guarded
            .into_iter()
            .map(|guarded| guarded.path)
            .collect(),
        judged
            .refused
            .into_iter()
            .map(|refused| format!("{}: {}", refused.shape, refused.why))
            .collect(),
    )
}

fn allowed() -> (Vec<String>, Vec<String>) {
    (Vec::new(), Vec::new())
}

#[test]
fn a_git_command_is_asked_once_and_where_it_runs() {
    let (_dir, workspace) = project(&[]);
    // The same command twice is asked once, and git answers for both.
    assert_eq!(
        said(&workspace, "git switch other; git switch other"),
        allowed()
    );
    // A cd into no directory leaves git to be asked where the call runs.
    assert_eq!(
        said(&workspace, "cd missing && git switch other"),
        allowed()
    );
    // Where the cd leads, the path a clean is given is named from there.
    let (protected, _) = said(&workspace, "cd .flot && git clean -fdx runs");
    assert!(
        protected.iter().any(|path| path.starts_with(".flot/runs")),
        "{protected:?}"
    );
    let (_, refused) = said(&workspace, "git stash branch topic");
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with("git stash branch topic: "),
        "{refused:?}"
    );
}

/// A command line that runs `count` scripts, none of them on the disk.
fn runs_scripts(count: usize) -> String {
    (1..=count)
        .map(|n| format!("sh s{n}.sh"))
        .collect::<Vec<_>>()
        .join("; ")
}

#[test]
fn up_to_64_scripts_are_read_for_one_call_and_one_that_runs_more_is_refused() {
    let (_dir, workspace) = project(&[]);
    assert_eq!(said(&workspace, &runs_scripts(64)), allowed());
    assert_eq!(
        said(&workspace, &runs_scripts(65)).1,
        ["s65.sh: the call runs more than 64 scripts, so flot cannot read all it runs"]
    );
}

#[test]
fn a_script_of_exactly_1_mib_is_read_and_one_a_byte_larger_is_refused() {
    let (_dir, workspace) = project(&[
        ("exact.sh", &"#".repeat(1 << 20)),
        ("over.sh", &"#".repeat((1 << 20) + 1)),
        ("empty.sh", ""),
    ]);
    assert_eq!(said(&workspace, "sh exact.sh"), allowed());
    assert_eq!(said(&workspace, "sh empty.sh"), allowed());
    let (_, refused) = said(&workspace, "sh over.sh");
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].ends_with("over.sh is larger than 1 MiB, so flot cannot read what it runs"),
        "{refused:?}"
    );
}

#[test]
fn a_program_without_a_shebang_line_is_read_as_powershell_only_when_named_ps1() {
    let (_dir, workspace) = project(&[
        ("bad.ps1", "Remove-Item check.sh\n"),
        // What only a POSIX shell spells as check.sh: PowerShell sets no `$x`.
        ("scripts/strip", "x=check; rm \"$x.sh\"\n"),
    ]);
    assert_eq!(said(&workspace, "./bad.ps1").0, ["check.sh"]);
    assert_eq!(said(&workspace, "./scripts/strip").0, ["check.sh"]);
}

/// Scripts `s1.sh` to `sN.sh`, each running the next, the last reading
/// check.sh.
fn chain(count: usize) -> Vec<(String, String)> {
    (1..=count)
        .map(|n| {
            let text = if n == count {
                "cat check.sh\n".to_string()
            } else {
                format!("sh s{}.sh\n", n + 1)
            };
            (format!("s{n}.sh"), text)
        })
        .collect()
}

#[test]
fn a_script_run_by_scripts_nested_past_what_is_read_is_taken_to_change_what_it_names() {
    for (count, protected) in [(8, Vec::<&str>::new()), (9, vec!["check.sh"])] {
        let files = chain(count);
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let (_dir, workspace) = project(&files);
        assert_eq!(said(&workspace, "sh s1.sh").0, protected, "{count} deep");
    }
}
