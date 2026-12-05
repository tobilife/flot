use std::collections::BTreeSet;
use std::path::Path;

use super::{left_out as unbuilt, named};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn dep_info_names_each_target_and_prerequisite_with_its_escaped_spaces() {
    // Only a space is escaped: any other backslash is the path's own.
    let text = "/t/deps/a-1: /w/src/lib.rs /w/my\\ dir/b.rs /w/a\\b.rs\n\n/w/src/lib.rs:\n# env-dep:X=1\n/w/my\\ dir/b.rs:\n";
    let paths: Vec<String> = named(text)
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        paths,
        [
            "/t/deps/a-1",
            "/w/src/lib.rs",
            "/w/my dir/b.rs",
            "/w/a\\b.rs",
            "/w/src/lib.rs",
            "/w/my dir/b.rs"
        ]
    );
}

#[test]
fn a_file_of_a_built_package_no_dep_info_names_is_unbuilt() {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("work");
    let target = dir.path().join("target");
    for file in [
        "Cargo.toml",
        "src/lib.rs",
        "src/unix.rs",
        "src/windows.rs",
        "other/Cargo.toml",
        "other/src/lib.rs",
    ] {
        write(&copy.join(file), "");
    }
    let rule = |files: &[&str]| {
        let named: Vec<String> = files
            .iter()
            .map(|file| copy.join(file).to_string_lossy().replace(' ', "\\ "))
            .collect();
        format!("{}: {}\n", target.join("x").display(), named.join(" "))
    };
    let packages = BTreeSet::from([copy.clone()]);
    let changed = [
        "src/lib.rs",
        "src/unix.rs",
        "src/windows.rs",
        "other/src/lib.rs",
    ];

    // Nothing of the copy named: no file is said to be unbuilt.
    assert!(unbuilt(&copy, &target, &packages, changed).is_empty());

    // Cargo names a file of the workspace relative to where it ran.
    write(
        &target.join("debug/deps/flot-1.d"),
        &format!("{}: src/lib.rs\n", target.join("x").display()),
    );
    // And any other in full, `..` and all.
    write(
        &target.join("debug/deps/flot-0.d"),
        &rule(&["src/sub/../unix.rs"]),
    );
    // What incremental state holds is not what was built.
    write(
        &target.join("debug/incremental/flot-1/x.d"),
        &rule(&["src/windows.rs"]),
    );
    // `other` is no package the build built: cargo-mutants judges it.
    assert_eq!(
        unbuilt(&copy, &target, &packages, changed),
        BTreeSet::from(["src/windows.rs".to_string()])
    );

    // A build script's dep-info counts as well.
    write(
        &target.join("debug/build/flot-2/build_script_build-2.d"),
        &rule(&["src/windows.rs"]),
    );
    assert!(unbuilt(&copy, &target, &packages, changed).is_empty());
}
