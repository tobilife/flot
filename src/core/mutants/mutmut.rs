//! What mutmut writes of the mutants it made of a Python file, as the gate
//! judges them: its `.meta` beside each file it mutated, which places each
//! mutant and holds what testing it came to, and the file it wrote, which
//! holds each mutant's function beside the original.

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use super::place::span;
use super::{Each, Tested};
use crate::core::digest;

mod change;

pub use change::change;

/// What mutmut's `.meta` of a file says of its mutants, each by its name,
/// as `pkg.x_is_adult__mutmut_1`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Meta {
    /// The exit code of each mutant's tests, none until they ran.
    #[serde(default)]
    pub exit_code_by_key: BTreeMap<String, Option<i64>>,
    /// The code each mutant replaces, as its first line and column and its
    /// last line and the column past it: lines from 1, columns from 0.
    #[serde(default)]
    pub source_span_by_key: BTreeMap<String, [u32; 4]>,
}

/// A `.meta`, refused when it is not one, or does not place each mutant,
/// as a mutmut before 3.10 may not.
pub fn meta(bytes: &[u8]) -> Result<Meta> {
    let meta: Meta = serde_json::from_slice(bytes).context("mutmut's .meta is malformed")?;
    if let Some(name) = meta
        .exit_code_by_key
        .keys()
        .find(|name| !meta.source_span_by_key.contains_key(*name))
    {
        bail!("mutmut does not say where it made {name}: the gate needs mutmut 3.10 or later");
    }
    Ok(meta)
}

/// A mutant not tested, as its file, line and mutation.
pub type Untested = (String, u32, String);

/// What a mutant's exit code says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Tested(Tested),
    /// Not tested yet, or its tests were stopped.
    Untested,
    /// Skipped by mutmut's configuration: not counted.
    Skipped,
}

/// What mutmut's exit code `code` for a mutant's tests says of it, by
/// mutmut's own table; refused for one it does not name.
pub fn status(code: Option<i64>) -> Result<Status> {
    Ok(match code {
        None | Some(2) => Status::Untested,
        Some(34) => Status::Skipped,
        // A test failed, pytest failed inside, or Python crashed.
        Some(1 | 3 | -11) => Status::Tested(Tested::Caught),
        // Every test passed, or no test ran its function.
        Some(0 | 5 | 33) => Status::Tested(Tested::Missed),
        // Past its CPU time, and killed past one second more.
        Some(36 | 24 | -24 | 152 | 255 | -9) => Status::Tested(Tested::Timeout),
        // The type checker refused it: it does not build, as Python goes.
        Some(37) => Status::Tested(Tested::Unviable),
        Some(code) => bail!("mutmut's exit code {code}, which flot does not know"),
    })
}

/// The names of the mutants of `meta` whose code is on one of `ranges`,
/// runs of first and last line.
pub fn chosen(meta: &Meta, ranges: &[(u32, u32)]) -> Vec<String> {
    meta.source_span_by_key
        .iter()
        .filter(|(_, [first, _, last, _])| {
            ranges.iter().any(|(from, to)| first <= to && from <= last)
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// What `meta` says of each mutant of `chosen` in the Python file `file`,
/// whose text is `source` and whose mutants mutmut wrote in `mutated`:
/// each tested, and, as file, line and mutation, each not.
pub fn each(
    file: &str,
    meta: &Meta,
    chosen: &[String],
    source: &str,
    mutated: &str,
) -> Result<(Vec<Each>, Vec<Untested>)> {
    let (mut each, mut untested) = (Vec::new(), Vec::new());
    for name in chosen {
        let code = meta.exit_code_by_key.get(name).copied().flatten();
        let status = status(code).with_context(|| format!("for {name} of {file}"))?;
        let [line, column, end_line, end_column] = meta.source_span_by_key[name];
        let (mutation, diff) = change(mutated, name).with_context(|| format!("of {file}"))?;
        let tested = match status {
            Status::Skipped => continue,
            Status::Untested => {
                untested.push((file.to_string(), line, mutation));
                continue;
            }
            Status::Tested(tested) => tested,
        };
        let replaced = span(source, (line, column + 1), (end_line, end_column + 1))
            .with_context(|| format!("mutmut places {name} outside {file}"))?;
        each.push(Each {
            file: file.to_string(),
            line,
            mutation,
            code: digest::bytes(replaced.as_bytes()),
            diff,
            tested,
        });
    }
    Ok((each, untested))
}

#[cfg(test)]
mod tests;
