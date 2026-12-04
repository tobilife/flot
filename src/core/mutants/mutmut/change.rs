//! A mutant's change, read from the file mutmut wrote: each mutant is a copy
//! of its function, named for it, beside the original, named `…__mutmut_orig`.

use anyhow::{bail, Context, Result};

/// The lines of the function `name` defines in `text`, but its `def` line:
/// those past it that are blank or indented more than it.
fn body<'a>(text: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let mut lines = text.lines();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let def = lines.by_ref().find(|line| {
        let code = line.trim_start();
        code.strip_prefix("def ")
            .or_else(|| code.strip_prefix("async def "))
            .and_then(|rest| rest.strip_prefix(name))
            .is_some_and(|rest| rest.starts_with('('))
    })?;
    let depth = indent(def);
    Some(
        lines
            .take_while(|line| line.trim().is_empty() || indent(line) > depth)
            .collect(),
    )
}

/// The function a mutant's name names, as a person reads it: `Gate.ok` for
/// `pkg.xǁGateǁok__mutmut_3`, `is_adult` for `pkg.x_is_adult__mutmut_1`.
fn function(mangled: &str) -> String {
    let name = mangled
        .strip_prefix("xǁ")
        .or_else(|| mangled.strip_prefix("x_"))
        .unwrap_or(mangled);
    name.replace('ǁ', ".")
}

/// The mutant `name`'s change, given `mutated`, the file mutmut wrote of
/// its source: what it does, as `replace a with b in f`, and the code it
/// replaces and what replaces it, as a diff of the lines.
pub fn change(mutated: &str, name: &str) -> Result<(String, String)> {
    let own = name.rsplit_once('.').map_or(name, |(_, own)| own);
    let mangled = own
        .rsplit_once("__mutmut_")
        .map(|(mangled, _)| mangled)
        .with_context(|| format!("{name} is not the name of a mutant of mutmut's"))?;
    let missing = || format!("mutmut wrote no function of {name}");
    let mutant = body(mutated, own).with_context(missing)?;
    let original = body(mutated, &format!("{mangled}__mutmut_orig")).with_context(missing)?;
    let trailing = |lines: &[&str]| {
        lines
            .iter()
            .rev()
            .take_while(|l| l.trim().is_empty())
            .count()
    };
    let mutant = &mutant[..mutant.len() - trailing(&mutant)];
    let original = &original[..original.len() - trailing(&original)];
    let same = |a: &[&str], b: &[&str]| a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let head = same(original, mutant);
    let rest = (original.len().min(mutant.len())) - head;
    let tail = same(
        &original.iter().rev().copied().collect::<Vec<_>>(),
        &mutant.iter().rev().copied().collect::<Vec<_>>(),
    )
    .min(rest);
    let removed = &original[head..original.len() - tail];
    let added = &mutant[head..mutant.len() - tail];
    if removed.is_empty() && added.is_empty() {
        bail!("{name} is the same as the code it mutates");
    }
    let joined = |lines: &[&str]| {
        let words: Vec<&str> = lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        words.join(" ")
    };
    let mutation = match added.is_empty() {
        true => format!("delete {} in {}", joined(removed), function(mangled)),
        false => format!(
            "replace {} with {} in {}",
            joined(removed),
            joined(added),
            function(mangled)
        ),
    };
    let lines = |sign: char, lines: &[&str]| -> String {
        lines.iter().map(|line| format!("{sign}{line}\n")).collect()
    };
    Ok((mutation, lines('-', removed) + &lines('+', added)))
}
