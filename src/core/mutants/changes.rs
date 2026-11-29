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

mod inert;
mod moved;
mod parse;

use anyhow::Result;

use inert::mark_inert;
use moved::mark_moves;
use parse::{parse, Hunk};

/// `diff`, a unified diff as `git diff` writes it, without the lines it
/// only moves, that change only comments or layout, or that are of tests.
pub fn changes(diff: &str) -> Result<String> {
    let mut patches = parse(diff)?;
    mark_moves(&mut patches);
    mark_inert(&mut patches);
    let mut out = String::new();
    for patch in &patches {
        let hunks: Vec<String> = patch.hunks.iter().filter_map(render).collect();
        if !hunks.is_empty() {
            out.extend(patch.header.iter().copied());
            out.extend(hunks);
        }
    }
    Ok(out)
}

/// The hunk as it is left, with its counts; `None` when it changes
/// nothing more.
fn render(hunk: &Hunk) -> Option<String> {
    if !hunk.left.contains(&true) {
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
    let old_start = match (hunk.old_len, old) {
        (0, 1..) => hunk.old_start + 1,
        (1.., 0) => hunk.old_start - 1,
        _ => hunk.old_start,
    };
    let header = format!(
        "@@ -{old_start},{old} +{},{new} @@{}",
        hunk.new_start, hunk.section
    );
    Some(lines.into_iter().fold(header, |text, line| text + &line))
}

#[cfg(test)]
mod tests;
