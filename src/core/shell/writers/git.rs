//! What a `git` command changes: its paths, the whole tree, or its
//! configuration file.

use super::super::command::{parse, strings, Parsed};
use super::super::paths::located;

/// What a `git` command changes, under its `-C`: its paths, `.` for the
/// whole tree when it rewrites the working tree, or its configuration file.
pub(super) fn git(args: &[String]) -> Vec<String> {
    let mut dir = String::new();
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        match arg.as_str() {
            "-C" => {
                if let Some(next) = args.get(at + 1) {
                    dir = located(Some(&dir), next);
                }
                at += 2;
            }
            "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--super-prefix"
            | "--config-env" | "--attr-source" => at += 2,
            option if option.starts_with('-') => at += 1,
            _ => break,
        }
    }
    let Some((sub, rest)) = args.get(at..).and_then(<[String]>::split_first) else {
        return Vec::new();
    };
    let whole = || vec![".".to_string()];
    let paths_or_whole = |parsed: Parsed| {
        if parsed.operands.is_empty() {
            whole()
        } else {
            strings(parsed.operands)
        }
    };
    let written = match sub.as_str() {
        "checkout" => {
            let parsed = parse(rest, "bB", &["orphan", "conflict", "pathspec-from-file"]);
            match parsed.dashes {
                Some(start) => strings(parsed.operands[start..].to_vec()),
                None if parsed.has(&["pathspec-from-file"]) => whole(),
                // A revision and paths, or paths alone.
                None if parsed.operands.len() > 1 => strings(parsed.operands),
                // A revision: the tree changes to it.
                None if !parsed.operands.is_empty()
                    || parsed.has(&["f", "force", "m", "merge", "p", "patch"]) =>
                {
                    whole()
                }
                None => Vec::new(),
            }
        }
        "restore" => paths_or_whole(parse(rest, "s", &["source", "pathspec-from-file"])),
        "switch" => {
            let parsed = parse(
                rest,
                "cC",
                &["create", "force-create", "orphan", "conflict"],
            );
            if parsed.operands.is_empty() && parsed.has(&["c", "C", "create", "force-create"]) {
                Vec::new()
            } else {
                whole()
            }
        }
        "stash" => match rest.first().map(String::as_str) {
            Some("list" | "show" | "drop" | "clear" | "create" | "store") => Vec::new(),
            Some("push") => {
                paths_or_whole(parse(&rest[1..], "m", &["message", "pathspec-from-file"]))
            }
            Some(option) if option.starts_with('-') => {
                paths_or_whole(parse(rest, "m", &["message", "pathspec-from-file"]))
            }
            _ => whole(),
        },
        "reset"
            if rest
                .iter()
                .any(|arg| matches!(arg.as_str(), "--hard" | "--merge" | "--keep")) =>
        {
            whole()
        }
        "apply" => {
            let parsed = parse(rest, "pC", &["directory", "exclude", "include"]);
            let only_reads =
                parsed.has(&["check", "stat", "numstat", "summary"]) && !parsed.has(&["apply"]);
            if only_reads || parsed.has(&["cached"]) {
                Vec::new()
            } else {
                whole()
            }
        }
        // Commits brought into the tree, which may change any file; only
        // stopping or resuming one already judged does not.
        "merge" | "pull" | "rebase" | "cherry-pick" | "revert" | "am" => {
            if rest.iter().any(|arg| {
                matches!(
                    arg.as_str(),
                    "--abort" | "--continue" | "--quit" | "--skip" | "--show-current-patch"
                )
            }) {
                Vec::new()
            } else {
                whole()
            }
        }
        "rm" | "mv" => strings(parse(rest, "", &["pathspec-from-file"]).operands),
        "clean" => {
            let parsed = parse(rest, "e", &["exclude"]);
            if parsed.has(&["n", "dry-run"]) {
                Vec::new()
            } else {
                paths_or_whole(parsed)
            }
        }
        "config" => config(rest),
        _ => Vec::new(),
    };
    written
        .into_iter()
        .map(|path| located(Some(&dir), &path))
        .collect()
}

/// The file `git config` writes, when it sets or removes something.
fn config(args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        "f",
        &["file", "blob", "type", "default", "comment", "value"],
    );
    let first = parsed.operands.first().copied();
    let reads = parsed.has(&[
        "get",
        "get-all",
        "get-regexp",
        "get-urlmatch",
        "get-color",
        "get-colorbool",
        "list",
        "l",
        "blob",
    ]) || matches!(first, Some("get" | "list"));
    let writes = parsed.has(&[
        "unset",
        "unset-all",
        "add",
        "replace-all",
        "rename-section",
        "remove-section",
        "edit",
        "e",
    ]) || matches!(
        first,
        Some("set" | "unset" | "rename-section" | "remove-section" | "edit")
    ) || parsed.operands.len() > 1;
    if reads || !writes {
        return Vec::new();
    }
    let file = match parsed.values(&["f", "file"]).last() {
        Some(file) => file,
        None if parsed.has(&["global"]) => "~/.gitconfig",
        None if parsed.has(&["system"]) => "/etc/gitconfig",
        None if parsed.has(&["worktree"]) => ".git/config.worktree",
        None => ".git/config",
    };
    vec![file.to_string()]
}
