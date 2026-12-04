//! A diff without what no mutant of it could tell: the lines it only
//! moves, those that change only comments or layout, and those of tests.
//!
//! A block of lines it adds that it deletes elsewhere in the same diff,
//! the same but for whitespace, is moved. A file split in two, or renamed,
//! changes no code there, so the code needs no new test: what a mutation
//! tester should test is what the move changed, as a `mod` line, a `use`
//! path or a `pub(super)`. A block must hold enough letters and digits to
//! count, as git's `--color-moved` counts them: alone, a `}` or a blank
//! line that matches one deleted elsewhere is no move.
//!
//! The lines left out that it adds stay in the diff as context, so the new
//! side still matches the tree, and those it deletes go.
//!
//! Where a run of changed lines deletes a line that the context after it
//! holds too, git keeps the later of the two and deletes the earlier, and
//! may so part a moved block from its closing `}`, or a reflowed one from
//! its own. The run slides to keep the earlier where that leaves more
//! lines out; neither side of the diff changes.

mod inert;
mod moved;
mod parse;
mod slide;

use anyhow::Result;

use inert::mark_inert;
use moved::mark_moves;
use parse::{parse, Hunk, Patch};
use slide::slide;

/// `diff`, a unified diff as `git diff` writes it, without the lines it
/// only moves, that change only comments or layout, or that are of tests.
pub fn changes(diff: &str) -> Result<String> {
    let mut patches = parse(diff)?;
    slide(&mut patches, mark, slide::WORK);
    mark(&mut patches);
    let mut out = String::new();
    for patch in &patches {
        // A line left out that a hunk adds is on the old side too, so the
        // hunks after it start that much later there.
        let mut shift = 0;
        let hunks: Vec<String> = patch
            .hunks
            .iter()
            .filter_map(|hunk| {
                let rendered = render(hunk, shift);
                shift += grown(hunk);
                rendered
            })
            .collect();
        if !hunks.is_empty() {
            out.extend(patch.header.iter().copied());
            out.extend(hunks);
        }
    }
    Ok(out)
}

/// `changes`, a diff as [`changes`] gives it, as cargo-mutants'
/// `--in-diff` reads it. Its reader takes one directory off each path the
/// `+++` line names and then a `b` more, so a file under a directory `b`,
/// as `b/src/lib.rs` in a workspace, would never be mutated: each header's
/// prefix is doubled, the hunks left as they are.
pub fn in_diff(changes: &str) -> String {
    let mut out = String::with_capacity(changes.len() + 64);
    let mut header = false;
    for line in changes.split_inclusive('\n') {
        if line.starts_with("diff ") {
            header = true;
        } else if line.starts_with("@@ ") {
            header = false;
        }
        match (
            header,
            line.strip_prefix("--- a/"),
            line.strip_prefix("+++ b/"),
        ) {
            (true, Some(path), _) => out.extend(["--- a/a/", path]),
            (true, _, Some(path)) => out.extend(["+++ b/b/", path]),
            _ => out.push_str(line),
        }
    }
    out
}

/// A file a diff changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    /// Its new path, or its old one where the diff deletes it.
    pub path: String,
    /// Whether the diff deletes it.
    pub deleted: bool,
    /// How many lines the diff adds to it.
    pub added: usize,
}

/// The files `diff` changes, in its order.
pub fn files(diff: &str) -> Result<Vec<Changed>> {
    Ok(parse(diff)?
        .iter()
        .filter_map(|patch| {
            Some(Changed {
                path: patch.path()?.to_string(),
                deleted: patch.header.iter().any(|line| {
                    line.starts_with("deleted file mode") || line.trim_end() == "+++ /dev/null"
                }),
                added: patch
                    .hunks
                    .iter()
                    .flat_map(|hunk| &hunk.lines)
                    .filter(|line| line.starts_with('+'))
                    .count(),
            })
        })
        .collect())
}

/// Marks anew what of `patches` is left out: the lines they only move,
/// then those that change only comments or layout, or are of tests.
fn mark(patches: &mut [Patch]) {
    for hunk in patches.iter_mut().flat_map(|patch| patch.hunks.iter_mut()) {
        hunk.left.fill(false);
    }
    mark_moves(patches);
    mark_inert(patches);
}

/// How many lines longer the old side of `hunk` is as it is left: those
/// it adds that are left out, less those it deletes that are.
fn grown(hunk: &Hunk) -> isize {
    hunk.lines
        .iter()
        .zip(&hunk.left)
        .filter(|(_, &left)| left)
        .map(|(line, _)| match line.as_bytes()[0] {
            b'+' => 1,
            b'-' => -1,
            _ => 0,
        })
        .sum()
}

/// The hunk as it is left, with its counts, its old side `shift` lines
/// on; `None` when it changes nothing more.
fn render(hunk: &Hunk, shift: isize) -> Option<String> {
    if shift == 0 && !hunk.left.contains(&true) {
        return Some(
            hunk.lines
                .iter()
                .fold(hunk.header.to_string(), |text, line| text + line),
        );
    }
    let mut lines: Vec<String> = Vec::new();
    let (mut old, mut new, mut changes) = (0, 0, false);
    let mut dropped = false;
    for (line, left) in hunk.lines.iter().zip(&hunk.left) {
        match (line.as_bytes()[0], left) {
            (b'\\', _) if dropped => continue,
            (b'\\', _) => {}
            (b'-', true) => {
                dropped = true;
                continue;
            }
            (b'+', true) => {
                lines.push(format!(" {}", &line[1..]));
                (old, new) = (old + 1, new + 1);
                dropped = false;
                continue;
            }
            (b'-', false) => (old, changes) = (old + 1, true),
            (b'+', false) => (new, changes) = (new + 1, true),
            _ => (old, new) = (old + 1, new + 1),
        }
        dropped = false;
        lines.push(line.to_string());
    }
    if !changes {
        return None;
    }
    // A range of no lines starts at the line before it.
    let old_start = hunk.old_start.saturating_add_signed(shift);
    let old_start = match (hunk.old_len, old) {
        (0, 1..) => old_start + 1,
        (1.., 0) => old_start - 1,
        _ => old_start,
    };
    let header = format!(
        "@@ -{old_start},{old} +{},{new} @@{}",
        hunk.new_start, hunk.section
    );
    Some(lines.into_iter().fold(header, |text, line| text + &line))
}

#[cfg(test)]
mod tests;
