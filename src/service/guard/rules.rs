//! The rules a call is judged by: every flow that could own a file it
//! changes, each read once, and why changing or reading a path is refused.

use std::path::{Path, PathBuf};

use crate::service::{keys, Workspace, DEFAULT_FLOW_FILE};

use super::expand::home_dir;
use super::paths::{resolve, spellings};

mod gated;
mod matching;
mod protected;
mod secrets;

use gated::Gated;

/// One flow as the guard reads it, once per call.
struct Guarding {
    workspace: Workspace,
    /// The flow file, resolved, which tells two spellings of one flow apart.
    key: PathBuf,
    /// Each proof pattern, compiled and as written, with its step.
    proofs: Vec<(glob::Pattern, String, String)>,
    /// The flow's directory, as named and as resolved.
    roots: Vec<PathBuf>,
    /// The repository the flow is in, which may hold it in a subdirectory,
    /// else the flow's own directory; as named and as resolved.
    tops: Vec<PathBuf>,
}

/// What one call is judged against: every flow that could own a file it
/// changes, each read once, and what outside them decides whether proofs
/// are checked: the user's Claude Code settings and plugins, and flot.
pub(super) struct Guard {
    /// Nearest first: a file is named, and guarded, by the deepest flow
    /// that holds it.
    flows: Vec<Guarding>,
    /// Directories already looked in for a flow file.
    looked: std::collections::HashSet<PathBuf>,
    home: Vec<PathBuf>,
    /// The flot binary running the guard, resolved.
    exe: Option<PathBuf>,
    /// The signing key, as named and as resolved; none when it has no place.
    key: Vec<PathBuf>,
    /// Repositories the gate action judges.
    gated: Vec<Gated>,
}

impl Guard {
    /// A guard of `workspace`'s flow, if it has one; [`Guard::consult`] adds
    /// the others.
    pub(super) fn new(workspace: &Workspace) -> Self {
        let home = home_dir();
        let mut guard = Guard {
            flows: Vec::new(),
            looked: std::collections::HashSet::new(),
            home: home.map(|home| spellings(&home)).unwrap_or_default(),
            exe: std::env::current_exe().ok().map(|exe| resolve(&exe)),
            key: keys::default_path()
                .map(|key| spellings(&key))
                .unwrap_or_default(),
            gated: Vec::new(),
        };
        guard.add(workspace);
        if let Some(top) = workspace
            .root
            .ancestors()
            .find(|dir| dir.join(".git").exists())
        {
            guard.gate(top);
        }
        guard
    }

    fn add(&mut self, workspace: &Workspace) {
        if !workspace.flow_path.is_file() {
            return;
        }
        let key = resolve(&workspace.flow_path);
        let top = workspace
            .root
            .ancestors()
            .find(|dir| dir.join(".git").exists())
            .unwrap_or(&workspace.root);
        // A flow reached through a link too names its files from there.
        if let Some(known) = self.flows.iter_mut().find(|known| known.key == key) {
            for (spellings, dir) in [
                (&mut known.roots, workspace.root.as_path()),
                (&mut known.tops, top),
            ] {
                for spelling in self::spellings(dir) {
                    if !spellings.contains(&spelling) {
                        spellings.push(spelling);
                    }
                }
            }
            return;
        }
        // A flow file that does not parse still guards itself, the store
        // and the harness.
        let proofs = workspace
            .flow()
            .map(|flow| {
                flow.steps
                    .iter()
                    .flat_map(|step| {
                        step.proof_inputs().into_iter().filter_map(|pattern| {
                            let compiled = glob::Pattern::new(&pattern).ok()?;
                            Some((compiled, pattern, step.id.clone()))
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.flows.push(Guarding {
            workspace: workspace.clone(),
            key,
            proofs,
            roots: spellings(&workspace.root),
            tops: spellings(top),
        });
        self.flows
            .sort_by_key(|flow| std::cmp::Reverse(flow.roots[0].components().count()));
    }

    /// Add every flow file from `dir` up to the top of its repository: one
    /// that can be created below a flow does not hide the flow above it.
    pub(super) fn consult(&mut self, dir: &Path) {
        for spelling in spellings(dir) {
            for ancestor in spelling.ancestors() {
                if !self.looked.insert(ancestor.to_path_buf()) {
                    break;
                }
                let flow_path = ancestor.join(DEFAULT_FLOW_FILE);
                if flow_path.is_file() {
                    self.add(&Workspace::beside(&flow_path));
                }
                if ancestor.join(".git").exists() {
                    self.gate(ancestor);
                    break;
                }
            }
        }
    }

    /// Note `top` as gated, if the gate action judges it.
    fn gate(&mut self, top: &Path) {
        let resolved = resolve(top);
        if self
            .gated
            .iter()
            .any(|gated| gated.tops.contains(&resolved))
        {
            return;
        }
        self.gated.extend(Gated::at(top));
    }

    /// Whether the gate action judges a repository the call is in: what
    /// hides code from the mutants is refused there too.
    pub(super) fn gated(&self) -> bool {
        !self.gated.is_empty()
    }

    /// Whether any flow guards the call. Where none does, nothing is flot's
    /// to refuse.
    pub(super) fn active(&self) -> bool {
        !self.flows.is_empty()
    }

    /// The flows found, for a refusal to be noted in.
    pub(super) fn workspaces(&self) -> impl Iterator<Item = &Workspace> {
        self.flows.iter().map(|flow| &flow.workspace)
    }
}
