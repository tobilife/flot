//! Which mutants are in code no test here can run: the compiler's warnings
//! read, and a crate checked.

use std::path::Path;
use std::process::Command;

use crate::core::gate::parse_policy;
use crate::core::gate::schemata::{file_mark, mark};
use crate::core::mutants::CargoMutant;
use crate::engine::exec::StopSignal;

use super::super::Fast;
use super::{left_out, said, uncompiled, Marked};

/// A mutant of `file` that starts at a line and column.
fn mutant(file: &str, (line, column): (u32, u32)) -> CargoMutant {
    serde_json::from_value(serde_json::json!({
        "name": format!("{file}:{line}:{column}: m"),
        "file": file,
        "span": {
            "start": {"line": line, "column": column},
            "end": {"line": line, "column": column + 1},
        },
        "replacement": "0",
    }))
    .unwrap()
}

#[test]
fn a_mutant_is_left_out_when_its_file_was_compiled_and_its_cfgs_were_not() {
    let warning = |name: &str| {
        let message = format!("unused macro definition: `{name}`");
        serde_json::json!({"reason": "compiler-message", "message": {"message": message}})
            .to_string()
    };
    let printed = [
        warning(&file_mark(1)),
        warning(&mark(1, 1)),
        warning(&mark(3, 1)),
        warning("mine"),
        "not JSON".into(),
        serde_json::json!({"reason": "compiler-artifact", "message": {"message": "x"}}).to_string(),
        serde_json::json!({"reason": "build-finished", "success": true}).to_string(),
    ]
    .join("\n");
    let (warned, success) = said(&printed);
    assert!(success);
    assert_eq!(
        warned,
        [file_mark(1), mark(1, 1), mark(3, 1)].into_iter().collect()
    );
    let marked = [
        Marked {
            number: 1,
            whole: false,
            mutants: vec![(0, 1), (1, 2), (2, 2)],
        },
        // Not compiled at all, a `cfg` over all of it: left out.
        Marked {
            number: 2,
            whole: true,
            mutants: vec![(3, 1)],
        },
        // Not compiled at all, for all the text tells: nothing said.
        Marked {
            number: 3,
            whole: false,
            mutants: vec![(4, 2)],
        },
    ];
    assert_eq!(left_out(&warned, &marked), [1, 2, 3].into());
    let failed = serde_json::json!({"reason": "build-finished", "success": false}).to_string();
    assert!(!said(&failed).1);
    assert!(!said("").1);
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

const LIB: &str = "pub mod off;\npub fn kept(x: u32) -> u32 {\n    #[cfg(any())]\n    let x = x + 1;\n    if cfg!(any()) { x * 2 } else { x }\n}\n\n#[cfg(any())]\nmod never {\n    pub fn gone() -> u32 {\n        2\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    fn only_tested() -> u32 {\n        3\n    }\n}\n";
const OFF: &str = "#![cfg(any())]\npub fn off() -> u32 {\n    4\n}\n";
const CLI: &str = "pub fn run() {\n    if cfg!(test) {\n        println!();\n    }\n}\n";

#[test]
fn a_mutant_in_code_a_cfg_leaves_out_or_never_runs_is_found_and_the_copy_put_back() {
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
    // The crate denies warnings: the marks are warned of all the same.
    let lib = format!("#![deny(warnings)]\n#![allow(unused)]\n{LIB}");
    for (file, text) in [
        ("src/lib.rs", lib.as_str()),
        ("src/off.rs", OFF),
        (
            "src/main.rs",
            "mod cli;\n\nfn main() {\n    cli::run();\n}\n",
        ),
        ("src/cli.rs", CLI),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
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
    // Lines in `LIB` are 2 on in the crate.
    let mutants = [
        mutant("src/lib.rs", (6, 15)),
        mutant("src/lib.rs", (7, 22)),
        mutant("src/lib.rs", (7, 37)),
        mutant("src/lib.rs", (13, 9)),
        mutant("src/lib.rs", (20, 9)),
        mutant("src/off.rs", (3, 5)),
        mutant("src/cli.rs", (3, 9)),
        mutant("src/lib.rs", (4, 5)),
    ];
    let found = uncompiled(&root, &copy, &fast, &mutants, &(0..8).collect()).unwrap();
    // 7 is held by no `cfg`; the rest are checked.
    assert_eq!(found, Some((7, [0, 1, 3, 5].into())));
    for file in ["src/lib.rs", "src/off.rs", "src/cli.rs"] {
        assert_eq!(
            std::fs::read_to_string(copy.join(file)).unwrap(),
            std::fs::read_to_string(root.join(file)).unwrap(),
        );
    }
    // Nothing held by a `cfg`, nothing checked.
    assert_eq!(
        uncompiled(&root, &copy, &fast, &mutants, &[7].into()).unwrap(),
        None
    );
    // A check that fails says nothing.
    std::fs::write(root.join("src/main.rs"), "fn main() { not_rust }\n").unwrap();
    git(&root, &["commit", "-qam", "b"]);
    super::work::copy(&root, &copy).unwrap();
    let refused = uncompiled(&root, &copy, &fast, &mutants, &[0, 1].into()).unwrap_err();
    assert!(format!("{refused:#}").contains("failed"), "{refused:#}");
}
