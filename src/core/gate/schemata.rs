//! Mutant schemata: every mutant of a function built into one copy of it,
//! the one a process runs chosen when it starts, so the mutants of a change
//! are built once instead of once each (Untch, Offutt and Harrold, "Mutation
//! analysis using mutant schemata", ISSTA 1993).
//!
//! A function with mutants becomes a `match` on the mutant chosen: an arm
//! for each, its body with the mutant's code in place, and the body as it
//! was for any other, asking `__flot_schemata(<function>)` which runs. Each
//! file gains that function as the caller gives it.

use std::collections::BTreeMap;

use crate::core::mutants::{CargoMutant, Place};

mod cfgs;
mod lex;
mod marks;
mod near;

pub use marks::{file_mark, mark, marked, warned};
pub use near::{module_of, nearby};

#[cfg(any(test, kani))]
mod proofs;

/// A function to build with its mutants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// Its number, unique among the functions of a build.
    pub id: u32,
    pub place: Place,
    pub arms: Vec<Arm>,
}

/// A mutant in a function: its number, unique and more than 0, and the
/// code it puts in the place of its span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    pub mutant: u32,
    pub place: Place,
    pub replacement: String,
}

/// The functions of each file to build with their mutants, numbered as
/// `mutants` are from 1, and the indexes of the mutants that are in none:
/// in no function, with no replacement, or in a function inside another
/// with mutants too.
pub fn plan(mutants: &[CargoMutant]) -> (BTreeMap<String, Vec<Function>>, Vec<usize>) {
    let mut files: BTreeMap<String, Vec<Function>> = BTreeMap::new();
    let mut left = Vec::new();
    for (index, mutant) in mutants.iter().enumerate() {
        let (Some(place), Some(replacement)) = (mutant.function(), &mutant.replacement) else {
            left.push(index);
            continue;
        };
        let functions = files.entry(mutant.file.clone()).or_default();
        let at = match functions.iter().position(|f| f.place == place) {
            Some(at) => at,
            None => {
                functions.push(Function {
                    id: 0,
                    place,
                    arms: Vec::new(),
                });
                functions.len() - 1
            }
        };
        functions[at].arms.push(Arm {
            mutant: u32::try_from(index + 1).unwrap_or(u32::MAX),
            place: mutant.place(),
            replacement: replacement.clone(),
        });
    }
    let mut id = 0;
    for functions in files.values_mut() {
        functions.sort_by_key(|f| f.place);
        let overlaps = |a: &Function, b: &Function| a.place.0 < b.place.1 && b.place.0 < a.place.1;
        let nested: Vec<bool> = functions
            .iter()
            .enumerate()
            .map(|(i, f)| {
                functions
                    .iter()
                    .enumerate()
                    .any(|(j, g)| i != j && overlaps(f, g))
            })
            .collect();
        let mut kept = Vec::new();
        for (function, nested) in functions.drain(..).zip(nested) {
            if nested {
                left.extend(function.arms.iter().map(|arm| arm.mutant as usize - 1));
            } else {
                id += 1;
                kept.push(Function { id, ..function });
            }
        }
        *functions = kept;
    }
    files.retain(|_, functions| !functions.is_empty());
    left.sort_unstable();
    (files, left)
}

/// Whether the compiler's refusal of `arm`, by its `code` and `message`, is
/// one the mutant meets built alone too: its `Default::default()` of a type
/// that has no default. The arm is the whole body of its function, so the
/// type is the one the function returns, in the schemata as alone.
pub fn unbuildable(arm: &Arm, code: Option<&str>, message: &str) -> bool {
    arm.replacement.contains("Default::default()")
        && code == Some("E0277")
        && message.ends_with(": Default` is not satisfied")
}

/// What a line of a file built with mutants is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// The arm of a mutant.
    Arm(u32),
    /// A function with mutants, outside its arms.
    Function(u32),
    /// The rest of the file.
    File,
}

/// A file built with mutants: its text, the lines each function and arm
/// is on, and the mutants that could not be placed in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    pub text: String,
    /// Each function's and each arm's 1-based first and last line.
    regions: Vec<(Region, u32, u32)>,
    pub unplaced: Vec<u32>,
}

impl Rewritten {
    /// What `line` is in: an arm before the function it is in.
    pub fn region(&self, line: u32) -> Region {
        let within = |&&(_, first, last): &&(Region, u32, u32)| first <= line && line <= last;
        let arm = self
            .regions
            .iter()
            .filter(within)
            .find(|r| matches!(r.0, Region::Arm(_)));
        arm.or_else(|| self.regions.iter().find(within))
            .map_or(Region::File, |&(region, _, _)| region)
    }
}

/// The byte of `text` at a 1-based line and column, columns in characters.
fn offset(text: &str, (line, column): (u32, u32)) -> Option<usize> {
    let start = if line == 1 {
        0
    } else {
        text.match_indices('\n')
            .nth(usize::try_from(line).ok()?.checked_sub(2)?)?
            .0
            + 1
    };
    let rest = &text[start..];
    let skip = usize::try_from(column).ok()?.checked_sub(1)?;
    let at = rest
        .char_indices()
        .map(|(at, _)| at)
        .chain([rest.len()])
        .nth(skip)?;
    if rest[..at].contains('\n') {
        return None;
    }
    Some(start + at)
}

/// The `cfg`s of a Rust file at places in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The predicates that hold at each place asked of, outermost first.
    pub each: Vec<Vec<String>>,
    /// Whether one holds the whole file, so that none of it is compiled
    /// where it is false.
    pub whole: bool,
}

/// The `cfg`s that hold at each of `starts`, lines and columns of `text`,
/// a Rust file, as the `cfgs` module reads them; none at a start not in the text.
/// `None` when the file's tokens do not pair.
pub fn held(text: &str, starts: &[(u32, u32)]) -> Option<Held> {
    let cfgs = cfgs::cfgs(text)?;
    let each = starts
        .iter()
        .map(|&start| offset(text, start).map_or_else(Vec::new, |at| cfgs.at(at)))
        .collect();
    Some(Held {
        each,
        whole: cfgs.whole,
    })
}

/// `text` with each of `functions` built with its arms, and `choose`, the
/// function that chooses among them: `None` when a function is not where
/// it says, or has no body.
pub fn rewrite(text: &str, functions: &[Function], choose: &str) -> Option<Rewritten> {
    let mut out = String::with_capacity(text.len() * 2);
    let mut regions = Vec::new();
    let mut unplaced = Vec::new();
    let mut done = 0;
    let line_at = |out: &str| u32::try_from(out.matches('\n').count() + 1).unwrap_or(u32::MAX);
    for function in functions {
        let (start, end) = (
            offset(text, function.place.0)?,
            offset(text, function.place.1)?,
        );
        let item = text.get(start..end).filter(|_| start >= done)?;
        let (open, close) = lex::body(item)?;
        let (open, close) = (start + open, start + close);
        out.push_str(&text[done..start]);
        let first = line_at(&out);
        out.push_str(&text[start..open]);
        out.push_str(&format!("{{ match __flot_schemata({}) {{\n", function.id));
        for arm in &function.arms {
            let placed = offset(text, arm.place.0).zip(offset(text, arm.place.1));
            let Some((from, to)) =
                placed.filter(|&(from, to)| open < from && from <= to && to <= close)
            else {
                unplaced.push(arm.mutant);
                continue;
            };
            out.push_str(&format!("{} => {{", arm.mutant));
            let line = line_at(&out);
            out.push_str(&text[open + 1..from]);
            out.push_str(&arm.replacement);
            out.push_str(&text[to..close]);
            regions.push((Region::Arm(arm.mutant), line, line_at(&out)));
            out.push_str("}\n");
        }
        out.push_str("_ => {");
        out.push_str(&text[open + 1..close]);
        out.push_str("}\n} }");
        regions.push((Region::Function(function.id), first, line_at(&out)));
        done = close + 1;
    }
    out.push_str(&text[done..]);
    out.push_str(choose);
    Some(Rewritten {
        text: out,
        regions,
        unplaced,
    })
}

#[cfg(test)]
mod tests;
