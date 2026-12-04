//! Why changing a path would touch a flow's proofs or decide whether
//! they are checked: the rule that guards it as named, where it leads
//! through links, the guarded file it is another name of, and what a
//! directory holds.

use std::path::{Path, PathBuf};

use crate::service::DEFAULT_FLOW_FILE;

#[cfg(unix)]
use super::super::paths::files_below;
use super::super::paths::{
    below, folded, harness, normalize, on_disk, proof_match, resolve, strip_base, user_harness,
    FOLDS_CASE, GUARD_WALK_LIMIT,
};
use super::super::Guarded;
use super::{Guard, Guarding};

impl Guarding {
    /// Why `relative` (to the flow's directory) is part of this flow's
    /// evidence, if it is.
    fn evidence(&self, relative: &str) -> Option<String> {
        let name = folded(relative);
        let flow_file = self
            .workspace
            .flow_path
            .file_name()
            .map(|file| folded(&file.to_string_lossy()));
        let store = crate::store::STORE_DIR;
        let reason = if Some(&name) == flow_file.as_ref() {
            "it is the flow file, which says what proves the work".to_string()
        } else if name == store || name.starts_with(&format!("{store}/")) {
            "it is in the flot store, which holds the evidence".to_string()
        } else if let Some((_, _, step)) = self
            .proofs
            .iter()
            .find(|(pattern, _, _)| pattern.matches_with(relative, proof_match()))
        {
            format!("the proof of step `{step}` reads it")
        } else if name.rsplit('/').next() == Some(DEFAULT_FLOW_FILE) {
            "it would be another flow file in this flow's project, which can change what proves the work and which flow guards it".to_string()
        } else {
            return None;
        };
        Some(reason)
    }
}

impl Guard {
    /// Why changing `path` (absolute), or anything below it, would touch a
    /// flow's proofs or decide whether they are checked, if it would. The
    /// path is judged as named, then where it leads through links, then as
    /// another name of a guarded file, then, for a directory, by what it
    /// holds.
    pub(in crate::service::guard) fn judge(&self, path: &Path) -> Option<Guarded> {
        if self.flows.is_empty() && self.gated.is_empty() {
            return None;
        }
        let named = normalize(path);
        if let Some((path, reason)) = self.rule(&named) {
            return Some(Guarded { path, reason });
        }
        let resolved = resolve(&named);
        let reason = (resolved != named)
            .then(|| self.rule(&resolved))
            .flatten()
            .map(|(to, reason)| format!("it leads to {to}: {reason}"))
            .or_else(|| {
                self.hard_link(&resolved)
                    .map(|(to, reason)| format!("it is a hard link to {to}: {reason}"))
            })
            .or_else(|| resolved.is_dir().then(|| self.holds(&resolved)).flatten())?;
        Some(Guarded {
            path: self.name(&named),
            reason,
        })
    }

    /// The rule that guards `path` as it is named, without following links
    /// or looking below it: the name it goes by, from the flow or
    /// repository whose rule it is, and why.
    fn rule(&self, path: &Path) -> Option<(String, String)> {
        // The binary first: it is the binary wherever it is, a flot store
        // included, where a proof built on a copy of the work leaves it,
        // and by whatever name, as macOS's `/var` for `/private/var`.
        if let Some(exe) = self.exe.as_deref() {
            let same = |path: &Path| strip_base(path, exe, FOLDS_CASE).as_deref() == Some("");
            let name = |path: &Path| path.file_name().map(|name| folded(&name.to_string_lossy()));
            if name(path) == name(exe) && (same(path) || same(&resolve(path))) {
                return Some((
                    path.display().to_string(),
                    "it is the flot binary that enforces this guard".to_string(),
                ));
            }
        }
        for flow in &self.flows {
            if let Some(relative) = below(path, &flow.roots) {
                if let Some(reason) = flow.evidence(&relative) {
                    return Some((relative, reason));
                }
            }
        }
        for flow in &self.flows {
            if let Some(relative) = below(path, &flow.tops) {
                if let Some(reason) = harness(&relative) {
                    return Some((relative, reason));
                }
            }
        }
        for gated in &self.gated {
            if let Some(relative) = below(path, &gated.tops) {
                if let Some(reason) = harness(&relative).or_else(|| gated.policy(&relative)) {
                    return Some((relative, reason));
                }
            }
        }
        let relative = below(path, &self.home)?;
        user_harness(&relative).map(|reason| (format!("~/{relative}"), reason))
    }

    /// `path` as the guard names it: as written, or else as it resolves,
    /// since a path can be named through a link the bases are not, as
    /// macOS's `/var` is to `/private/var`.
    pub(super) fn name(&self, path: &Path) -> String {
        if let Some(named) = self.named_below(path) {
            return named;
        }
        self.named_below(&resolve(path))
            .unwrap_or_else(|| path.display().to_string())
    }

    /// `path` relative to the flow or home directory that holds it.
    fn named_below(&self, path: &Path) -> Option<String> {
        let relative = self
            .flows
            .iter()
            .find_map(|flow| below(path, &flow.roots))
            .or_else(|| self.flows.iter().find_map(|flow| below(path, &flow.tops)))
            .or_else(|| self.gated.iter().find_map(|gated| below(path, &gated.tops)));
        Some(match relative {
            Some(relative) if relative.is_empty() => ".".to_string(),
            Some(relative) => relative,
            None => match below(path, &self.home)? {
                relative if relative.is_empty() => "~".to_string(),
                relative => format!("~/{relative}"),
            },
        })
    }

    /// Where guarded files are known to be, as far as they exist: each
    /// flow's file, store and proofs (a pattern by its matches), its
    /// repository's harness, the user's Claude Code settings and plugins,
    /// and flot itself.
    pub(super) fn places(&self) -> Vec<PathBuf> {
        let mut places = Vec::new();
        for flow in &self.flows {
            let root = &flow.workspace.root;
            places.push(flow.workspace.flow_path.clone());
            places.push(root.join(crate::store::STORE_DIR));
            for (_, pattern, _) in &flow.proofs {
                places.extend(on_disk(root, pattern));
            }
            let top = &flow.tops[0];
            for place in [
                ".git/config",
                ".git/hooks",
                ".github/workflows",
                ".cargo/mutants.toml",
            ] {
                places.push(top.join(place));
            }
            for dir in [top, root] {
                places.extend(on_disk(dir, ".claude/settings*.json"));
            }
        }
        if let Some(home) = self.home.first() {
            places.extend(on_disk(home, ".claude/settings*.json"));
            places.push(home.join(".claude/plugins"));
        }
        places.extend(self.exe.clone());
        let mut seen = std::collections::HashSet::new();
        places.retain(|place| place.symlink_metadata().is_ok() && seen.insert(place.clone()));
        places
    }

    /// What the directory `dir` (resolved) holds that is guarded, as a
    /// reason, if anything: what is known to be there, then what a bounded
    /// walk finds that no flow names in advance, such as another flow's
    /// file or Claude Code settings deeper down.
    fn holds(&self, dir: &Path) -> Option<String> {
        let mut held: Vec<(String, String)> = Vec::new();
        let mut note = |found: (String, String)| {
            if !held.iter().any(|(name, _)| *name == found.0) {
                held.push(found);
            }
        };
        for place in self.places() {
            let resolved = resolve(&place);
            if strip_base(&resolved, dir, FOLDS_CASE).is_some() {
                if let Some(found) = self.rule(&place).or_else(|| self.rule(&resolved)) {
                    note(found);
                }
            }
        }
        let mut queue = std::collections::VecDeque::from([dir.to_path_buf()]);
        let mut read = 0;
        'walk: while let Some(next) = queue.pop_front() {
            let Ok(entries) = std::fs::read_dir(&next) else {
                continue;
            };
            for entry in entries.flatten() {
                read += 1;
                if read > GUARD_WALK_LIMIT {
                    break 'walk;
                }
                let path = entry.path();
                if let Some(found) = self.rule(&path) {
                    note(found);
                } else if entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && entry.file_name() != ".git"
                {
                    queue.push_back(path);
                }
            }
        }
        let ((name, reason), rest) = held.split_first()?;
        let mut said = format!("it holds {name}: {reason}");
        if !rest.is_empty() {
            let shown: Vec<&str> = rest.iter().take(6).map(|(name, _)| name.as_str()).collect();
            said.push_str(&format!("; also {}", shown.join(", ")));
            if rest.len() > shown.len() {
                said.push_str(&format!(" and {} more", rest.len() - shown.len()));
            }
        }
        Some(said)
    }

    /// The guarded file that `path` (resolved) is another name of, by
    /// device and inode; where there are no inodes, none.
    fn hard_link(&self, path: &Path) -> Option<(String, String)> {
        #[cfg(not(unix))]
        {
            let _ = path;
            None
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = std::fs::metadata(path).ok()?;
            if !meta.is_file() || meta.nlink() < 2 {
                return None;
            }
            let mut files = Vec::new();
            for place in self.places() {
                if place.is_dir() {
                    files.extend(files_below(&place, GUARD_WALK_LIMIT));
                } else {
                    files.push(place);
                }
            }
            files.into_iter().find_map(|file| {
                let other = std::fs::metadata(&file).ok()?;
                if (other.dev(), other.ino()) != (meta.dev(), meta.ino()) {
                    return None;
                }
                self.rule(&file).or_else(|| self.rule(&resolve(&file)))
            })
        }
    }
}

#[cfg(test)]
mod tests;
