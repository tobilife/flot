//! Which added lines a diff deletes elsewhere, in blocks.

use std::collections::HashMap;

use super::parse::Patch;

/// The fewest letters and digits in a block of moved lines, git's own.
const MOVED_ALNUM: usize = 20;

/// A line's text as moves compare it: its words, whatever the space
/// between them.
fn key(line: &str) -> String {
    line[1..].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where a line is: its patch, hunk and line.
type At = (usize, usize, usize);

/// Runs of the lines of `sign` that follow each other in a hunk.
fn runs(patches: &[Patch], sign: u8) -> Vec<Vec<At>> {
    let mut runs = Vec::new();
    for (p, patch) in patches.iter().enumerate() {
        for (h, hunk) in patch.hunks.iter().enumerate() {
            let mut run: Vec<At> = Vec::new();
            for (l, line) in hunk.lines.iter().enumerate() {
                // A mark of no newline ends a run: it follows the last line
                // of a side.
                match line.as_bytes().first() {
                    Some(first) if *first == sign => run.push((p, h, l)),
                    _ => runs.extend(Some(std::mem::take(&mut run)).filter(|run| !run.is_empty())),
                }
            }
            runs.extend(Some(run).filter(|run| !run.is_empty()));
        }
    }
    runs
}

/// A deleted line: its run, where it is, and its key.
struct Deleted {
    run: usize,
    at: At,
    key: String,
}

/// Marks each block of added lines that is a block of deleted ones, each
/// deleted line taken for one move at most: the longest from each line
/// on, and only one with letters and digits enough. A move goes on past a
/// line changed in it, whose deleted line goes with the move; and a blank
/// line beside a moved one moves with it.
pub(super) fn mark_moves(patches: &mut [Patch]) {
    let deleted: Vec<Deleted> = runs(patches, b'-')
        .into_iter()
        .enumerate()
        .flat_map(|(run, lines)| lines.into_iter().map(move |at| (run, at)))
        .map(|(run, (p, h, l))| Deleted {
            run,
            at: (p, h, l),
            key: key(patches[p].hunks[h].lines[l]),
        })
        .collect();
    let mut starting: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, line) in deleted.iter().enumerate() {
        starting.entry(line.key.as_str()).or_default().push(at);
    }
    let mut taken = vec![false; deleted.len()];
    let mut moves: Vec<At> = Vec::new();
    for added in runs(patches, b'+') {
        let keys: Vec<String> = added
            .iter()
            .map(|&(p, h, l)| key(patches[p].hunks[h].lines[l]))
            .collect();
        // Whether the added line `at` is the deleted line `other`, in the
        // run of the deleted line `of`.
        let same = |taken: &[bool], at: usize, other: usize, of: usize| {
            at < keys.len()
                && other < deleted.len()
                && deleted[other].run == deleted[of].run
                && !taken[other]
                && deleted[other].key == keys[at]
        };
        // The deleted line the next added one is, when a move goes on.
        let mut next: Option<usize> = None;
        let mut from = 0;
        while from < added.len() {
            if let Some(other) = next {
                let changed =
                    !same(&taken, from, other, other) && same(&taken, from + 1, other + 1, other);
                if changed || same(&taken, from, other, other) {
                    taken[other] = true;
                    moves.push(deleted[other].at);
                    if !changed {
                        moves.push(added[from]);
                    }
                    next = Some(other + 1);
                    from += 1;
                    continue;
                }
            }
            let mut best = (0, 0);
            for &start in starting.get(keys[from].as_str()).into_iter().flatten() {
                let length = (0..)
                    .take_while(|&step| same(&taken, from + step, start + step, start))
                    .count();
                if length > best.1 {
                    best = (start, length);
                }
            }
            let (start, length) = best;
            let letters: usize = keys[from..from + length]
                .iter()
                .map(|key| key.chars().filter(|c| c.is_alphanumeric()).count())
                .sum();
            if letters < MOVED_ALNUM {
                next = None;
                from += 1;
                continue;
            }
            moves.extend(&added[from..from + length]);
            for other in start..start + length {
                taken[other] = true;
                moves.push(deleted[other].at);
            }
            next = Some(start + length);
            from += length;
        }
    }
    for (p, h, l) in moves {
        patches[p].hunks[h].moved[l] = true;
    }
    for sign in *b"-+" {
        for run in runs(patches, sign) {
            spread_blanks(patches, &run);
        }
    }
}

/// Marks the blank lines of `run` that a moved line of it borders, and
/// those they border.
fn spread_blanks(patches: &mut [Patch], run: &[At]) {
    let blank =
        |patches: &[Patch], (p, h, l): At| patches[p].hunks[h].lines[l][1..].trim().is_empty();
    for order in [run.to_vec(), run.iter().rev().copied().collect()] {
        for pair in order.windows(2) {
            let ((p, h, l), (q, i, m)) = (pair[0], pair[1]);
            if patches[p].hunks[h].moved[l] && blank(patches, pair[1]) {
                patches[q].hunks[i].moved[m] = true;
            }
        }
    }
}
