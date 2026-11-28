//! Why reading a path would let an agent sign runs as the user: the
//! signing key, a copy flot keeps of one, the host secret beside it, or
//! the directory that holds them.

use std::path::{Path, PathBuf};

use super::super::paths::{folded, normalize, strip_base, FOLDS_CASE};
use super::super::Guarded;
use super::Guard;

impl Guard {
    /// Why reading `path` (absolute) would let an agent sign runs as the
    /// user, if it would: it is the signing key, a copy flot keeps of one,
    /// the host secret beside it, or the directory that holds them, as
    /// named or where it leads through links. Only a path that goes by the
    /// name of one is followed, as through a link to the directory above
    /// the key: a link of another name to the key itself is made by a
    /// command that names the key. Unlike what [`Guard::judge`] finds, a
    /// secret is one with or without a flow.
    pub(in crate::service::guard) fn secret(&self, path: &Path) -> Option<Guarded> {
        let named = normalize(path);
        let reason = self.secret_reason(&named).or_else(|| {
            let name = folded(&named.file_name()?.to_string_lossy());
            let known = self.key.iter().any(|key| {
                let file = key.file_name().map(|file| folded(&file.to_string_lossy()));
                let dir = key
                    .parent()
                    .and_then(Path::file_name)
                    .map(|dir| folded(&dir.to_string_lossy()));
                file.is_some_and(|file| {
                    name == file
                        || name.starts_with(&format!("{file}."))
                        || name.starts_with(&format!(".{file}."))
                }) || dir.as_deref() == Some(name.as_str())
                    || name == "host.secret"
            });
            if !known {
                return None;
            }
            self.secret_reason(&named.canonicalize().ok()?)
        })?;
        Some(Guarded {
            path: self.name(&named),
            reason: reason.to_string(),
        })
    }

    pub(super) fn secret_reason(&self, path: &Path) -> Option<&'static str> {
        for key in &self.key {
            let (Some(dir), Some(file)) = (key.parent(), key.file_name()) else {
                continue;
            };
            let Some(relative) = strip_base(path, dir, FOLDS_CASE) else {
                continue;
            };
            if relative.is_empty() {
                // A directory that holds the work too, such as a project the
                // key was put in, is named for the work.
                let holds_work = self
                    .flows
                    .iter()
                    .flat_map(|flow| flow.roots.iter().chain(&flow.tops))
                    .chain(&self.home)
                    .any(|base| strip_base(base, dir, FOLDS_CASE).is_some());
                if !holds_work {
                    return Some(
                        "it holds the signing key, and an agent that reads it can sign runs as the user",
                    );
                }
                continue;
            }
            let name = folded(&relative);
            let file = folded(&file.to_string_lossy());
            if name == file
                || name.starts_with(&format!("{file}."))
                || name.starts_with(&format!(".{file}."))
            {
                return Some(
                    "it is the signing key, or a copy flot keeps of one, and an agent that reads it can sign runs as the user",
                );
            }
            if name == "host.secret" {
                return Some(
                    "it is the host secret beside the signing key, which seals this host's trust list, and an agent that reads it can make a key of its own trusted and sign runs as the user",
                );
            }
        }
        None
    }

    /// The secrets as they are on disk, for a wildcard to be matched
    /// against: the signing key, the host secret, what else in their
    /// directory is one, and the directory.
    pub(in crate::service::guard) fn secrets(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for key in &self.key {
            let Some(dir) = key.parent() else {
                continue;
            };
            found.push(key.clone());
            found.push(dir.join("host.secret"));
            found.push(dir.to_path_buf());
            if let Ok(entries) = std::fs::read_dir(dir) {
                found.extend(
                    entries
                        .flatten()
                        .map(|entry| entry.path())
                        .filter(|path| self.secret_reason(path).is_some()),
                );
            }
        }
        let mut seen = std::collections::HashSet::new();
        found.retain(|path| seen.insert(path.clone()));
        found
    }
}

#[cfg(all(test, unix))]
mod tests;
