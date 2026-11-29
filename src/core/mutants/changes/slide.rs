//! Another alignment of a run of changed lines, for the same change: where
//! the lines a run deletes from one on read as the context lines after it,
//! the run may keep those and delete the context ones in their place,
//! after the rest it deletes.

use std::ops::Range;

use super::parse::{Hunk, Patch};

/// A run of changed lines a slide may rewrite: its patch and hunk, its
/// first line, how many lines it deletes and then adds, and how many of
/// the context lines after it a slide may take.
struct Run {
    patch: usize,
    hunk: usize,
    start: usize,
    deleted: usize,
    added: usize,
    after: usize,
}

/// The most lines the slides of one diff mark anew, all tried together:
/// about a second, where each split tried marks the whole diff. Past it,
/// the runs left stay as git aligned them.
pub(super) const WORK: usize = 2_000_000;

/// Slides each run of `patches` with a line not left out to the split of
/// it that leaves the most lines out, where that leaves out more than the
/// run as git aligned it: `mark` marks anew what is left out, and the
/// splits tried mark no more than `work` lines in all.
pub(super) fn slide<'a>(patches: &mut [Patch<'a>], mark: fn(&mut [Patch<'a>]), work: usize) {
    mark(patches);
    let mut most = left_out(patches);
    let lines: usize = patches
        .iter()
        .flat_map(|patch| &patch.hunks)
        .map(|hunk| hunk.lines.len())
        .sum();
    let mut trials = 0..work / lines.max(1);
    // A slide moves only the lines of its run and the context after it,
    // which no other run holds, so each run is tried as git aligned it.
    for run in runs(patches) {
        let span = run.start..run.start + run.deleted + run.added + run.after;
        let was = patches[run.patch].hunks[run.hunk].lines[span].to_vec();
        let (old, rest) = was.split_at(run.deleted);
        let mut kept = None;
        for (split, shared) in splits(old, &rest[run.added..]) {
            if trials.next().is_none() {
                break;
            }
            let slid = rewrite(&was, &run, split, shared);
            put(patches, &run, &slid);
            mark(patches);
            let count = left_out(patches);
            if count > most {
                (most, kept) = (count, Some(slid));
            }
        }
        put(patches, &run, kept.as_deref().unwrap_or(&was));
    }
}

/// How many lines of `patches` are left out.
fn left_out(patches: &[Patch]) -> usize {
    patches
        .iter()
        .flat_map(|patch| &patch.hunks)
        .map(|hunk| hunk.left.iter().filter(|&&left| left).count())
        .sum()
}

/// The runs of `patches` a slide may rewrite: those that change a line not
/// left out, delete all they delete before they add, and hold no mark of
/// no newline.
fn runs(patches: &[Patch]) -> Vec<Run> {
    let mut found = Vec::new();
    for (p, patch) in patches.iter().enumerate() {
        for (h, hunk) in patch.hunks.iter().enumerate() {
            let open = spans(hunk)
                .into_iter()
                .filter(|span| hunk.left[span.clone()].contains(&false));
            for span in open {
                let lines = &hunk.lines[span.clone()];
                let deleted = lines
                    .iter()
                    .take_while(|line| line.starts_with('-'))
                    .count();
                if lines[deleted..].iter().all(|line| line.starts_with('+')) {
                    found.push(Run {
                        patch: p,
                        hunk: h,
                        start: span.start,
                        deleted,
                        added: lines.len() - deleted,
                        after: context_after(hunk, span.end),
                    });
                }
            }
        }
    }
    found
}

/// The runs of changed lines of `hunk`, a mark of no newline going with
/// its line.
fn spans(hunk: &Hunk) -> Vec<Range<usize>> {
    let mut spans: Vec<Range<usize>> = Vec::new();
    for (at, line) in hunk.lines.iter().enumerate() {
        if line.starts_with(' ') {
            continue;
        }
        match spans.last_mut() {
            Some(span) if span.end == at => span.end += 1,
            _ => spans.push(at..at + 1),
        }
    }
    spans
}

/// How many context lines `lines` start with.
fn context(lines: &[&str]) -> usize {
    lines
        .iter()
        .take_while(|line| line.starts_with(' '))
        .count()
}

/// How many of the context lines after line `end` of `hunk` a slide may
/// take: all but the last, which keeps what it deletes from what follows,
/// as a hunk that ends on a change applies only at the end of a file and a
/// mark of no newline goes with the line before it; but all where they end
/// the hunk and fewer of them end it than start it, which git writes only
/// at the end of a file.
fn context_after(hunk: &Hunk, end: usize) -> usize {
    let after = context(&hunk.lines[end..]);
    if end + after == hunk.lines.len() && after < context(&hunk.lines) {
        after
    } else {
        after.saturating_sub(1)
    }
}

/// Each split of the lines a run deletes, `old`, by the context lines
/// `after` it: a line it deletes that reads as the first of those, and how
/// many from there on read as those, in order.
fn splits(old: &[&str], after: &[&str]) -> Vec<(usize, usize)> {
    let Some(first) = after.first() else {
        return Vec::new();
    };
    (0..old.len())
        .filter(|&split| old[split][1..] == first[1..])
        .map(|split| {
            let shared = old[split..]
                .iter()
                .zip(after)
                .take_while(|(deleted, kept)| deleted[1..] == kept[1..])
                .count();
            (split, shared)
        })
        .collect()
}

/// `lines`, those of `run` and of the context after it, slid at `split`:
/// the `shared` lines it deletes from there kept for the context lines
/// after it, which it deletes instead after the rest it deletes.
fn rewrite<'a>(lines: &[&'a str], run: &Run, split: usize, shared: usize) -> Vec<&'a str> {
    let (old, rest) = lines.split_at(run.deleted);
    let (new, after) = rest.split_at(run.added);
    let (kept, rest) = after.split_at(shared);
    // With D the lines the run deletes, A those it adds and C the context
    // after it, the lines read D A C, and slid at i by k they read D[..i]
    // A C[..k] D[i + k..] D[i..i + k] C[k..]. Their old side, all but A,
    // reads D[..i] C[..k] D[i + k..] D[i..i + k] C[k..], which is D C as
    // C[..k] reads as D[i..i + k]; their new side, all but D, reads A C.
    // So each side of the hunk reads as it did, in as many lines as its
    // header counts, and the diff turns the same old files into the same
    // new ones. As C holds the hunk's last line only at the end of a file,
    // where a hunk may end on a change, the hunk applies where it did.
    [
        &old[..split],
        new,
        kept,
        &old[split + shared..],
        &old[split..split + shared],
        rest,
    ]
    .concat()
}

/// Puts `lines` in the place of `run` and of the context lines after it.
fn put<'a>(patches: &mut [Patch<'a>], run: &Run, lines: &[&'a str]) {
    let hunk = &mut patches[run.patch].hunks[run.hunk];
    hunk.lines[run.start..][..lines.len()].copy_from_slice(lines);
}
