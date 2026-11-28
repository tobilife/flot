//! The git commands that bring in commits or patches, and can be gone
//! on with or backed out of once started: `merge`, `rebase`,
//! `cherry-pick`, `revert` and `am`.

use super::{git_operands, revisions, GitAsk};

/// Whether `options` go on with, or back out of, a merge, rebase,
/// cherry-pick, revert or `am` that already started; that changes no more
/// than starting it did, or takes it back.
fn resumes(options: &[&str]) -> bool {
    options
        .iter()
        .any(|option| matches!(*option, "--abort" | "--continue" | "--quit" | "--skip"))
}

/// `merge` of revisions, by default the upstream: what each brings since
/// it and `HEAD` parted.
pub(super) fn merge_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(
        args,
        &[
            "-m",
            "-F",
            "--file",
            "-s",
            "--strategy",
            "-X",
            "--strategy-option",
            "--into-name",
            "--cleanup",
        ],
    );
    if resumes(&options) {
        return None;
    }
    let revisions = if operands.is_empty() {
        vec!["@{upstream}"]
    } else {
        operands
    };
    Some(GitAsk::Diff(
        revisions
            .into_iter()
            .map(|revision| {
                vec![
                    vec![format!("HEAD...{revision}")],
                    self::revisions(&["HEAD", revision]),
                ]
            })
            .collect(),
    ))
}

/// `rebase`: what differs between the branch and where it lands, and what
/// both the commits it moves and that place changed, which may conflict;
/// and, when it names a branch, what switching to it changes.
pub(super) fn rebase_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(
        args,
        &[
            "--onto",
            "-s",
            "--strategy",
            "-X",
            "--strategy-option",
            "-x",
            "--exec",
        ],
    );
    if resumes(&options)
        || options.contains(&"--edit-todo")
        || options.contains(&"--show-current-patch")
    {
        return None;
    }
    if options.iter().any(|option| {
        matches!(*option, "-x" | "--root" | "-i" | "--interactive") || option.starts_with("--exec")
    }) {
        return Some(GitAsk::Unknown(
            "an interactive rebase, or one that runs commands, does what it is told as it goes",
        ));
    }
    let upstream = operands.first().copied().unwrap_or("@{upstream}");
    let branch = operands.get(1).copied().unwrap_or("HEAD");
    let onto = args
        .iter()
        .position(|arg| arg == "--onto")
        .and_then(|at| args.get(at + 1))
        .map(String::as_str)
        .or_else(|| args.iter().find_map(|arg| arg.strip_prefix("--onto=")))
        .unwrap_or(upstream);
    let mut changes = vec![
        vec![revisions(&[branch, onto])],
        vec![
            vec![format!("{upstream}...{branch}")],
            vec![format!("{branch}...{onto}")],
        ],
    ];
    if branch != "HEAD" {
        changes.push(vec![revisions(&["HEAD", branch])]);
    }
    Some(GitAsk::Diff(changes))
}

/// `cherry-pick` or, with `revert`, the reverse of commits, or of ranges
/// of them: what each changes that `HEAD` does not already hold.
pub(super) fn pick_changes(args: &[String], revert: bool) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(
        args,
        &[
            "-m",
            "--mainline",
            "-s",
            "--strategy",
            "-X",
            "--strategy-option",
            "--cleanup",
        ],
    );
    if resumes(&options) {
        return None;
    }
    if options.contains(&"--stdin") || operands.is_empty() {
        return Some(GitAsk::Unknown("it reads its commits from standard input"));
    }
    let parent = args
        .iter()
        .position(|arg| arg == "-m" || arg == "--mainline")
        .and_then(|at| args.get(at + 1))
        .map_or("1", String::as_str);
    Some(GitAsk::Diff(
        operands
            .into_iter()
            .map(|operand| match operand.split_once("..") {
                Some((from, to)) => {
                    let to = to.trim_start_matches('.');
                    vec![vec![format!(
                        "{}...{}",
                        if from.is_empty() { "HEAD" } else { from },
                        if to.is_empty() { "HEAD" } else { to }
                    )]]
                }
                None => {
                    let before = format!("{operand}^{parent}");
                    let after = if revert { before.as_str() } else { operand };
                    vec![revisions(&[&before, operand]), revisions(&["HEAD", after])]
                }
            })
            .collect(),
    ))
}

/// `am` of mailboxes: the files their patches touch.
pub(super) fn am_changes(args: &[String]) -> Option<GitAsk> {
    let (operands, options, _) = git_operands(args, &[]);
    if resumes(&options) || options.contains(&"--show-current-patch") {
        return None;
    }
    if operands.is_empty() {
        return Some(GitAsk::Unknown("it reads the patches from standard input"));
    }
    // The options `git apply` shares place the paths.
    let mut ask: Vec<String> = options
        .into_iter()
        .filter(|option| {
            (option.starts_with("-p") && option.len() > 2)
                || option.starts_with("--directory=")
                || option.starts_with("--exclude=")
                || option.starts_with("--include=")
        })
        .map(str::to_string)
        .collect();
    ask.extend(operands.into_iter().map(str::to_string));
    Some(GitAsk::Apply(ask))
}

#[cfg(test)]
mod tests;
