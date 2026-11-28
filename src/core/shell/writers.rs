//! The paths a program changes through its arguments.

mod archives;
mod downloads;
mod git;

use super::command::{parse, strings};
use super::paths::{base, joined, located};
use super::tables::COMPRESSORS;

use archives::{compressed, tar};
use downloads::{curl, wget};
use git::git;

/// The paths a program changes through its arguments.
pub(super) fn written(name: &str, args: &[String]) -> Vec<String> {
    let options_end = args.iter().position(|arg| arg == "--");
    let operands: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|(index, arg)| options_end.is_some_and(|end| *index > end) || !arg.starts_with('-'))
        .filter(|(index, _)| options_end != Some(*index))
        .map(|(_, arg)| arg.clone())
        .collect();
    // `-i`, `-i.bak`, `--in-place`, yq's `--inplace`, and perl's `-pi -e`.
    let in_place = args.iter().any(|arg| {
        arg.starts_with("-i")
            || arg.starts_with("--in-place")
            || arg == "--inplace"
            || (!arg.starts_with("--") && arg.starts_with('-') && arg.contains('i'))
    });
    match name {
        "rm" | "unlink" | "shred" | "truncate" | "touch" | "chmod" | "tee" | "rmdir" => operands,
        "cp" | "mv" | "ln" | "install" => copied(name, args),
        "sed" | "perl" | "ruby" | "yq" if in_place => operands,
        // gawk's `-i inplace`.
        "awk" | "gawk"
            if args.iter().enumerate().any(|(at, arg)| {
                let library = match arg.as_str() {
                    "-i" | "--include" => args.get(at + 1).map(String::as_str),
                    _ => arg
                        .strip_prefix("--include=")
                        .or_else(|| arg.strip_prefix("-i")),
                };
                library.is_some_and(|library| library.starts_with("inplace"))
            }) =>
        {
            operands
        }
        "dd" => args
            .iter()
            .filter_map(|arg| arg.strip_prefix("of="))
            .map(str::to_string)
            .collect(),
        "git" => git(args),
        "curl" => curl(args),
        "wget" => wget(args),
        "patch" => patch(args),
        // Its last operand is written, and pruned with `--delete`.
        "rsync" => {
            let parsed = parse(
                args,
                "efBTM@",
                &[
                    "exclude",
                    "include",
                    "filter",
                    "files-from",
                    "exclude-from",
                    "include-from",
                    "rsh",
                    "temp-dir",
                    "partial-dir",
                    "backup-dir",
                    "suffix",
                    "chmod",
                    "chown",
                    "log-file",
                    "password-file",
                    "link-dest",
                    "copy-dest",
                    "compare-dest",
                    "max-size",
                    "min-size",
                    "bwlimit",
                    "timeout",
                    "port",
                    "out-format",
                    "rsync-path",
                ],
            );
            if parsed.has(&["n", "dry-run", "list-only"]) || parsed.operands.len() < 2 {
                return Vec::new();
            }
            strings(parsed.operands[parsed.operands.len() - 1..].to_vec())
        }
        "tar" => tar(args),
        // It extracts into `-d DIR` or here.
        "unzip" => {
            let parsed = parse(args, "dPx", &[]);
            if parsed.has(&["l", "t", "v", "p", "c", "z", "Z"]) {
                return Vec::new();
            }
            vec![parsed
                .values(&["d"])
                .last()
                .copied()
                .unwrap_or(".")
                .to_string()]
        }
        "sort" => strings(
            parse(
                args,
                "okStT",
                &[
                    "output",
                    "key",
                    "buffer-size",
                    "field-separator",
                    "temporary-directory",
                    "files0-from",
                    "compress-program",
                    "parallel",
                    "batch-size",
                    "random-source",
                ],
            )
            .values(&["o", "output"]),
        ),
        name if COMPRESSORS.contains(&name) => compressed(args),
        _ => Vec::new(),
    }
}

/// What `cp`, `mv`, `ln` or `install` writes: the target when it may be the
/// file written, each source's name in it when it may be a directory, and
/// what `mv` takes away. A trailing `/`, `.`, `-t DIR` or several sources
/// make the target a directory.
fn copied(name: &str, args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        if name == "install" { "tSmog" } else { "tS" },
        &[
            "target-directory",
            "suffix",
            "mode",
            "owner",
            "group",
            "strip-program",
        ],
    );
    if name == "install" && parsed.has(&["d", "directory"]) {
        return strings(parsed.operands);
    }
    let (target, sources, directory) = match parsed.values(&["t", "target-directory"]).last() {
        Some(dir) => (*dir, &parsed.operands[..], true),
        None => {
            let Some((target, sources)) = parsed.operands.split_last() else {
                return Vec::new();
            };
            if sources.is_empty() {
                // `ln -s x` links `x` here; a glob or brace may stand for
                // the sources and the target.
                let mut written = Vec::new();
                if name == "ln" {
                    written.push(base(target).to_string());
                }
                if name == "mv" || target.contains(['*', '?', '[', '{']) {
                    written.push(target.to_string());
                }
                return written;
            }
            let directory =
                target.ends_with('/') || matches!(*target, "." | "..") || sources.len() > 1;
            (*target, sources, directory)
        }
    };
    let mut written = if name == "mv" {
        strings(sources.to_vec())
    } else {
        Vec::new()
    };
    if parsed.has(&["T", "no-target-directory"]) {
        written.push(target.to_string());
        return written;
    }
    if !directory {
        written.push(target.to_string());
    }
    written.extend(sources.iter().map(|source| joined(target, base(source))));
    written
}

/// What `patch` changes: the file it is given, its `-o` and `-r` files,
/// or, when the patch names the files, the whole tree under `-d`.
fn patch(args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        "BdDFgioprVYz",
        &[
            "directory",
            "input",
            "output",
            "reject-file",
            "strip",
            "fuzz",
            "prefix",
            "suffix",
            "basename-prefix",
            "ifdef",
            "get",
            "version-control",
            "quoting-style",
            "reject-format",
        ],
    );
    if parsed.has(&["dry-run"]) {
        return Vec::new();
    }
    let dir = parsed
        .values(&["d", "directory"])
        .last()
        .copied()
        .unwrap_or_default();
    let mut written: Vec<String> = parsed
        .values(&["o", "output", "r", "reject-file"])
        .into_iter()
        .map(|path| located(Some(dir), path))
        .collect();
    if parsed.has(&["o", "output"]) {
        return written;
    }
    written.push(match parsed.operands.first() {
        Some(file) => located(Some(dir), file),
        None if dir.is_empty() => ".".to_string(),
        None => dir.to_string(),
    });
    written
}
