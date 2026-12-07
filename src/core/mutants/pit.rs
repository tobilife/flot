//! What PIT writes of the mutants it made of Java classes, as the gate
//! judges them: its `mutations.xml`, one `<mutation>` a line, which says
//! of each its class, method, line, mutator, what it does and what
//! testing it came to.

use anyhow::{bail, Context, Result};

use super::{Each, Tested};
use crate::core::digest;

/// What PIT's status for a mutant says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Tested(Tested),
    /// Its tests ran it and none failed: missed, unless what it mutates
    /// ran before they did, as a static initializer, which runs once.
    Survived,
    /// Not tested yet, or its tests were stopped.
    Untested,
}

/// A mutant as PIT writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub status: Status,
    /// The name of its source file, as `Age.java`, with no directory.
    pub source_file: String,
    /// Its class, as `com.example.Age` or `com.example.Age$Inner`.
    pub class: String,
    pub method: String,
    pub line: u32,
    /// What it does, as `changed conditional boundary`.
    pub description: String,
}

/// What PIT's status `word` says of a mutant; refused for one it does not
/// name.
pub fn status(word: &str) -> Result<Status> {
    Ok(match word {
        "KILLED" => Status::Tested(Tested::Caught),
        "SURVIVED" => Status::Survived,
        // No test ran its code.
        "NO_COVERAGE" => Status::Tested(Tested::Missed),
        "TIMED_OUT" => Status::Tested(Tested::Timeout),
        "MEMORY_ERROR" => Status::Tested(Tested::OutOfMemory),
        // It did not load, or crashed the JVM that tested it: no test
        // told it apart.
        "NON_VIABLE" | "RUN_ERROR" => Status::Tested(Tested::Unviable),
        "NOT_STARTED" | "STARTED" => Status::Untested,
        word => bail!("PIT's status {word}, which flot does not know"),
    })
}

/// `text` with XML's five entities and its character references read.
fn unescaped(text: &str) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(';').context("an `&` that ends no entity")? + at;
        let entity = &rest[at + 1..end];
        let char = match entity {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = match entity.strip_prefix("#x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => entity.strip_prefix('#').and_then(|d| d.parse().ok()),
                };
                code.and_then(char::from_u32)
                    .with_context(|| format!("the entity &{entity}; flot does not know"))?
            }
        };
        out.push(char);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of the element `name` in `mutation`, none when it has none.
fn element(mutation: &str, name: &str) -> Result<Option<String>> {
    let open = format!("<{name}>");
    let Some(at) = mutation.find(&open) else {
        return Ok(None);
    };
    let start = at + open.len(); // probe: time the gate after #167
    let end = mutation[start..]
        .find(&format!("</{name}>"))
        .with_context(|| format!("<{name}> is not closed"))?;
    unescaped(&mutation[start..start + end]).map(Some)
}

/// The value of the attribute `name` of the element that opens `mutation`.
fn attribute<'a>(mutation: &'a str, name: &str) -> Option<&'a str> {
    let head = &mutation[..mutation.find('>')?];
    let at = head.find(&format!(" {name}="))? + name.len() + 2;
    let quote = head[at..].chars().next()?;
    let value = &head[at + 1..];
    Some(&value[..value.find(quote)?])
}

/// Each mutant `xml`, PIT's `mutations.xml`, holds, in its order.
pub fn reported(xml: &str) -> Result<Vec<Reported>> {
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<mutation ") {
        let end = rest[at..]
            .find("</mutation>")
            .context("PIT's mutations.xml has a mutation that is not closed")?
            + at;
        let mutation = &rest[at..end];
        rest = &rest[end..];
        let field = |name: &str| -> Result<String> {
            element(mutation, name)?
                .with_context(|| format!("PIT's mutations.xml has a mutation with no <{name}>"))
        };
        let word = attribute(mutation, "status")
            .context("PIT's mutations.xml has a mutation with no status")?;
        let line = field("lineNumber")?;
        found.push(Reported {
            status: status(word)?,
            source_file: field("sourceFile")?,
            class: field("mutatedClass")?,
            method: field("mutatedMethod")?,
            line: line
                .parse()
                .with_context(|| format!("PIT's line {line} is not a number"))?,
            description: field("description")?,
        });
    }
    Ok(found)
}

/// The class a Java file at `path`, whose text is `source`, is named for,
/// as `com.example.Age` for `src/main/java/com/example/Age.java` that says
/// `package com.example;`; none for a file that is no class, as
/// `package-info.java`.
pub fn class_of(path: &str, source: &str) -> Option<String> {
    let name = path.rsplit('/').next()?.strip_suffix(".java")?;
    if name.contains('-') || name.is_empty() {
        return None;
    }
    let package = source.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("package")?;
        let rest = rest.strip_prefix(char::is_whitespace)?;
        Some(rest.split(';').next()?.trim().to_string())
    });
    Some(match package {
        Some(package) => format!("{package}.{name}"),
        None => name.to_string(),
    })
}

/// Whether the mutant `reported` is of the Java file at `path` named for
/// the class `class`: of that class or one inside it, from that file.
pub fn of_file(reported: &Reported, path: &str, class: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let outer = reported.class.split('$').next().unwrap_or_default();
    reported.source_file == name && outer == class
}

/// The mutant `reported` of the Java file `file`, whose text is `source`,
/// as the receipt holds it once tested: what it does, as `changed
/// conditional boundary in Age.isAdult`, and the digest of its line. PIT
/// does not say what replaces the code, so it has no diff.
pub fn each(file: &str, reported: &Reported, tested: Tested, source: &str) -> Result<Each> {
    let text = source
        .lines()
        .nth(reported.line.saturating_sub(1) as usize)
        .with_context(|| {
            format!(
                "PIT places a mutant of {file} at line {}, past its end",
                reported.line
            )
        })?;
    Ok(Each {
        file: file.to_string(),
        line: reported.line,
        mutation: mutation(reported),
        code: digest::bytes(text.trim().as_bytes()),
        diff: String::new(),
        tested,
    })
}

/// What the mutant `reported` does, as a person reads it: PIT's own
/// words, but the class and method it names as a path, and where.
pub fn mutation(reported: &Reported) -> String {
    let words = match reported.description.find(" for ") {
        Some(at) if reported.description[at..].contains("::") => &reported.description[..at],
        _ => reported.description.as_str(),
    };
    let class = reported.class.rsplit('.').next().unwrap_or(&reported.class);
    let class = class.replace('$', ".");
    format!("{words} in {class}.{}", reported.method)
}

mod initialized;

pub use initialized::{class_files, initialized, meet};

#[cfg(test)]
mod tests;
