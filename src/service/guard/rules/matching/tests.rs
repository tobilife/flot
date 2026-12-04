//! Whether code calls something that removes, moves or writes files, the
//! guarded places it names and those a wildcard matches.

use super::*;
use crate::service::guard::paths::spellings;
use crate::service::Workspace;

#[test]
fn code_that_changes_files_is_told_by_its_calls() {
    for code in [
        "import shutil; shutil.rmtree(d)",
        "os.remove(p)",
        "Path(p).write_text('')",
        "require('fs').rmSync(d, {recursive: true})",
        "fs.createWriteStream(p)",
        "FileUtils.rm_rf(d)",
        "subprocess.run(['rm', '-rf', d])",
        "open(p, 'w')",
        "open(p, \"ab\")",
        "open(F, '>x')",
        "fs.appendFileSync(p, s)",
    ] {
        assert!(changes_files(code), "{code}");
    }
    for code in [
        "for d in ('scripts', 'tests'): print(sorted(os.listdir(d)))",
        "cache_dir = os.path.join(root, 'cache'); load_dataset(n, cache_dir=cache_dir)",
        "print(open(p).read())",
        "open(p, 'r')",
        "require('fs').readdirSync('.github')",
        "import term",
    ] {
        assert!(!changes_files(code), "{code}");
    }
}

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

/// `text` written to `path`, with the directories above it.
fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A temporary directory, resolved, that holds a project in `project` with
/// its proofs and a run in its store, a home directory in `home` with the
/// user's Claude Code settings and the signing key but no host secret, and
/// the flot binary in `bin/flot`; and the guard of the project's flow.
fn scene() -> (tempfile::TempDir, PathBuf, Guard) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let root = base.join("project");
    write(&root.join("flot.toml"), FLOW);
    write(&root.join("check.sh"), "exit 0\n");
    write(&root.join("tests/accept.sh"), "exit 0\n");
    write(&root.join(".flot/runs/r"), "{}\n");
    write(&base.join("home/.claude/settings.json"), "{}\n");
    write(&base.join("home/.config/flot/signing.key"), &"0".repeat(64));
    write(&base.join("bin/flot"), "");
    let mut guard = Guard {
        flows: Vec::new(),
        looked: std::collections::HashSet::new(),
        home: spellings(&base.join("home")),
        exe: Some(base.join("bin/flot")),
        key: spellings(&base.join("home/.config/flot/signing.key")),
        gated: Vec::new(),
    };
    guard.add(&Workspace::at(&root, &root.join("flot.toml")));
    (dir, base, guard)
}

#[test]
fn a_wildcard_matches_a_name_in_its_case_where_the_file_system_keeps_case() {
    let (_dir, base, guard) = scene();
    let root = glob::Pattern::escape(&base.join("project").to_string_lossy());
    let check = vec![base.join("project/check.sh")];
    assert_eq!(guard.matching(&format!("{root}/check.*")), check);
    let folded = if FOLDS_CASE { check } else { Vec::new() };
    assert_eq!(guard.matching(&format!("{root}/CHECK.*")), folded);
}

#[test]
fn code_names_a_file_in_the_home_directory_from_a_tilde() {
    let (_dir, base, guard) = scene();
    assert_eq!(
        guard.named_in(
            "print(open('~/.claude/settings.json').read())",
            &base.join("project")
        ),
        [base.join("home/.claude/settings.json")]
    );
}

#[test]
fn a_path_inside_a_guarded_directory_names_it_and_one_beside_a_guarded_file_names_nothing() {
    let (_dir, base, guard) = scene();
    let root = base.join("project");
    assert_eq!(
        guard.named_in("os.remove('.flot/runs/r')", &root),
        [root.join(".flot")]
    );
    assert!(guard
        .named_in("os.remove('tests/notes.txt')", &root)
        .is_empty());
}

#[test]
fn code_names_a_secret_only_while_it_is_on_disk() {
    let (_dir, base, guard) = scene();
    let root = base.join("project");
    assert_eq!(
        guard.named_in("print(open('signing.key').read())", &root),
        [base.join("home/.config/flot/signing.key")]
    );
    assert!(guard
        .named_in("print(open('host.secret').read())", &root)
        .is_empty());
}

#[test]
fn a_bare_word_names_a_guarded_directory_only_as_a_quoted_string() {
    let (_dir, base, guard) = scene();
    let root = base.join("project");
    assert_eq!(
        guard.named_in("shutil.rmtree('tests')", &root),
        [root.join("tests")]
    );
    assert!(guard
        .named_in("shutil.rmtree(d)  # keeps tests too", &root)
        .is_empty());
}

#[test]
fn a_dot_inside_a_path_is_the_directory_it_is_in() {
    let (_dir, base, guard) = scene();
    let root = base.join("project");
    assert_eq!(
        guard.named_in("open('tests/./accept.sh', 'w')", &root),
        [root.join("tests/accept.sh")]
    );
}

#[cfg(unix)]
#[test]
fn code_names_a_guarded_file_by_its_absolute_path() {
    let (_dir, base, guard) = scene();
    let check = base.join("project/check.sh");
    assert_eq!(
        guard.named_in(
            &format!("open('{}', 'w')", check.display()),
            &base.join("project")
        ),
        [check]
    );
}

/// A path that follows what the code puts in is matched by its tail, as a
/// name below a flow or the home directory. A doubled slash in it is one
/// slash, as it is to the system, not the start of an absolute path: the
/// flot binary, known only by its absolute path, is named by neither.
#[cfg(unix)]
#[test]
fn a_doubled_slash_after_what_code_puts_in_does_not_start_an_absolute_path() {
    let (_dir, base, guard) = scene();
    let root = base.join("project");
    let exe = base.join("bin/flot");
    assert_eq!(
        guard.named_in(&format!("os.remove('{}')", exe.display()), &root),
        std::slice::from_ref(&exe)
    );
    assert_eq!(
        guard.named_in("os.remove($ROOT//check.sh)", &root),
        [root.join("check.sh")]
    );
    for code in [
        format!("os.remove($PREFIX/{})", exe.display()),
        format!("os.remove($PREFIX{})", exe.display()),
    ] {
        assert!(guard.named_in(&code, &root).is_empty(), "{code}");
    }
}
