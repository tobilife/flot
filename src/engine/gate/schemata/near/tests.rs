use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::core::mutants::CargoMutant;

use super::super::Binary;
use super::picked;

/// A mutant of `file` in `package`.
fn mutant(file: &str, package: &str) -> CargoMutant {
    serde_json::from_value(serde_json::json!({
        "name": format!("{file}:1:1: m"),
        "file": file,
        "package": package,
        "span": {"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 2}},
    }))
    .unwrap()
}

/// A test binary of `package` built from `root` in `/copy`.
fn binary(package: &str, root: &str) -> Binary {
    Binary {
        package: package.into(),
        path: "t".into(),
        dir: "/copy".into(),
        root: PathBuf::from("/copy").join(root),
        env: BTreeMap::new(),
    }
}

/// `count` tests of the module `module`, and one of `other`.
fn tests(module: &str, count: usize) -> BTreeSet<String> {
    let mut tests: BTreeSet<String> = (0..count)
        .map(|n| format!("{module}::tests::t{n}"))
        .collect();
    tests.insert("other::tests::t".into());
    tests
}

#[test]
fn the_tests_near_are_those_of_the_modules_of_the_mutants_of_each_binary_s_package() {
    let mutants = [
        mutant("src/a.rs", "p"),
        mutant("q/src/b.rs", "q"),
        mutant("src/lib.rs", "p"),
    ];
    let functions = BTreeMap::from([(1, 1), (2, 2), (3, 3)]);
    let binaries = [
        binary("p", "src/lib.rs"),
        binary("q", "q/src/lib.rs"),
        binary("p", "tests/it.rs"),
    ];
    let listed = [tests("a", 100), tests("b", 2), tests("a", 2)];
    let near = picked("/copy".as_ref(), &binaries, &listed, &mutants, &functions);
    assert_eq!(near[0].len(), 100);
    assert!(near[0].iter().all(|test| test.starts_with("a::")));
    assert_eq!(
        near[1],
        tests("b", 2)
            .into_iter()
            .filter(|t| t.starts_with("b::"))
            .collect()
    );
    // An integration test's tree holds no `src/a.rs`.
    assert!(near[2].is_empty());
    // Past 100 near, or all of a binary's tests, none.
    let listed = [tests("a", 101), tests("b", 2), tests("a", 2)];
    assert!(picked("/copy".as_ref(), &binaries, &listed, &mutants, &functions)[0].is_empty());
    let all: BTreeSet<String> = ["a::tests::t".to_string()].into();
    let listed = [all, tests("b", 2), tests("a", 2)];
    assert!(picked("/copy".as_ref(), &binaries, &listed, &mutants, &functions)[0].is_empty());
    // A binary not built in the copy has none near.
    let elsewhere = [binary("p", "src/lib.rs")];
    let listed = [tests("a", 2)];
    assert!(picked("/other".as_ref(), &elsewhere, &listed, &mutants, &functions)[0].is_empty());
}

/// cargo names a root as the file system resolves it, as `/private/var`
/// for `/var` on macOS.
#[cfg(unix)]
#[test]
fn a_root_is_found_in_the_copy_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    std::fs::create_dir_all(copy.join("src")).unwrap();
    std::fs::write(copy.join("src/lib.rs"), "").unwrap();
    std::os::unix::fs::symlink(&copy, dir.path().join("link")).unwrap();
    let mut linked = binary("p", "src/lib.rs");
    linked.root = dir.path().join("link/src/lib.rs");
    let copy = copy.canonicalize().unwrap();
    let mutants = [mutant("src/a.rs", "p")];
    let functions = BTreeMap::from([(1, 1)]);
    let near = picked(&copy, &[linked], &[tests("a", 2)], &mutants, &functions);
    assert_eq!(near[0].len(), 2);
}
