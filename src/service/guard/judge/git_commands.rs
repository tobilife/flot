//! The whole-tree git commands a call runs, and what git says they
//! would change.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::core::shell;

use super::super::git::git_would_change;
use super::super::rules::Guard;
use super::super::verbs::{program_name, runs};
use super::words::located_dir;
use super::{refuse, Refused, Shell};

/// Which of `commands` git answered for: each whole-tree git command, asked once where it runs.
#[allow(clippy::too_many_arguments)]
pub(super) fn git_answered(
    guard: &mut Guard,
    nearest: bool,
    dir: &Path,
    language: Shell,
    commands: &[shell::Command],
    asked: &mut HashMap<(PathBuf, Vec<String>), bool>,
    targets: &mut Vec<(PathBuf, Option<String>)>,
    refused: &mut Vec<Refused>,
) -> Vec<bool> {
    let mut answered = vec![false; commands.len()];
    for (command, answered) in commands.iter().zip(&mut answered) {
        // Another host's git changes that host's repository.
        if command.remote {
            continue;
        }
        for (program, args) in runs(command).filter_map(<[String]>::split_first) {
            if !matches!(program_name(program).as_str(), "git" | "git.exe") {
                continue;
            }
            let here = located_dir(dir, &command.dir, language);
            let mut places = vec![dir.to_path_buf()];
            if here != dir && here.is_dir() {
                places.push(here);
                if nearest {
                    guard.consult(&places[1]);
                }
            }
            // What is built when the line runs is no revision or path
            // git knows: it is given as shown.
            let args: Vec<String> = args.iter().map(|arg| shell::shown(arg)).collect();
            let shape = shell::shown(format!("{program} {}", args.join(" ")).trim_end());
            for place in places {
                let question = (place, args.clone());
                if let Some(known) = asked.get(&question) {
                    *answered |= *known;
                    continue;
                }
                let answer = git_would_change(&question.0, &args);
                asked.insert(question, answer.is_some());
                let Some(answer) = answer else {
                    continue;
                };
                *answered = true;
                match answer {
                    Ok(paths) => targets.extend(
                        paths
                            .into_iter()
                            .map(|path| (path, Some(format!("`{shape}` would change it")))),
                    ),
                    Err(error) => {
                        refuse(refused, Refused::unknowable(shape.clone(), &error));
                        break;
                    }
                }
            }
        }
    }
    answered
}
