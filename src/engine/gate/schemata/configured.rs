//! The variables cargo's configuration sets for what cargo runs: its
//! `[env]`, which a test reads when `cargo test` runs it, and so when the
//! schemata run the test binaries themselves.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The `[env]` of the configuration `cargo test` reads run in `dir`: of
/// `.cargo/config.toml` in `dir` and each directory above it, the nearest
/// first, then `config.toml` in `home`, cargo's own directory. Where both
/// are there, `.cargo/config` is read and not `.cargo/config.toml`, as
/// cargo does. A variable `present` says is set already is left as it is
/// unless its entry says `force`; a `relative` value is a path from the
/// directory the `.cargo` it is in is in.
pub(super) fn env(
    dir: &Path,
    home: Option<&Path>,
    present: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, String> {
    let mut files: Vec<PathBuf> = dir
        .ancestors()
        .filter_map(|dir| config(&dir.join(".cargo")))
        .collect();
    files.extend(home.and_then(config));
    let mut env = BTreeMap::new();
    for file in files {
        let Some(table) = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok())
        else {
            continue;
        };
        let Some(toml::Value::Table(entries)) = table.get("env") else {
            continue;
        };
        let from = file
            .parent()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""));
        for (name, entry) in entries {
            let (value, force, relative) = match entry {
                toml::Value::String(value) => (value.as_str(), false, false),
                toml::Value::Table(entry) => {
                    let Some(value) = entry.get("value").and_then(toml::Value::as_str) else {
                        continue;
                    };
                    let flag = |key: &str| entry.get(key).and_then(toml::Value::as_bool);
                    (
                        value,
                        flag("force") == Some(true),
                        flag("relative") == Some(true),
                    )
                }
                _ => continue,
            };
            if env.contains_key(name) || (present(name) && !force) {
                continue;
            }
            let value = match relative {
                true => from.join(value).to_string_lossy().into_owned(),
                false => value.to_string(),
            };
            env.insert(name.clone(), value);
        }
    }
    env
}

/// Cargo's own directory, as the variables `env` reads name it:
/// `$CARGO_HOME`, else `.cargo` in `$HOME`.
pub(super) fn home(env: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    match set("CARGO_HOME") {
        Some(home) => Some(PathBuf::from(home)),
        None => set("HOME").map(|home| Path::new(&home).join(".cargo")),
    }
}

/// The configuration file in the cargo directory `dir`, if there is one.
fn config(dir: &Path) -> Option<PathBuf> {
    ["config", "config.toml"]
        .iter()
        .map(|name| dir.join(name))
        .find(|file| file.is_file())
}

#[cfg(test)]
mod tests;
