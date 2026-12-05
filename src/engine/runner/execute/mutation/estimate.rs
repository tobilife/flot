//! What a mutation run would take, told before it runs: the mutants a
//! listing names, each as long as the proof took, so many at once. A run
//! that would go past its budget is not started.

use std::time::Duration;

use crate::core::words::counted;

/// The files most of the cost is in that a refusal names.
const NAMED_FILES: usize = 3;

/// What a listing of mutants comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate {
    pub mutants: usize,
    /// Seconds the run would take, rounded up.
    pub secs: u64,
    /// Each file and its mutants, most first, then by name.
    pub files: Vec<(String, usize)>,
}

/// `listed`, one mutant a line led by its file and a colon as `cargo
/// mutants --list` prints them, tested `jobs` at a time at `each` a mutant.
pub fn estimate(listed: &str, each: Duration, jobs: usize) -> Estimate {
    let mut files: Vec<(String, usize)> = Vec::new();
    let mut mutants = 0;
    for line in listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        mutants += 1;
        let file = line.split_once(':').map_or(line, |(file, _)| file);
        match files.iter_mut().find(|(name, _)| name == file) {
            Some((_, count)) => *count += 1,
            None => files.push((file.to_string(), 1)),
        }
    }
    files.sort_by(|(a, many), (b, more)| more.cmp(many).then_with(|| a.cmp(b)));
    let total = each.as_millis().saturating_mul(mutants as u128);
    let at_once = jobs.max(1) as u128;
    let millis = total.div_ceil(at_once);
    Estimate {
        mutants,
        secs: u64::try_from(millis.div_ceil(1000)).unwrap_or(u64::MAX),
        files,
    }
}

/// Why a run `estimate` says of is not started within `budget` seconds,
/// `jobs` at a time at `each` a mutant, when it would go past it. `moved`
/// is how many changed lines the diff had and how many of them were left
/// out as changing no code.
pub fn past_budget(
    estimate: &Estimate,
    budget: u64,
    each: Duration,
    jobs: usize,
    moved: Option<(usize, usize)>,
) -> Option<String> {
    if estimate.secs <= budget {
        return None;
    }
    let named: Vec<String> = estimate
        .files
        .iter()
        .take(NAMED_FILES)
        .map(|(file, count)| format!("{file} {}%", count * 100 / estimate.mutants))
        .collect();
    let moved = match moved {
        Some((lines, moved)) => format!(
            "; of the {lines} lines the change adds and deletes, {moved} are left out as moves, comments, layout or tests"
        ),
        None => String::new(),
    };
    Some(format!(
        "the mutation run would take about {}, past its budget of {}, so no mutant was tested: {}, {} at a time, {} each as the proof took; most are in {}{moved}; test fewer at once (`cargo mutants --shard k/n` or `--file`), split the change, or raise the step's budget",
        span(estimate.secs),
        span(budget),
        counted(estimate.mutants, "mutant"),
        jobs.max(1),
        match each.as_secs_f64() {
            short if short < 10.0 => format!("{short:.1}s"),
            long => span(long.round() as u64),
        },
        named.join(", ")
    ))
}

/// `secs` as a person reads a span: `45s`, `3m 20s`, `2h 8m`.
fn span(secs: u64) -> String {
    match (secs / 3600, secs / 60 % 60, secs % 60) {
        (0, 0, secs) => format!("{secs}s"),
        (0, minutes, 0) => format!("{minutes}m"),
        (0, minutes, secs) => format!("{minutes}m {secs}s"),
        (hours, minutes, _) => format!("{hours}h {minutes}m"),
    }
}

/// How many lines `whole` adds and deletes, and how many of them
/// `changes`, the same diff without what changes no code, leaves out.
pub fn moved(whole: &str, changes: &str) -> (usize, usize) {
    let lines = changed_lines(whole);
    (lines, lines.saturating_sub(changed_lines(changes)))
}

/// How many lines `diff` adds and deletes.
fn changed_lines(diff: &str) -> usize {
    diff.lines()
        .filter(|line| {
            (line.starts_with('+') && !line.starts_with("+++"))
                || (line.starts_with('-') && !line.starts_with("---"))
        })
        .count()
}

#[cfg(test)]
mod tests;
