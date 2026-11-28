//! Programs that run the commands they are given: `ssh` on the host it
//! reaches, `xargs` with the items of its input, `find` on what it finds.

use crate::core::reading::{merge, told, Command, Reading, RUNS};

use super::super::vars::Variables;
use super::super::Origin;
use super::code::code_of;
use super::{changed, resolved, Input};

/// What `ssh` runs on the host it reaches: the command its words after the
/// destination spell, or with none the commands it is given on its input,
/// which the shell there reads. They are told for what they run: what they
/// write, and the repository a git among them changes, are that host's.
pub(super) fn ssh(args: &[String], input: Input, depth: usize) -> Reading {
    // Letters whose value is the rest of their word or the next one.
    const VALUED: &str = "BbcDEeFIiJLlmOoPpQRSWw";
    let mut destination = false;
    let mut runs = true;
    let mut reads = true;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "--" {
            at += 1;
            if destination {
                break;
            }
        } else if arg.len() > 1 && arg.starts_with('-') {
            at += 1;
            for (index, letter) in arg.char_indices().skip(1) {
                match letter {
                    'n' | 'f' => reads = false,
                    'N' | 's' => runs = false,
                    _ => {}
                }
                if VALUED.contains(letter) {
                    at += usize::from(index + letter.len_utf8() == arg.len());
                    break;
                }
            }
        } else if destination {
            break;
        } else {
            destination = true;
            at += 1;
        }
    }
    let command = args.get(at..).unwrap_or_default();
    let code = match input {
        _ if !runs => return Reading::default(),
        _ if !command.is_empty() => command.join(" "),
        Input::Text(text) if reads => text.to_string(),
        _ => return Reading::default(),
    };
    let found = code_of(
        "ssh",
        &code,
        depth,
        &Variables::default(),
        &Origin::default(),
    );
    Reading {
        commands: told(found)
            .map(|command| Command {
                remote: true,
                ..command
            })
            .collect(),
        ..Reading::default()
    }
}

/// What `xargs` runs `words` as: with the items of its input appended, or
/// each in place of `replace`. Items come only from input the line spells.
pub(super) fn xargs(
    words: &[String],
    replace: Option<&str>,
    input: Option<&str>,
    depth: usize,
    vars: &Variables,
    origin: &Origin,
) -> Reading {
    let mut reading = Reading::default();
    if words.is_empty() {
        return reading;
    }
    // The items past those read, written as they are.
    let mut left: Vec<String> = Vec::new();
    let items: Vec<&str> = input
        .map(|text| text.split_whitespace().collect())
        .unwrap_or_default();
    let runs: Vec<Vec<String>> = match replace.filter(|replace| !replace.is_empty()) {
        Some(replace) if !items.is_empty() => {
            left.extend(items.iter().skip(RUNS).map(|item| item.to_string()));
            reading.writes.extend(left.iter().cloned());
            items
                .iter()
                .take(RUNS)
                .map(|item| {
                    words
                        .iter()
                        .map(|word| word.replace(replace, item))
                        .collect()
                })
                .collect()
        }
        _ => vec![words
            .iter()
            .cloned()
            .chain(items.iter().map(|item| item.to_string()))
            .collect()],
    };
    for run in runs {
        merge(
            &mut reading,
            resolved(&run, Input::Unknown, depth + 1, vars, origin, true),
        );
    }
    // The first command run writes them, for a caller that asks which.
    if let Some(first) = reading.commands.first_mut() {
        first.writes.extend(left);
    }
    reading
}

/// What `find` changes: the directories it searches when it deletes or
/// runs a command that changes what it finds, and the files it prints to.
pub(super) fn find(args: &[String], depth: usize, vars: &Variables, origin: &Origin) -> Reading {
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        match arg.as_str() {
            "-H" | "-L" | "-P" => at += 1,
            "-D" => at += 2,
            option if option.starts_with("-O") => at += 1,
            _ => break,
        }
    }
    let start = at.min(args.len());
    while args
        .get(at)
        .is_some_and(|arg| !arg.starts_with('-') && !matches!(arg.as_str(), "(" | "!" | ","))
    {
        at += 1;
    }
    let roots = if at > start {
        args[start..at].to_vec()
    } else {
        vec![".".to_string()]
    };
    let mut reading = Reading::default();
    let mut changes = false;
    while at < args.len() {
        match args[at].as_str() {
            "-delete" => changes = true,
            "-fprint" | "-fprint0" | "-fprintf" | "-fls" => {
                reading.writes.extend(args.get(at + 1).cloned());
                at += 1;
            }
            "-exec" | "-execdir" | "-ok" | "-okdir" => {
                let end = (at + 1..args.len())
                    .find(|end| args[*end] == ";" || (args[*end] == "+" && args[*end - 1] == "{}"))
                    .unwrap_or(args.len());
                let mut found =
                    changed(&args[at + 1..end], Input::Unknown, depth + 1, vars, origin);
                changes |= !found.writes.is_empty();
                let writes = std::mem::take(&mut found.writes);
                reading
                    .writes
                    .extend(writes.into_iter().filter(|path| !path.contains("{}")));
                // What it is given to run is each file found.
                found.scripts.retain(|script| !script.path.contains("{}"));
                merge(&mut reading, found);
                at = end;
            }
            _ => {}
        }
        at += 1;
    }
    if changes {
        reading.writes.extend(roots);
    }
    reading
}
