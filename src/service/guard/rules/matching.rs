//! The guarded places a wildcard matches or code names, and whether code
//! calls something that removes, moves or writes files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::super::paths::{folded, strip_base, FOLDS_CASE};
use super::Guard;

impl Guard {
    /// Where the guard names files from: each flow's directory and
    /// repository, and the user's home directory.
    fn bases(&self) -> Vec<&Path> {
        self.flows
            .iter()
            .flat_map(|flow| [flow.roots[0].as_path(), flow.tops[0].as_path()])
            .chain(self.home.first().map(PathBuf::as_path))
            .collect()
    }

    /// `place` and each directory it is in, up to the flow, repository or
    /// home directory that holds it: what changing would change it. A place
    /// outside them all is only itself.
    fn above(place: &Path, bases: &[&Path]) -> Vec<PathBuf> {
        let mut found = vec![place.to_path_buf()];
        for dir in place.ancestors().skip(1) {
            if !bases.iter().any(|base| dir.starts_with(base)) {
                break;
            }
            found.push(dir.to_path_buf());
            if bases.contains(&dir) {
                break;
            }
        }
        found
    }

    /// The guarded places, and the directories that hold them, that
    /// `pattern` matches: what a command that changes a path built when it
    /// runs may change. A `*` in it spans directories. A place in a
    /// directory that matches too is left to that directory's reason.
    pub(in crate::service::guard) fn matching(&self, pattern: &str) -> Vec<PathBuf> {
        if self.flows.is_empty() {
            return Vec::new();
        }
        let Ok(pattern) = glob::Pattern::new(pattern) else {
            return Vec::new();
        };
        let options = glob::MatchOptions {
            case_sensitive: !FOLDS_CASE,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        };
        let bases = self.bases();
        let mut found = Vec::new();
        for place in self.places() {
            for path in Self::above(&place, &bases) {
                if pattern.matches_path_with(&path, options) && !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        let held: Vec<PathBuf> = found
            .iter()
            .filter(|path| {
                found
                    .iter()
                    .any(|dir| dir != *path && path.starts_with(dir))
            })
            .cloned()
            .collect();
        found.retain(|path| !held.contains(path));
        found
    }

    /// What `text`, code run in `dir`, names of the guarded places, the
    /// directories that hold them and the secrets: a word in it that is one
    /// by its path from a flow, its repository, the home directory or
    /// `dir`, by its absolute path, or by a file name with a dot in it, or
    /// a path inside a guarded directory. A path is taken as written, but
    /// one that follows what the code puts in, as `$ROOT/check.sh` or
    /// `{root}/check.sh`, may start anywhere, so its tail is matched too. A
    /// word with neither a dot nor a slash counts only as a string, in
    /// quotes: unquoted, as `tests` in a comment, it is code. A guarded
    /// directory, named alone, by a path or as where a path starts, counts
    /// only in code that calls something that removes, moves or writes
    /// files: code that lists `("scripts", "tests")` or joins `root` and
    /// `"cache"` to read them cannot change what the directory holds. A
    /// guarded file or a secret counts wherever it is named. Code is not
    /// read for what it does: what it names is all that can be told, and a
    /// name it builds from parts is not seen.
    pub(in crate::service::guard) fn named_in(&self, text: &str, dir: &Path) -> Vec<PathBuf> {
        let changes = changes_files(text);
        let mut exact: BTreeMap<String, PathBuf> = BTreeMap::new();
        let mut inside: BTreeMap<String, PathBuf> = BTreeMap::new();
        let bases = self.bases();
        let mut note = |path: &Path, place: bool| {
            let mut names: Vec<String> = vec![path.to_string_lossy().replace('\\', "/")];
            for base in bases.iter().copied().chain([dir]) {
                if let Some(relative) = strip_base(path, base, FOLDS_CASE) {
                    if !relative.is_empty() {
                        if self.home.first().map(PathBuf::as_path) == Some(base) {
                            names.push(format!("~/{relative}"));
                        }
                        names.push(relative);
                    }
                }
            }
            if let Some(file) = path.file_name().map(|file| file.to_string_lossy()) {
                if file.contains('.') {
                    names.push(file.into_owned());
                }
            }
            let dir_place = place && path.is_dir();
            for name in names {
                let name = folded(&name);
                if dir_place {
                    inside
                        .entry(name.clone())
                        .or_insert_with(|| path.to_path_buf());
                }
                exact.entry(name).or_insert_with(|| path.to_path_buf());
            }
        };
        if !self.flows.is_empty() {
            for place in self.places() {
                for (at, path) in Self::above(&place, &bases).iter().enumerate() {
                    note(path, at == 0);
                }
            }
        }
        for secret in self.secrets() {
            if self.secret_reason(&secret).is_some() && secret.symlink_metadata().is_ok() {
                note(&secret, false);
            }
        }
        let mut found: Vec<PathBuf> = Vec::new();
        let is_path = |c: char| c.is_alphanumeric() || "._-/\\~+@:".contains(c);
        let mut rest = text;
        while let Some(start) = rest.find(is_path) {
            let before = rest[..start].chars().next_back();
            let after_start = &rest[start..];
            let length = after_start
                .find(|c: char| !is_path(c))
                .unwrap_or(after_start.len());
            let word = &after_start[..length];
            let after = after_start[length..].chars().next();
            rest = &after_start[length..];
            let quoted = matches!(before, Some('\'' | '"' | '`')) && before == after;
            if !quoted && !word.contains(['.', '/', '\\']) {
                continue;
            }
            let glued = before.is_some_and(|c| !(c.is_whitespace() || "'\"`([{,;=<>".contains(c)));
            let word = folded(&word.replace('\\', "/"));
            let word = word.trim_end_matches('/');
            let parts: Vec<&str> = word
                .split('/')
                .enumerate()
                .filter(|(at, part)| *at == 0 || *part != ".")
                .map(|(_, part)| part)
                .take(32)
                .collect();
            // No name is `.`, so a lone `.` names nothing either way.
            let parts = match parts.split_first() {
                Some((&".", rest)) => rest.to_vec(),
                _ => parts,
            };
            let starts = if glued { parts.len() } else { 1 };
            for start in 0..starts {
                if start > 0 && parts[start].is_empty() {
                    continue;
                }
                let from = &parts[start..];
                for length in (1..=from.len()).rev() {
                    let name = from[..length].join("/");
                    let table = if length == from.len() {
                        &exact
                    } else {
                        &inside
                    };
                    if let Some(path) = table.get(&name) {
                        if !changes && path.is_dir() && self.secret_reason(path).is_none() {
                            continue;
                        }
                        if !found.contains(path) {
                            found.push(path.clone());
                        }
                    }
                }
            }
        }
        found
    }
}

/// Parts of the names of the calls with which code removes, moves or
/// writes files, as Python's `shutil.rmtree`, Node's `fs.writeFileSync`
/// and `createWriteStream` or Ruby's `FileUtils.rm_rf`.
const CHANGES_FILES: &[&str] = &[
    "rmtree",
    "rmdir",
    "remove",
    "unlink",
    "rename",
    "replace",
    "move",
    "copy",
    "write",
    "truncate",
    "rm_",
    "cp_",
    "rimraf",
    "rmsync",
    "chmod",
    "chown",
    "delete",
    "append",
    "touch",
    "emptydir",
    "outputfile",
    "symlink",
];

/// Whether `code` calls something that removes, moves or writes files: a
/// name in it, whatever its case, that holds one of [`CHANGES_FILES`] or
/// is `rm`, `mv` or `cp`, or a string that opens a file to write, as
/// Python's `'w'` or Perl's `'>'`.
fn changes_files(code: &str) -> bool {
    let named = code
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map(str::to_lowercase)
        .any(|name| {
            matches!(name.as_str(), "rm" | "mv" | "cp")
                || CHANGES_FILES.iter().any(|call| name.contains(call))
        });
    named
        || ['\'', '"'].into_iter().any(|quote| {
            code.split(quote).skip(1).step_by(2).any(|string| {
                let mode = !string.is_empty()
                    && string.len() <= 3
                    && string.chars().all(|c| "rwabxt+".contains(c))
                    && string.contains(['w', 'a', 'x', '+']);
                mode || string.starts_with('>') || string.starts_with("+<")
            })
        })
}

#[cfg(test)]
mod tests;
