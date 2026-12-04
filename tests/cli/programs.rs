//! A program `flot gate` runs and does not find, named as missing: not
//! taken for a directory outside a repository, nor for cargo-mutants not
//! installed.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::support::{commit, flot_bin, git_in};

/// The file `name` is on the test's own `PATH`.
fn found(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").expect("the tests have a PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
        .unwrap_or_else(|| panic!("no {name} on PATH"))
}

/// A crate committed on `main`.
fn repository() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"found\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn one() -> u32 {\n    1\n}\n").unwrap();
    git_in(root, &["init", "-q", "-b", "main"]);
    commit(root, "base");
    repo
}

/// What `flot gate` exits with and prints in `root`, with only `programs`
/// on its `PATH`.
fn gate(root: &Path, outside: &Path, programs: &[&str]) -> (i32, String) {
    let bin = outside.join("bin");
    std::fs::create_dir(&bin).unwrap();
    for name in programs {
        std::os::unix::fs::symlink(found(name), bin.join(name)).unwrap();
    }
    let output = Command::new(flot_bin())
        .args(["gate", "--base", "main", "--out"])
        .arg(outside.join("out"))
        .current_dir(root)
        .env("PATH", &bin)
        .env("XDG_STATE_HOME", outside.join("state"))
        .env("XDG_CACHE_HOME", outside.join("cache"))
        .output()
        .unwrap();
    // What it says is on stdout; stderr tells its steps as it goes.
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

#[test]
fn the_gate_without_git_says_git_was_not_found() {
    let repo = repository();
    let outside = tempfile::tempdir().unwrap();
    let (code, said) = gate(repo.path(), outside.path(), &["sh"]);
    assert_eq!(
        (code, said.as_str()),
        (
            3,
            "ERROR  git was not found on PATH; install git, or put it on PATH\n"
        )
    );
}

#[test]
fn the_gate_without_cargo_says_cargo_was_not_found() {
    let repo = repository();
    let outside = tempfile::tempdir().unwrap();
    let (code, said) = gate(repo.path(), outside.path(), &["sh", "git"]);
    // The gate had taken its directory, so it names it.
    let out = outside.path().join("out");
    assert_eq!(
        (code, said),
        (
            3,
            format!(
                "ERROR  cargo was not found on PATH; install Rust with rustup, or put cargo on PATH\n\noutput  {}\n",
                out.display()
            )
        )
    );
}
