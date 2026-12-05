//! What gremlins prints of the mutants it made of a Go module, as the gate
//! judges them: a line for each, as `      KILLED CONDITIONALS_NEGATION at
//! age/age.go:6:13`, its status, its kind, and where the operator it
//! replaces starts, the column counted in bytes from 1. It names no
//! replacement, which each kind makes of the operator by gremlins' table.

use anyhow::{bail, Context, Result};

use super::{Each, Tested};
use crate::core::digest;

/// What a line of gremlins' says of a mutant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Tested(Tested),
    /// Listed in a dry run: covered by a test, so it would be tested.
    Runnable,
    /// Skipped by gremlins: not counted.
    Skipped,
}

/// A mutant as gremlins names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub status: Status,
    /// Its kind, as `CONDITIONALS_BOUNDARY`.
    pub kind: String,
    /// Its file, relative to the module.
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// What a status gremlins prints says of a mutant; none for one that is
/// none of its.
fn status(word: &str) -> Option<Status> {
    Some(match word {
        "KILLED" => Status::Tested(Tested::Caught),
        // No test failed, or none ran its line.
        "LIVED" | "NOT COVERED" => Status::Tested(Tested::Missed),
        "TIMED OUT" => Status::Tested(Tested::Timeout),
        "NOT VIABLE" => Status::Tested(Tested::Unviable),
        "RUNNABLE" => Status::Runnable,
        "SKIPPED" => Status::Skipped,
        _ => return None,
    })
}

/// Each mutant `printed`, what gremlins printed, names, in its order;
/// lines that name none are left.
pub fn reported(printed: &str) -> Vec<Reported> {
    printed
        .lines()
        .filter_map(|line| {
            let (said, place) = line.trim().rsplit_once(" at ")?;
            let (word, kind) = said.rsplit_once(' ')?;
            let status = status(word.trim())?;
            let mut parts = place.rsplitn(3, ':');
            let column = parts.next()?.parse().ok()?;
            let line = parts.next()?.parse().ok()?;
            let file = parts.next()?.to_string();
            Some(Reported {
                status,
                kind: kind.to_string(),
                file,
                line,
                column,
            })
        })
        .collect()
}

/// The operators gremlins mutates, the longest first, so each is read
/// whole where it starts.
const OPERATORS: [&str; 34] = [
    "continue", "break", "&^=", "<<=", ">>=", "&&", "||", "<<", ">>", "&^", "++", "--", "+=", "-=",
    "*=", "/=", "%=", "&=", "|=", "^=", "==", "!=", "<=", ">=", "+", "-", "*", "/", "%", "&", "|",
    "^", "<", ">",
];

/// What the mutation of kind `kind` makes of `operator`, by gremlins' own
/// table; none for one it does not make.
fn replacement(kind: &str, operator: &str) -> Option<&'static str> {
    Some(match (kind, operator) {
        ("ARITHMETIC_BASE", "+") => "-",
        ("ARITHMETIC_BASE", "-") | ("INVERT_NEGATIVES", "-") => "+",
        ("ARITHMETIC_BASE", "*") => "/",
        ("ARITHMETIC_BASE", "/" | "%") => "*",
        ("CONDITIONALS_BOUNDARY", ">=") | ("CONDITIONALS_NEGATION", "<=") => ">",
        ("CONDITIONALS_BOUNDARY", ">") | ("CONDITIONALS_NEGATION", "<") => ">=",
        ("CONDITIONALS_BOUNDARY", "<=") | ("CONDITIONALS_NEGATION", ">=") => "<",
        ("CONDITIONALS_BOUNDARY", "<") | ("CONDITIONALS_NEGATION", ">") => "<=",
        ("CONDITIONALS_NEGATION", "==") => "!=",
        ("CONDITIONALS_NEGATION", "!=") => "==",
        ("INCREMENT_DECREMENT", "++") => "--",
        ("INCREMENT_DECREMENT", "--") => "++",
        ("INVERT_ASSIGNMENTS", "+=") => "-=",
        ("INVERT_ASSIGNMENTS", "-=") => "+=",
        ("INVERT_ASSIGNMENTS", "*=") => "/=",
        ("INVERT_ASSIGNMENTS", "/=" | "%=") => "*=",
        ("INVERT_BITWISE", "&") => "|",
        ("INVERT_BITWISE", "|" | "^" | "&^") => "&",
        ("INVERT_BITWISE", "<<") => ">>",
        ("INVERT_BITWISE", ">>") => "<<",
        ("INVERT_BWASSIGN", "&=") => "|=",
        ("INVERT_BWASSIGN", "|=" | "^=" | "&^=") => "&=",
        ("INVERT_BWASSIGN", "<<=") => ">>=",
        ("INVERT_BWASSIGN", ">>=") => "<<=",
        ("INVERT_LOGICAL", "&&") => "||",
        ("INVERT_LOGICAL", "||") => "&&",
        ("INVERT_LOOPCTRL", "break") => "continue",
        ("INVERT_LOOPCTRL", "continue") => "break",
        (
            "REMOVE_SELF_ASSIGNMENTS",
            "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" | "&^=",
        ) => "=",
        _ => return None,
    })
}

/// The function whose body holds line `line` of `source`, as a person
/// reads it: `IsAdult`, or `Gate.Ok` for a method of `*Gate`; none for a
/// line outside any.
fn function(source: &str, line: u32) -> Option<String> {
    let lines: Vec<&str> = source.lines().take(line as usize).collect();
    let header = lines.iter().rev().find(|l| l.starts_with("func "))?;
    let rest = header.strip_prefix("func ")?.trim_start();
    let (receiver, rest) = match rest.strip_prefix('(') {
        Some(rest) => {
            let (receiver, rest) = rest.split_once(')')?;
            let kind = receiver.split_whitespace().last()?.trim_start_matches('*');
            let kind = kind.split('[').next()?;
            (Some(kind), rest.trim_start())
        }
        None => (None, rest),
    };
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let name = &rest[..end];
    Some(match receiver {
        Some(kind) => format!("{kind}.{name}"),
        None => name.to_string(),
    })
}

/// The mutant `reported` of the Go file `file`, whose text is `source`, as
/// the receipt holds it once tested: what it does, as `replace >= with >
/// in IsAdult`, the digest of the line it mutates, and the line before and
/// after.
pub fn each(file: &str, reported: &Reported, tested: Tested, source: &str) -> Result<Each> {
    let (mutation, code, diff) = change(reported, source).with_context(|| {
        format!(
            "gremlins' {} at {file}:{}:{}",
            reported.kind, reported.line, reported.column
        )
    })?;
    Ok(Each {
        file: file.to_string(),
        line: reported.line,
        mutation,
        code,
        diff,
        tested,
    })
}

/// What the mutant `reported` of `source` does, the digest of its line,
/// and its diff.
pub fn change(reported: &Reported, source: &str) -> Result<(String, String, String)> {
    let text = source
        .lines()
        .nth(reported.line.saturating_sub(1) as usize)
        .context("it is past the end of the file")?;
    let at = (reported.column as usize).saturating_sub(1);
    let rest = text.get(at..).context("it is past the end of its line")?;
    let Some(operator) = OPERATORS.iter().find(|op| rest.starts_with(**op)) else {
        bail!("no operator gremlins mutates starts there");
    };
    let Some(made) = replacement(&reported.kind, operator) else {
        bail!("it makes nothing flot knows of {operator}");
    };
    let mutated = format!("{}{made}{}", &text[..at], &rest[operator.len()..]);
    let mutation = match function(source, reported.line) {
        Some(function) => format!("replace {operator} with {made} in {function}"),
        None => format!("replace {operator} with {made}"),
    };
    let diff = format!("-{text}\n+{mutated}\n");
    Ok((mutation, digest::bytes(text.trim().as_bytes()), diff))
}

#[cfg(test)]
mod tests;
