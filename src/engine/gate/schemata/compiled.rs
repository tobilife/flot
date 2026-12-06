//! The mutants in code `cargo test` does not compile here, though it
//! compiles their file: in a function a `cfg` leaves out, as a module
//! behind `#[cfg(target_feature = "avx2")]`. Such a mutant builds and no
//! test fails on it, so cargo-mutants would call it missed, where no test
//! here can reach it.
//!
//! Each function of the mutants asked of is marked with a
//! `compile_error!` naming it, and its file with one at its end, and every
//! target is checked: the errors name what the compiler compiled. A
//! function is left out when its file was compiled and it was not; a file
//! not compiled at all says nothing, as when its crate failed before.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Result};
use serde::Deserialize;

use crate::core::gate::schemata::{file_mark, mark, marked};
use crate::core::mutants::{CargoMutant, Place};
use crate::core::words::counted;

use super::{cargo, run, work, Fast};

#[derive(Deserialize)]
struct Message {
    reason: String,
    #[serde(default)]
    message: Option<Diagnostic>,
}

#[derive(Deserialize)]
struct Diagnostic {
    message: String,
}

/// The functions of `asked`, indexes of `mutants`, numbered from 1 by file
/// and place, and the function of each mutant; a mutant with no function
/// The functions of each file, by number and where each is.
type ByFile = BTreeMap<String, Vec<(u32, Place)>>;

/// has none.
fn functions(mutants: &[CargoMutant], asked: &BTreeSet<usize>) -> (ByFile, BTreeMap<usize, u32>) {
    let mut numbered: BTreeMap<(String, Place), u32> = BTreeMap::new();
    let mut of = BTreeMap::new();
    for &index in asked {
        let mutant = &mutants[index];
        let Some(place) = mutant.function() else {
            continue;
        };
        let next = u32::try_from(numbered.len() + 1).unwrap_or(u32::MAX);
        let id = *numbered.entry((mutant.file.clone(), place)).or_insert(next);
        of.insert(index, id);
    }
    let mut files: BTreeMap<String, Vec<(u32, Place)>> = BTreeMap::new();
    for ((file, place), id) in numbered {
        files.entry(file).or_default().push((id, place));
    }
    (files, of)
}

/// The messages of the errors cargo `printed`.
fn said(printed: &str) -> BTreeSet<String> {
    printed
        .lines()
        .filter_map(|line| serde_json::from_str::<Message>(line).ok())
        .filter(|m| m.reason == "compiler-message")
        .filter_map(|m| m.message.map(|d| d.message))
        .collect()
}

/// Of the functions `marked`, each with the number of its file, those
/// whose file the compiler compiled and that it did not, by what it `said`.
fn left_out(said: &BTreeSet<String>, marked: &BTreeMap<u32, u32>) -> BTreeSet<u32> {
    marked
        .iter()
        .filter(|&(&id, &file)| said.contains(&file_mark(file)) && !said.contains(&mark(id)))
        .map(|(&id, _)| id)
        .collect()
}

/// Which of `asked`, indexes of `mutants` as listed in the work tree at
/// `root`, are in a function the build does not compile, by a check of the
/// copy at `copy` with their functions marked; the copy is put back after.
pub(super) fn uncompiled(
    root: &Path,
    copy: &Path,
    fast: &Fast,
    mutants: &[CargoMutant],
    asked: &BTreeSet<usize>,
) -> Result<BTreeSet<usize>> {
    let (files, of) = functions(mutants, asked);
    let mut all = BTreeMap::new();
    for (number, (file, functions)) in (1..).zip(&files) {
        let text = std::fs::read_to_string(root.join(file))?;
        let (text, ids) = marked(&text, number, functions);
        all.extend(ids.into_iter().map(|id| (id, number)));
        std::fs::write(copy.join(file), text)?;
    }
    let checked = if all.is_empty() {
        Ok(None)
    } else {
        let script = cargo::script(fast, &["check", "--all-targets", "--keep-going"]);
        run(fast, &script, copy, &cargo::env(fast), Some(fast.memory)).map(Some)
    };
    work::copy(root, copy)?;
    let Some(ran) = checked? else {
        return Ok(BTreeSet::new());
    };
    let said = said(&String::from_utf8_lossy(&ran.stdout));
    if !said
        .iter()
        .any(|message| message.starts_with("flot compiled "))
    {
        bail!(
            "the check of which functions are compiled compiled none: {}",
            String::from_utf8_lossy(&ran.stderr).trim()
        );
    }
    let left = left_out(&said, &all);
    Ok(of
        .into_iter()
        .filter(|(_, id)| left.contains(id))
        .map(|(index, _)| index)
        .collect())
}

/// Which of `rest`, the mutants no test caught, are in code left out, as
/// [`uncompiled`] finds, and what to note of it; none when there are none
/// to ask of, the budget has run out, or the check fails, which leaves them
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
        Ok(left) => {
            let said = format!(
                "checked what is compiled for {}, {} in code left out",
                counted(rest.len(), "mutant"),
                left.len()
            );
            (left, Some(said))
        }
        Err(error) => (
            BTreeSet::new(),
            Some(format!("checked what is compiled, which failed: {error:#}")),
        ),
    }
}

#[cfg(test)]
mod tests;
