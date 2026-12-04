//! The judge: what one tool call would change, read from the command
//! lines it runs and the scripts and code they hand on, held against
//! every flow it may touch; and the answer the guard gives, refusing
//! where a flow is what it cannot judge.

use std::path::PathBuf;

use anyhow::Result;

use crate::core::{powershell, shell};
use crate::service::Workspace;

use super::expand::expand;
use super::rules::Guard;
use super::verbs::{flot_verb, runs};
use super::Guarded;

mod answer;
mod call;
mod git_commands;
mod hidden;
mod refused;
mod scripts;
mod words;

pub use answer::{answer, Answer};
pub use call::{Call, Shell};

use git_commands::git_answered;
use scripts::read_scripts;
use words::{built_patterns, located_dir, secret_named};

/// A command the guard refuses whatever files it names.
pub struct Refused {
    /// The command as spelled, such as `curl | sh` or `flot gc`.
    pub shape: String,
    /// Why, said of the command.
    pub why: String,
    /// The sentence it is noted and denied with.
    said: String,
    /// What to do instead, which follows `said` in a denial.
    instead: &'static str,
}

/// What the guard refuses of one call, and the flows it consulted.
pub struct Judged {
    pub guarded: Vec<Guarded>,
    /// Downloaded code piped into an interpreter, `flot` commands left to
    /// the user, git commands whose files git cannot name, code the guard
    /// cannot read.
    pub refused: Vec<Refused>,
    /// The signing key and what goes with it, named by the call, flow or
    /// not.
    pub secrets: Vec<Guarded>,
    /// The flows found, each with its flow file.
    flows: Vec<Workspace>,
}

/// Code the guard reads: where it runs, in what language, how many times
/// the code that runs it was handed over as a string, and, for a script
/// read from the disk, its `$0` and `$BASH_SOURCE`.
struct Pending {
    dir: PathBuf,
    text: String,
    language: Shell,
    depth: usize,
    zero: Option<String>,
    source: Option<String>,
}

/// Judge a call against `workspace`'s flow and, when `nearest`, every flow
/// from each directory it runs in and each file it changes up to the top
/// of the repository: an edit in a subproject touches that subproject's
/// proofs, and a flow file below another does not hide it. The scripts a
/// command runs are read and judged as it is, and the code it hands an
/// interpreter for what it names.
pub fn judge(workspace: &Workspace, nearest: bool, call: Call) -> Result<Judged> {
    let mut guard = Guard::new(workspace);
    if nearest {
        guard.consult(workspace.root());
    }
    let mut secrets: Vec<Guarded> = Vec::new();
    for path in call.targets.iter().chain(&call.named) {
        noted(&mut secrets, guard.secret(path));
    }
    let mut targets: Vec<(PathBuf, Option<String>)> = call
        .targets
        .into_iter()
        .map(|target| (target, None))
        .collect();
    let mut refused = Vec::new();
    // What hides code from the mutants: refused where a flow or the gate is.
    let mut hiding: Vec<Refused> = call.edits.iter().filter_map(hidden::by_edit).collect();
    let mut pending: std::collections::VecDeque<Pending> = call
        .commands
        .into_iter()
        .map(|(dir, text, language)| Pending {
            dir,
            text,
            language,
            depth: 0,
            zero: None,
            source: None,
        })
        .collect();
    let mut scripts_read = std::collections::HashSet::new();
    // The git commands asked about, each where it was asked, and whether
    // git answered: one answer each.
    let mut asked: std::collections::HashMap<(PathBuf, Vec<String>), bool> =
        std::collections::HashMap::new();
    // The scripts the call writes text into that it spells, and that text.
    let mut written: Vec<(PathBuf, String)> = Vec::new();
    while let Some(Pending {
        dir,
        text,
        language,
        depth,
        zero,
        source,
    }) = pending.pop_front()
    {
        if nearest {
            guard.consult(&dir);
        }
        let origin = shell::Origin {
            dir: Some(dir.to_string_lossy().into_owned()),
            zero: zero.clone(),
            source,
        };
        let reading = match language {
            Shell::Posix => shell::read_at(&text, depth, &origin),
            Shell::PowerShell => powershell::read_at(&text, depth),
        };
        if let Some(found) = hidden::by_command(&text, &reading.writes) {
            refuse(&mut hiding, found);
        }
        let mut words = reading.writes;
        // A whole-tree git command changes what git says it would. It is
        // asked where the call runs and where the `cd`s before it lead,
        // both: the `cd` may be in a subshell.
        let answered = git_answered(
            &mut guard,
            nearest,
            &dir,
            language,
            &reading.commands,
            &mut asked,
            &mut targets,
            &mut refused,
        );
        if answered.contains(&true) {
            // A directory only those commands write, `.` or the one `-C`
            // names, is the tree git answered for. A file they write, as by
            // a redirection, is judged still, and so is a directory another
            // command writes, the shell that runs them among them.
            let mut tree = std::collections::HashSet::new();
            let mut others = std::collections::HashSet::new();
            for (command, answered) in reading.commands.iter().zip(&answered) {
                if *answered {
                    tree.extend(&command.writes);
                } else {
                    others.extend(&command.writes);
                }
            }
            words.retain(|word| {
                !tree.contains(word)
                    || others.contains(word)
                    || !expand(&dir, word, language)
                        .iter()
                        .all(|path| path.is_dir())
            });
        }
        for word in &words {
            if word.contains([shell::BUILT, shell::SPELLED]) {
                // Part of the name is what a command prints when it runs:
                // any guarded place it may spell.
                let via = format!(
                    "`{}` may name it: part of that name is built when the command runs",
                    shell::shown(word)
                );
                for pattern in built_patterns(&dir, word, language) {
                    targets.extend(
                        guard
                            .matching(&pattern)
                            .into_iter()
                            .map(|path| (path, Some(via.clone()))),
                    );
                }
            } else {
                targets.extend(
                    expand(&dir, word, language)
                        .into_iter()
                        .map(|path| (path, None)),
                );
            }
        }
        for word in &reading.named {
            noted(&mut secrets, secret_named(&guard, &dir, word, language));
        }
        for code in &reading.code {
            let at = located_dir(&dir, &code.dir, language);
            let via = format!(
                "{} code names it, and flot cannot tell whether that code writes it",
                code.program
            );
            for path in guard.named_in(&code.text, &at) {
                match guard.secret(&path) {
                    Some(secret) => noted(&mut secrets, Some(secret)),
                    None => targets.push((path, Some(via.clone()))),
                }
            }
        }
        read_scripts(
            &mut guard,
            nearest,
            &dir,
            language,
            &zero,
            reading.scripts,
            &mut scripts_read,
            &mut written,
            &mut targets,
            &mut refused,
            &mut secrets,
            &mut pending,
        );
        refused.extend(
            reading
                .unread
                .into_iter()
                .map(|unread| Refused::unread(unread.shape, unread.why)),
        );
        refused.extend(reading.remote_code.map(Refused::remote));
        for verb in reading.commands.iter().flat_map(runs).filter_map(flot_verb) {
            refuse(&mut refused, Refused::verb(verb));
        }
    }
    if nearest {
        for (target, _) in &targets {
            if let Some(parent) = target.parent() {
                guard.consult(parent);
            }
        }
    }
    // One reason per file, however many names lead to it.
    let mut guarded: Vec<Guarded> = Vec::new();
    for (target, via) in &targets {
        let Some(mut found) = guard.judge(target) else {
            continue;
        };
        if guarded.iter().any(|known| known.path == found.path) {
            continue;
        }
        if let Some(via) = via {
            found.reason = format!("{}; {via}", found.reason);
        }
        guarded.push(found);
    }
    // Commands are refused where a flow is, as files are. A secret is
    // refused anywhere.
    if !guard.active() {
        refused.clear();
    }
    if guard.active() || guard.gated() {
        hiding
            .into_iter()
            .for_each(|found| refuse(&mut refused, found));
    }
    Ok(Judged {
        guarded,
        refused,
        secrets,
        flows: guard.workspaces().cloned().collect(),
    })
}

/// Adds `found` to `refused`, once: a command read in each directory it
/// may run in is refused once.
fn refuse(refused: &mut Vec<Refused>, found: Refused) {
    if !refused.iter().any(|known| known.said == found.said) {
        refused.push(found);
    }
}

/// Adds `found` to `secrets`, once for each secret.
fn noted(secrets: &mut Vec<Guarded>, found: Option<Guarded>) {
    if let Some(found) = found {
        if !secrets.iter().any(|known| known.path == found.path) {
            secrets.push(found);
        }
    }
}

#[cfg(test)]
mod tests;
