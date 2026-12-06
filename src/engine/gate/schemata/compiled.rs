//! The mutants in code no test here can run: code a `cfg` leaves out of
//! the build though it compiles its file, as a statement behind
//! `#[cfg(target_feature = "avx2")]`, or code `if cfg!(..)` never runs.
//! Such a mutant builds and no test fails on it, so cargo-mutants would
//! call it missed, where no test here can reach it.
//!
//! The `cfg`s that hold at each mutant are read from its file's text, and
//! whether they hold here asked of the compiler: each file is marked at its
//! end, and each set of `cfg`s found in it behind them all, and every
//! target is checked. The compiler warns of each mark it compiles. A mutant
//! is in code left out when its file's mark was compiled and that of its
//! `cfg`s was not anywhere, or when a `#![cfg]` holds over its whole file
//! and not even the file's mark was. A check that fails says nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Result};
use serde::Deserialize;

use crate::core::gate::schemata::{file_mark, held, mark, marked, warned};
use crate::core::mutants::CargoMutant;
use crate::core::words::counted;

use super::{cargo, run, work, Fast};

#[derive(Deserialize)]
struct Message {
    reason: String,
    #[serde(default)]
    message: Option<Diagnostic>,
    #[serde(default)]
    success: Option<bool>,
}

#[derive(Deserialize)]
struct Diagnostic {
    message: String,
}

/// A file marked: its number, whether a `cfg` holds over all of it, and
/// each mutant asked of in it, by index, with the number of its `cfg`s.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Marked {
    number: u32,
    whole: bool,
    mutants: Vec<(usize, u32)>,
}

/// What cargo `printed`: the marks it warned of, and whether the check
/// succeeded.
fn said(printed: &str) -> (BTreeSet<String>, bool) {
    let mut marks = BTreeSet::new();
    let mut success = false;
    for message in printed
        .lines()
        .filter_map(|line| serde_json::from_str::<Message>(line).ok())
    {
        match message.reason.as_str() {
            "compiler-message" => marks.extend(
                message
                    .message
                    .as_ref()
                    .and_then(|m| warned(&m.message))
                    .map(str::to_owned),
            ),
            "build-finished" => success = message.success == Some(true),
            _ => {}
        }
    }
    (marks, success)
}

/// The mutants of `marked` the compiler did not compile, by the marks it
/// `said` it did.
fn left_out(said: &BTreeSet<String>, marked: &[Marked]) -> BTreeSet<usize> {
    let mut left = BTreeSet::new();
    for file in marked {
        let compiled = said.contains(&file_mark(file.number));
        for &(index, cfgs) in &file.mutants {
            if (compiled && !said.contains(&mark(file.number, cfgs))) || (!compiled && file.whole) {
                left.insert(index);
            }
        }
    }
    left
}

/// Each file of `asked`, indexes of `mutants` as listed in the work tree
/// at `root`, in which a `cfg` holds at any of them, as `marked` makes it,
/// with what was marked; none with no such mutant.
fn marks(
    root: &Path,
    mutants: &[CargoMutant],
    asked: &BTreeSet<usize>,
) -> Result<Vec<(String, String, Marked)>> {
    let mut by_file: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for &index in asked {
        by_file.entry(&mutants[index].file).or_default().push(index);
    }
    let mut files = Vec::new();
    for (number, (file, indexes)) in (1..).zip(by_file) {
        let text = std::fs::read_to_string(root.join(file))?;
        let starts: Vec<(u32, u32)> = indexes.iter().map(|&i| mutants[i].place().0).collect();
        let Some(held) = held(&text, &starts) else {
            continue;
        };
        let mut sets: Vec<Vec<String>> = Vec::new();
        let mut of = Vec::new();
        for (index, cfgs) in indexes.into_iter().zip(held.each) {
            if cfgs.is_empty() {
                continue;
            }
            let at = match sets.iter().position(|set| *set == cfgs) {
                Some(at) => at,
                None => {
                    sets.push(cfgs);
                    sets.len() - 1
                }
            };
            of.push((index, u32::try_from(at + 1).unwrap_or(u32::MAX)));
        }
        if !of.is_empty() {
            let marks = Marked {
                number,
                whole: held.whole,
                mutants: of,
            };
            files.push((file.to_string(), marked(&text, number, &sets), marks));
        }
    }
    Ok(files)
}

/// Which of `asked`, indexes of `mutants` as listed in the work tree at
/// `root`, are in code the build leaves out, by a check of the copy at
/// `copy` with their files marked, which is put back after; none, with
/// nothing checked, when no `cfg` holds at any of them.
pub(super) fn uncompiled(
    root: &Path,
    copy: &Path,
    fast: &Fast,
    mutants: &[CargoMutant],
    asked: &BTreeSet<usize>,
) -> Result<Option<(usize, BTreeSet<usize>)>> {
    let files = marks(root, mutants, asked)?;
    if files.is_empty() {
        return Ok(None);
    }
    let mut marked = Vec::new();
    let mut held = 0;
    for (file, text, of) in files {
        std::fs::write(copy.join(&file), text)?;
        held += of.mutants.len();
        marked.push(of);
    }
    let script = cargo::script(fast, &["check", "--all-targets", "--keep-going"]);
    let checked = run(fast, &script, copy, &cargo::env(fast), Some(fast.memory));
    work::copy(root, copy)?;
    let ran = checked?;
    let (warned, success) = said(&String::from_utf8_lossy(&ran.stdout));
    if !success || warned.is_empty() {
        bail!(
            "the check of what is compiled {}: {}",
            if success {
                "warned of no mark"
            } else {
                "failed"
            },
            String::from_utf8_lossy(&ran.stderr).trim()
        );
    }
    Ok(Some((held, left_out(&warned, &marked))))
}

/// Which of `rest`, the mutants no test caught, are in code left out, as
/// [`uncompiled`] finds, and what to note of it; none when no `cfg` holds
/// at any, the budget has run out, or the check fails, which leaves them
/// to cargo-mutants, as before.
pub(super) fn of_rest(
    root: &Path,
    copy: &Path,
    fast: &Fast,
    mutants: &[CargoMutant],
    rest: &BTreeSet<usize>,
) -> (BTreeSet<usize>, Option<String>) {
    if rest.is_empty() || fast.left().is_zero() {
        return (BTreeSet::new(), None);
    }
    match uncompiled(root, copy, fast, mutants, rest) {
        Ok(None) => (BTreeSet::new(), None),
        Ok(Some((held, left))) => {
            let said = format!(
                "checked the cfgs of {}, {} in code left out",
                counted(held, "mutant"),
                left.len()
            );
            (left, Some(said))
        }
        Err(error) => (
            BTreeSet::new(),
            Some(format!("checked the cfgs, which failed: {error:#}")),
        ),
    }
}

#[cfg(test)]
mod tests;
