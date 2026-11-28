//! The scripts a call runs: read from the disk, and from what the call
//! writes into them, and handed on to be judged as the call is.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::core::shell;

use super::super::expand::expand;
use super::super::rules::Guard;
use super::super::Guarded;
use super::words::located_dir;
use super::{noted, Pending, Refused, Shell};

/// How many scripts the guard reads for one call; a call that runs more
/// cannot be judged.
const SCRIPT_LIMIT: usize = 64;

/// The largest script the guard reads, in bytes.
const SCRIPT_BYTES: u64 = 1 << 20;

/// Read each of `scripts` once, and queue what it runs to be judged as the call is.
#[allow(clippy::too_many_arguments)]
pub(super) fn read_scripts(
    guard: &mut Guard,
    nearest: bool,
    dir: &Path,
    language: Shell,
    zero: &Option<String>,
    scripts: Vec<shell::Script>,
    scripts_read: &mut HashSet<(PathBuf, PathBuf, String)>,
    written: &mut Vec<(PathBuf, String)>,
    targets: &mut Vec<(PathBuf, Option<String>)>,
    refused: &mut Vec<Refused>,
    secrets: &mut Vec<Guarded>,
    pending: &mut VecDeque<Pending>,
) {
    for script in scripts {
        let Some(path) = expand(dir, &script.path, language).into_iter().next() else {
            continue;
        };
        let runs_in = located_dir(dir, &script.dir, language);
        let shape = shell::shown(&script.path);
        if !scripts_read.insert((
            path.clone(),
            runs_in.clone(),
            format!("{:?}", script.runner),
        )) {
            continue;
        }
        if scripts_read.len() > SCRIPT_LIMIT {
            refused.push(Refused::unread(
                shape,
                format!("the call runs more than {SCRIPT_LIMIT} scripts, so flot cannot read all it runs"),
            ));
            break;
        }
        // What the call writes into it before running it is read as
        // well as what is on the disk.
        if let Some(text) = &script.text {
            written.push((path.clone(), text.clone()));
        }
        let mut texts: Vec<String> = written
            .iter()
            .filter(|(known, _)| *known == path)
            .map(|(_, text)| text.clone())
            .collect();
        match script_text(&path) {
            Ok(Some(text)) => texts.push(text),
            Ok(None) => {}
            Err(error) => {
                refused.push(Refused::unread(
                    shape,
                    format!("{error:#}, so flot cannot read what it runs"),
                ));
                continue;
            }
        }
        if texts.is_empty() {
            continue;
        }
        if nearest {
            guard.consult(&runs_in);
        }
        let depth = script.depth + 1;
        // In a script a shell runs, `$0` is its name as the command
        // gave it; one `.` or `source` reads keeps the caller's, from
        // where the caller started.
        let named = Some(script.named.clone());
        let zero = if script.sourced {
            zero.as_ref()
                .map(|zero| dir.join(zero).to_string_lossy().into_owned())
        } else {
            named.clone()
        };
        for text in texts {
            let (text, language, zero, source) = match &script.runner {
                shell::Runner::Shell => (text, Shell::Posix, zero.clone(), named.clone()),
                shell::Runner::PowerShell => (text, Shell::PowerShell, None, None),
                shell::Runner::Interpreter(program) => {
                    // A script the flow guards is the user's check, as
                    // the proof runs it: the agent cannot have changed
                    // it.
                    if guard.judge(&path).is_some() {
                        continue;
                    }
                    let via = format!(
                        "the {program} script {shape} names it, and flot cannot tell whether that script writes it"
                    );
                    for named in guard.named_in(&text, &runs_in) {
                        match guard.secret(&named) {
                            Some(secret) => noted(secrets, Some(secret)),
                            None => targets.push((named, Some(via.clone()))),
                        }
                    }
                    continue;
                }
                // A program's `#!` line names what runs it, which reads
                // the script again; a text file without one is run by
                // the shell.
                shell::Runner::Program => match shebang(&text) {
                    Some(line) => {
                        let named = path.strip_prefix(&runs_in).unwrap_or(&path);
                        (
                            format!("{line} {}", quoted(named)),
                            Shell::Posix,
                            None,
                            None,
                        )
                    }
                    None if path
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("ps1")) =>
                    {
                        (text, Shell::PowerShell, None, None)
                    }
                    None => (text, Shell::Posix, named.clone(), named.clone()),
                },
            };
            pending.push_back(Pending {
                dir: runs_in.clone(),
                text,
                language,
                depth,
                zero,
                source,
            });
        }
    }
}

/// The text of the script at `path`, up to [`SCRIPT_BYTES`]: `None` when it
/// is no file, or no text (a NUL in its first 8 KiB, or not UTF-8), as a
/// compiled program is; an error when it is larger or cannot be read.
fn script_text(path: &Path) -> Result<Option<String>> {
    use std::io::Read;
    if !path.is_file() {
        return Ok(None);
    }
    let mut file =
        std::fs::File::open(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut bytes = Vec::new();
    (&mut file)
        .take(8192)
        .read_to_end(&mut bytes)
        .with_context(|| format!("cannot read {}", path.display()))?;
    if bytes.contains(&0) {
        return Ok(None);
    }
    // Past what was read, at most the limit again: enough to tell a script
    // larger than it.
    file.take(SCRIPT_BYTES)
        .read_to_end(&mut bytes)
        .with_context(|| format!("cannot read {}", path.display()))?;
    if bytes.len() as u64 > SCRIPT_BYTES {
        anyhow::bail!("{} is larger than 1 MiB", path.display());
    }
    if bytes.contains(&0) {
        return Ok(None);
    }
    Ok(String::from_utf8(bytes).ok())
}

/// What a script's `#!` line runs it with, as `/usr/bin/env python3`.
fn shebang(text: &str) -> Option<&str> {
    let line = text.strip_prefix("#!")?.lines().next()?.trim();
    (!line.is_empty()).then_some(line)
}

/// `path` as one word of a POSIX command line.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}
