//! What git is asked, to learn which files a whole-tree git command would
//! change.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

mod commits;
mod worktree;

use commits::{am_changes, merge_changes, pick_changes, rebase_changes};
use worktree::{apply_changes, clean_changes, reset_changes, stash_changes, switch_changes};

/// What git is asked, to learn which files a command would change.
enum GitAsk {
    /// The changes in the working tree and index, and untracked files too.
    Status { untracked: bool },
    /// The files that may change, for each way they may: those that differ
    /// in every one of its comparisons, each of two revisions or of a
    /// revision (or, with none, the index) and the working tree. A three-way
    /// merge, for one, changes only what both sides changed.
    Diff(Vec<Vec<Vec<String>>>),
    /// The files these patches touch, with the options that place them.
    Apply(Vec<String>),
    /// What `git clean` with these options would remove.
    Clean(Vec<String>),
    /// Nothing git can answer, and why.
    Unknown(&'static str),
}

/// The operands and options of a git subcommand's `args`, past the options
/// in `valued` that take the next word as their value, and the paths after
/// `--`, if any.
fn git_operands<'a>(
    args: &'a [String],
    valued: &[&str],
) -> (Vec<&'a str>, Vec<&'a str>, Option<Vec<&'a str>>) {
    let mut operands = Vec::new();
    let mut options = Vec::new();
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        if arg == "--" {
            let paths = words.map(String::as_str).collect();
            return (operands, options, Some(paths));
        }
        if arg.starts_with('-') && arg.len() > 1 {
            options.push(arg.as_str());
            if valued.contains(&arg.as_str()) {
                words.next();
            }
        } else {
            operands.push(arg.as_str());
        }
    }
    (operands, options, None)
}

/// One comparison `git diff` makes.
fn revisions(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// What a whole-tree git command would change: `git` run in `dir` with
/// `args`, the words after `git`. `stash`, `reset --hard`, `checkout` or
/// `switch` to a revision, `checkout -f` or `-p`, `apply`, `am`, `merge`,
/// `rebase`, `cherry-pick`, `revert` and `clean` change files the command
/// line does not name, so git is asked which. `None` for any other git
/// command, whose files the line names itself; an error when git cannot
/// say, as for `pull`, which fetches first: a change the guard cannot rule
/// out.
pub(super) fn git_would_change(dir: &Path, args: &[String]) -> Option<Result<Vec<PathBuf>>> {
    // The options that choose the repository and its working tree are
    // passed on; `-c` and the like are not, so a command line cannot
    // configure the git the guard runs.
    let mut place: Vec<String> = Vec::new();
    let mut left = args;
    while let Some((arg, after)) = left.split_first() {
        match arg.as_str() {
            "-C" | "--git-dir" | "--work-tree" => {
                place.push(arg.clone());
                place.extend(after.first().cloned());
                left = after.get(1..).unwrap_or_default();
            }
            "-c" | "--namespace" | "--config-env" | "--super-prefix" => {
                left = after.get(1..).unwrap_or_default()
            }
            _ if arg.starts_with("--git-dir=") || arg.starts_with("--work-tree=") => {
                place.push(arg.clone());
                left = after;
            }
            _ if arg.starts_with('-') => left = after,
            _ => break,
        }
    }
    let (command, rest) = left.split_first()?;
    let ask = match command.as_str() {
        "stash" => stash_changes(rest)?,
        "reset" => reset_changes(rest)?,
        "checkout" | "switch" => switch_changes(rest)?,
        "apply" => apply_changes(rest),
        "merge" => merge_changes(rest)?,
        "rebase" => rebase_changes(rest)?,
        "cherry-pick" => pick_changes(rest, false)?,
        "revert" => pick_changes(rest, true)?,
        "am" => am_changes(rest)?,
        "clean" => clean_changes(rest)?,
        "pull" => GitAsk::Unknown(
            "`git pull` fetches first; run `git fetch`, then `git merge` or `git rebase`, which can be judged",
        ),
        _ => return None,
    };
    Some(ask_git(dir, &place, &ask))
}

fn ask_git(dir: &Path, place: &[String], ask: &GitAsk) -> Result<Vec<PathBuf>> {
    if let GitAsk::Unknown(why) = ask {
        bail!("{why}");
    }
    let git = |args: &[&str]| -> Result<Vec<u8>> {
        let output = std::process::Command::new("git")
            .args(["-c", "core.fsmonitor=false", "-C"])
            .arg(dir)
            .args(place)
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(std::process::Stdio::null())
            .output()
            .context("cannot run git")?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            bail!(
                "{}",
                said.lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("git failed")
                    .trim()
            );
        }
        Ok(output.stdout)
    };
    // `git apply` also patches outside a repository, from where it runs.
    let top = match (git(&["rev-parse", "--show-toplevel"]), ask) {
        (Ok(top), _) => PathBuf::from(String::from_utf8_lossy(&top).trim()),
        (Err(_), GitAsk::Apply(_)) => dir.to_path_buf(),
        (Err(error), _) => return Err(error),
    };
    let names = match ask {
        GitAsk::Status { untracked } => status_paths(&git(&[
            "status",
            "--porcelain",
            "-z",
            if *untracked {
                "--untracked-files=all"
            } else {
                "--untracked-files=no"
            },
        ])?),
        GitAsk::Diff(changes) => {
            let mut names: Vec<String> = Vec::new();
            for comparisons in changes {
                let mut common: Option<Vec<String>> = None;
                for revisions in comparisons {
                    let mut args = vec!["diff", "--name-only", "--no-renames", "-z"];
                    args.extend(revisions.iter().map(String::as_str));
                    args.push("--");
                    let differ: Vec<String> = git(&args)?
                        .split(|byte| *byte == 0)
                        .filter(|name| !name.is_empty())
                        .map(|name| String::from_utf8_lossy(name).into_owned())
                        .collect();
                    common = Some(match common {
                        None => differ,
                        Some(known) => known
                            .into_iter()
                            .filter(|name| differ.contains(name))
                            .collect(),
                    });
                }
                names.extend(common.unwrap_or_default());
            }
            names
        }
        // Named from where git runs, not from the top.
        GitAsk::Clean(options) => {
            let mut args = vec!["-c", "core.quotePath=false", "clean"];
            args.extend(options.iter().map(String::as_str));
            let mut cwd = dir.to_path_buf();
            for pair in place.windows(2) {
                if pair[0] == "-C" {
                    cwd = cwd.join(&pair[1]);
                }
            }
            let mut removed = Vec::new();
            for line in String::from_utf8_lossy(&git(&args)?).lines() {
                let Some(name) = line.strip_prefix("Would remove ") else {
                    continue;
                };
                if name.starts_with('"') {
                    bail!("git quotes the name {name}");
                }
                removed.push(cwd.join(name));
            }
            return Ok(removed);
        }
        GitAsk::Apply(patches) => {
            let mut args = vec!["apply", "--numstat", "-z"];
            args.extend(patches.iter().map(String::as_str));
            numstat_paths(&git(&args)?)
        }
        GitAsk::Unknown(_) => Vec::new(),
    };
    Ok(names.into_iter().map(|name| top.join(name)).collect())
}

/// The paths in `git status --porcelain -z`: each entry's, and a rename's
/// source as well.
fn status_paths(out: &[u8]) -> Vec<String> {
    let mut paths = Vec::new();
    let mut records = out
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        paths.push(String::from_utf8_lossy(&record[3..]).into_owned());
        if matches!(record[0], b'R' | b'C') {
            paths.extend(
                records
                    .next()
                    .map(|from| String::from_utf8_lossy(from).into_owned()),
            );
        }
    }
    paths
}

/// The paths in `git apply --numstat -z`: `added TAB deleted TAB path`, or
/// for a rename an empty path followed by both names.
fn numstat_paths(out: &[u8]) -> Vec<String> {
    let mut paths = Vec::new();
    let mut fields = out.split(|byte| *byte == 0);
    while let Some(field) = fields.next() {
        if field.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(field);
        match text.splitn(3, '\t').nth(2) {
            Some(path) if !path.is_empty() => paths.push(path.to_string()),
            _ => {
                for _ in 0..2 {
                    paths.extend(
                        fields
                            .next()
                            .map(|name| String::from_utf8_lossy(name).into_owned()),
                    );
                }
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests;
