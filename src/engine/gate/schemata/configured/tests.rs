//! Tests of reading cargo's `[env]` as `cargo test` sets it.

use std::collections::BTreeMap;
use std::path::Path;

use super::{env, home};

fn write(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn pairs(env: BTreeMap<String, String>) -> Vec<(String, String)> {
    env.into_iter().collect()
}

#[test]
fn the_nearest_configuration_sets_a_variable_and_cargos_own_comes_last() {
    let dir = tempfile::tempdir().unwrap();
    let (root, home) = (dir.path().join("w"), dir.path().join("home"));
    let package = root.join("crates/a");
    write(
        &root.join(".cargo/config.toml"),
        "[env]\nNEAR = \"root\"\nROOT = \"r\"\n",
    );
    write(
        &package.join(".cargo/config.toml"),
        "[build]\njobs = 2\n[env]\nNEAR = \"package\"\n",
    );
    write(
        &home.join("config.toml"),
        "[env]\nROOT = \"home\"\nHOME_ONLY = \"h\"\n",
    );
    let found = env(&package, Some(&home), &|_| false);
    assert_eq!(
        pairs(found),
        [
            ("HOME_ONLY".into(), "h".into()),
            ("NEAR".into(), "package".into()),
            ("ROOT".into(), "r".into()),
        ]
    );
    // None of it without a home, nor where nothing is configured.
    assert_eq!(env(&package, None, &|_| false).len(), 2);
    assert!(env(&dir.path().join("none"), None, &|_| false).is_empty());
}

#[test]
fn a_variable_already_set_is_kept_unless_forced_and_a_relative_one_is_a_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join(".cargo/config.toml"),
        concat!(
            "[env]\n",
            "SET = \"no\"\n",
            "FORCED = { value = \"yes\", force = true }\n",
            "UNFORCED = { value = \"no\", force = false }\n",
            "DATA = { value = \"tests/data\", relative = true }\n",
            "PLAIN = { value = \"tests/data\", relative = false }\n",
            "NO_VALUE = { force = true }\n",
            "NUMBER = 3\n",
        ),
    );
    let present = |name: &str| ["SET", "FORCED", "UNFORCED"].contains(&name);
    assert_eq!(
        pairs(env(root, None, &present)),
        [
            (
                "DATA".into(),
                root.join("tests/data").to_string_lossy().into()
            ),
            ("FORCED".into(), "yes".into()),
            ("PLAIN".into(), "tests/data".into()),
        ]
    );
}

#[test]
fn of_config_and_config_toml_cargo_reads_config_and_a_broken_file_sets_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join(".cargo/config"), "[env]\nFROM = \"config\"\n");
    write(&root.join(".cargo/config.toml"), "[env]\nFROM = \"toml\"\n");
    assert_eq!(
        pairs(env(root, None, &|_| false)),
        [("FROM".into(), "config".into())]
    );
    write(
        &root.join("a/.cargo/config.toml"),
        "[env\nFROM = \"broken\"\n",
    );
    write(&root.join("b/.cargo/config.toml"), "env = 1\n");
    for dir in ["a", "b"] {
        assert_eq!(
            pairs(env(&root.join(dir), None, &|_| false)),
            [("FROM".into(), "config".into())]
        );
    }
}

#[test]
fn cargos_own_directory_is_cargo_home_else_dot_cargo_in_home() {
    let set = |vars: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.into())
        }
    };
    let both = set(&[("CARGO_HOME", "/c"), ("HOME", "/h")]);
    assert_eq!(home(&both), Some("/c".into()));
    let empty = set(&[("CARGO_HOME", ""), ("HOME", "/h")]);
    assert_eq!(home(&empty), Some("/h/.cargo".into()));
    assert_eq!(home(&set(&[("HOME", "")])), None);
    assert_eq!(home(&set(&[])), None);
}
