//! The git commands that change the working tree in place: `stash`,
//! `reset`, `checkout` or `switch`, `clean` and `apply`.

use super::{git_operands, revisions, GitAsk};

pub(super) fn stash_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(args, &["-m", "--message"]);
    let untracked = options
        .iter()
        .any(|option| matches!(*option, "-u" | "--include-untracked" | "-a" | "--all"));
    match operands.first().copied() {
        None | Some("push" | "save") => Some(GitAsk::Status { untracked }),
        Some("pop" | "apply") => {
            let entry = operands.get(1).copied().unwrap_or("stash@{0}");
            Some(GitAsk::Diff(vec![vec![
                revisions(&[&format!("{entry}^1"), entry]),
                revisions(&["HEAD", entry]),
            ]]))
        }
        Some("branch") => Some(GitAsk::Unknown(
            "`git stash branch` checks out another revision",
        )),
        // list, show, drop, clear, create, store: the working tree stays.
        _ => None,
    }
}

pub(super) fn reset_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(args, &[]);
    if !options
        .iter()
        .any(|option| matches!(*option, "--hard" | "--keep" | "--merge"))
    {
        return None;
    }
    let revision = operands.first().copied().unwrap_or("HEAD");
    Some(GitAsk::Diff(vec![vec![revisions(&[revision])]]))
}

/// `checkout` or `switch` to a revision. With paths, the command line names
/// what it writes.
pub(super) fn switch_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, paths) =
        git_operands(args, &["-b", "-B", "-c", "-C", "--orphan", "--conflict"]);
    if options
        .iter()
        .any(|option| option.starts_with("--pathspec-from-file"))
    {
        return Some(GitAsk::Unknown("it reads its paths from a file"));
    }
    if paths.is_some() || operands.len() > 1 {
        return None;
    }
    let revision = operands.first().copied().map(|revision| match revision {
        "-" => "@{-1}",
        revision => revision,
    });
    // `-p` takes back what the working tree changed from the index, or
    // from the revision.
    if options
        .iter()
        .any(|option| matches!(*option, "-p" | "--patch"))
    {
        return Some(GitAsk::Diff(vec![vec![revisions(
            &revision.into_iter().collect::<Vec<_>>(),
        )]]));
    }
    // Local changes stay across a switch unless it is forced.
    let force = options
        .iter()
        .any(|option| matches!(*option, "-f" | "--force" | "--discard-changes"));
    let revision = match revision {
        Some(revision) => revision,
        None if force => "HEAD",
        None => return None,
    };
    Some(GitAsk::Diff(vec![vec![if force {
        revisions(&[revision])
    } else {
        revisions(&["HEAD", revision])
    }]]))
}

/// `clean`, unless it only says what it would remove.
pub(super) fn clean_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, paths) = git_operands(args, &["-e", "--exclude"]);
    if options
        .iter()
        .any(|option| matches!(*option, "-n" | "--dry-run"))
    {
        return None;
    }
    // The options that choose what is removed stay; those that force or
    // ask go, and `--dry-run` takes their place.
    let mut ask = vec!["--dry-run".to_string()];
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        at += 1;
        match arg.as_str() {
            "--" => break,
            "-e" | "--exclude" => {
                ask.push(arg.clone());
                ask.extend(args.get(at).cloned());
                at += 1;
            }
            "-d" | "-x" | "-X" => ask.push(arg.clone()),
            _ if arg.starts_with("--exclude=") || arg.starts_with("-e") && arg.len() > 2 => {
                ask.push(arg.clone())
            }
            // Bundled short options, such as `-fdx`.
            _ if arg.starts_with('-') && !arg.starts_with("--") => {
                for flag in arg[1..]
                    .chars()
                    .filter(|flag| matches!(flag, 'd' | 'x' | 'X'))
                {
                    ask.push(format!("-{flag}"));
                }
            }
            _ => {}
        }
    }
    ask.push("--".to_string());
    ask.extend(
        operands
            .into_iter()
            .chain(paths.unwrap_or_default())
            .map(str::to_string),
    );
    Some(GitAsk::Clean(ask))
}

pub(super) fn apply_changes(args: &[String]) -> GitAsk {
    let (operands, options, paths) = git_operands(args, &[]);
    let patches: Vec<&str> = operands
        .into_iter()
        .chain(paths.unwrap_or_default())
        .collect();
    if patches.is_empty() || patches.contains(&"-") {
        return GitAsk::Unknown("it reads the patch from standard input");
    }
    // The options that place the paths stay; those that print or apply
    // instead go.
    let mut ask: Vec<String> = options
        .into_iter()
        .filter(|option| {
            !matches!(
                *option,
                "--stat"
                    | "--numstat"
                    | "--summary"
                    | "--check"
                    | "--apply"
                    | "-v"
                    | "--verbose"
                    | "--index"
                    | "--cached"
                    | "-3"
                    | "--3way"
                    | "--reject"
            )
        })
        .map(str::to_string)
        .collect();
    ask.extend(patches.into_iter().map(str::to_string));
    GitAsk::Apply(ask)
}
