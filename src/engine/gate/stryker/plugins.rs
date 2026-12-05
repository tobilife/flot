//! StrykerJS's plugins, as the project's `node_modules` holds them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The packages of `@stryker-mutator` StrykerJS itself is, not plugins.
const NOT_PLUGINS: [&str; 4] = ["core", "api", "util", "instrumenter"];

/// The entry file of each `@stryker-mutator` plugin in the `node_modules`
/// of `dirs`, nearest first, as Node finds a package: the nearest of each
/// name. StrykerJS looks for its plugins only beside its own package, which
/// pnpm keeps apart from them, so the gate names them. None when no
/// `node_modules` holds one, and StrykerJS looks for them as it does.
pub fn plugins(dirs: &[PathBuf]) -> Option<Vec<String>> {
    let mut found = BTreeMap::new();
    for dir in dirs {
        let org = dir.join("node_modules/@stryker-mutator");
        let Ok(entries) = std::fs::read_dir(&org) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if NOT_PLUGINS.contains(&name.as_str()) || found.contains_key(&name) {
                continue;
            }
            let package = entry.path();
            if let Some(file) = entry_file(&package) {
                found.insert(name, package.join(file).to_string_lossy().into_owned());
            }
        }
    }
    (!found.is_empty()).then(|| found.into_values().collect())
}

/// The file `import` of the package at `package` loads: its `exports`' for
/// `.`, by the first of its conditions that Node's `import` meets
/// (`import`, `node`, `default`), else its `main`, else `index.js`. None
/// when it has no `package.json`.
fn entry_file(package: &Path) -> Option<String> {
    let text = std::fs::read(package.join("package.json")).ok()?;
    let manifest: Value = serde_json::from_slice(&text).ok()?;
    let exports = &manifest["exports"];
    let dot = match exports.get(".") {
        Some(dot) => dot,
        None => exports,
    };
    let mut entry = dot;
    while let Value::Object(conditions) = entry {
        let met = conditions
            .iter()
            .find(|(condition, _)| matches!(condition.as_str(), "import" | "node" | "default"));
        match met {
            Some((_, next)) => entry = next,
            None => break,
        }
    }
    let entry = entry
        .as_str()
        .or_else(|| manifest["main"].as_str())
        .unwrap_or("index.js");
    Some(entry.trim_start_matches("./").to_string())
}

#[cfg(test)]
mod tests;
