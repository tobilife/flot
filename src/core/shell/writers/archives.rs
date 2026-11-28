//! What `tar` and the compressors change: the files they extract or
//! replace, and the archives they write.

use super::super::command::{parse, strings};

/// What `tar` changes: the directory it extracts into, or the archive it
/// creates or appends to.
pub(super) fn tar(args: &[String]) -> Vec<String> {
    let mut args = args.to_vec();
    // `tar xzf a.tgz`: old-style letters without a dash.
    if let Some(first) = args.first_mut() {
        if !first.is_empty() && first.chars().all(|c| c.is_ascii_alphabetic()) {
            first.insert(0, '-');
        }
    }
    let parsed = parse(
        &args,
        "fCbFgHKLNTVXI",
        &[
            "file",
            "directory",
            "blocking-factor",
            "info-script",
            "new-volume-script",
            "listed-incremental",
            "format",
            "starting-file",
            "tape-length",
            "newer",
            "newer-mtime",
            "files-from",
            "label",
            "exclude-from",
            "use-compress-program",
            "exclude",
            "transform",
            "owner",
            "group",
            "mode",
            "mtime",
            "suffix",
            "to-command",
            "strip-components",
        ],
    );
    if parsed.has(&["x", "extract", "get"]) {
        if parsed.has(&["O", "to-stdout", "t", "list"]) {
            return Vec::new();
        }
        let dir = parsed.values(&["C", "directory"]).last().copied();
        return vec![dir.unwrap_or(".").to_string()];
    }
    if parsed.has(&[
        "c",
        "r",
        "u",
        "A",
        "create",
        "append",
        "update",
        "catenate",
        "concatenate",
        "delete",
    ]) {
        return strings(parsed.values(&["f", "file"]));
    }
    Vec::new()
}

/// What a compressor replaces: each file, and the name it decompresses to;
/// nothing but `-o` when it writes to its output, lists or tests.
pub(super) fn compressed(args: &[String]) -> Vec<String> {
    let parsed = parse(
        args,
        "SToDFCMo",
        &["suffix", "threads", "format", "check", "memlimit", "output"],
    );
    let mut written = strings(parsed.values(&["o", "output"]));
    if parsed.has(&["c", "stdout", "to-stdout", "l", "list", "t", "test"]) {
        return written;
    }
    for file in &parsed.operands {
        written.push(file.to_string());
        let stem = [
            ".gz", ".bz2", ".xz", ".lzma", ".zst", ".lz4", ".br", ".Z", ".z",
        ]
        .iter()
        .find_map(|suffix| file.strip_suffix(suffix));
        written.extend(stem.map(str::to_string));
    }
    written
}
