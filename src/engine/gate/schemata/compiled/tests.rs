//! Which mutants are in code the build does not compile: the functions
//! numbered, the compiler's errors read, and a crate checked.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use crate::core::gate::parse_policy;
use crate::core::gate::schemata::{file_mark, mark};
use crate::core::mutants::CargoMutant;
use crate::engine::exec::StopSignal;

use super::super::Fast;
use super::{functions, left_out, said, uncompiled};

type At = ((u32, u32), (u32, u32));

/// A mutant of `file` in the function from the line and column of `at`'s
/// first to those of its second, or in none.
fn mutant(file: &str, function: Option<At>) -> CargoMutant {
    let span = |((line, column), (to, end)): At| {
        serde_json::json!({
            "start": {"line": line, "column": column},
            "end": {"line": to, "column": end},
        })
    };
    serde_json::from_value(serde_json::json!({
        "name": format!("{file}:1:1: m"),
        "file": file,
        "span": span(((1, 1), (1, 2))),
        "function": function.map(|lines| serde_json::json!({"span": span(lines)})),
        "replacement": "0",
    }))
    .unwrap()
}

#[test]
fn the_functions_asked_of_are_numbered_once_each_by_file_and_place() {
    let mutants = [
        mutant("src/a.rs", Some(((1, 1), (3, 2)))),
        mutant("src/a.rs", Some(((1, 1), (3, 2)))),
        mutant("src/a.rs", Some(((5, 1), (7, 2)))),
        mutant("src/b.rs", Some(((1, 1), (3, 2)))),
        mutant("src/b.rs", None),
        mutant("src/c.rs", Some(((1, 1), (3, 2)))),
    ];
    let (files, of) = functions(&mutants, &[0, 1, 2, 3, 4].into());
    let places: Vec<(&str, Vec<u32>)> = files
        .iter()
        .map(|(file, functions)| (file.as_str(), functions.iter().map(|f| f.0).collect()))
        .collect();
    assert_eq!(places, [("src/a.rs", vec![1, 2]), ("src/b.rs", vec![3])]);
    assert_eq!(
        of.into_iter().collect::<Vec<_>>(),
        [(0, 1), (1, 1), (2, 2), (3, 3)]
    );
}

#[test]
fn a_function_is_left_out_when_its_file_was_compiled_and_it_was_not() {
    let error = |message: &str| {
        serde_json::json!({"reason": "compiler-message", "message": {"message": message}})
            .to_string()
    };
    let printed = [
        error(&mark(1)),
        error(&file_mark(1)),
        error(&mark(3)),
        error(&file_mark(2)),
        error("aborting due to 2 previous errors"),
        serde_json::json!({"reason": "build-finished", "success": false}).to_string(),
        "not JSON".into(),
        serde_json::json!({"reason": "compiler-artifact", "message": {"message": mark(2)}})
            .to_string(),
    ]
    .join("\n");
    let said = said(&printed);
    // 2 of file 1 was not compiled; 4 and 5 of file 3, compiled not at
    // all, say nothing.
    let marked = [(1, 1), (2, 1), (3, 2), (4, 3), (5, 3)].into();
    assert_eq!(left_out(&said, &marked), [2].into());
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

const LIB: &str = "pub fn kept() -> u32 {\n    1\n}\n\n#[cfg(any())]\nmod never {\n    pub fn gone() -> u32 {\n        2\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    fn only_tested() -> u32 {\n        3\n    }\n}\n";

#[test]
fn a_mutant_in_a_function_a_cfg_leaves_out_is_found_and_the_copy_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let (root, copy, cache) = (
        dir.path().join("root"),
        dir.path().join("copy"),
        dir.path().join("cache"),
    );
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"checked\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/lib.rs"), LIB).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "a"]);
    super::work::copy(&root, &copy).unwrap();
    let policy = parse_policy("").unwrap();
    let stop = StopSignal::default();
    let fast = Fast {
        policy: &policy,
        cache: &cache,
        jobs: 1,
        memory: 4 << 30,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(600),
        stop: &stop,
        tell: &|_| {},
    };
    let mutants = [
        mutant("src/lib.rs", Some(((1, 1), (3, 2)))),
        mutant("src/lib.rs", Some(((7, 5), (9, 6)))),
        mutant("src/lib.rs", Some(((7, 5), (9, 6)))),
        mutant("src/lib.rs", Some(((14, 5), (16, 6)))),
        mutant("src/lib.rs", None),
    ];
    let found = uncompiled(&root, &copy, &fast, &mutants, &[0, 1, 2, 3, 4].into()).unwrap();
    assert_eq!(found, [1, 2].into());
    assert_eq!(
        std::fs::read_to_string(copy.join("src/lib.rs")).unwrap(),
        LIB
    );
    // Nothing asked of, nothing checked.
    assert_eq!(
        uncompiled(&root, &copy, &fast, &mutants, &[4].into()).unwrap(),
        BTreeSet::new()
    );
    // A check that compiles none of the functions says nothing of them.
    std::fs::write(root.join("Cargo.toml"), "not a manifest").unwrap();
    git(&root, &["commit", "-qam", "b"]);
    super::work::copy(&root, &copy).unwrap();
    let refused = uncompiled(&root, &copy, &fast, &mutants, &[0, 1].into()).unwrap_err();
    assert!(
        format!("{refused:#}").contains("compiled none"),
        "{refused:#}"
    );
}
