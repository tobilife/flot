//! What of a change the gate judges: each file it changed, as code the
//! mutants of which prove it, as a file no mutant can prove, or as one that
//! needs no proof, with why.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::core::mutants::Changed;

use super::language::Language;
use super::Policy;

mod code;

/// A changed file no mutant can show the tests catch a change to, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unproven {
    pub path: String,
    pub reason: String,
}

/// Each file a change changed, by what the gate makes of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    /// Code files with changed lines a mutation tester mutates: Rust
    /// files cargo-mutants mutates, JavaScript and TypeScript StrykerJS
    /// does, Python mutmut does, Go gremlins does, Java PIT does.
    pub judged: Vec<String>,
    /// Files no mutant can prove, each with why.
    pub unproven: Vec<Unproven>,
    /// Code files deleted, or of which the change only deletes lines.
    pub deleted: Vec<String>,
    /// Code files changed only in what no mutant could tell: lines moved,
    /// comments or layout, or tests.
    pub left_out: Vec<String>,
    /// Code files the policy excludes.
    pub excluded: Vec<String>,
    /// Files that are neither code nor named for review, such as docs,
    /// and Rust the policy does not name as code.
    pub other: Vec<String>,
}

/// What the gate makes of each file of `whole`, the change as git has it,
/// given `judged`, the files of it left once what no mutant could tell is
/// left out; `visited`, the files cargo-mutants mutates; `marked`, the
/// files that hide code from it with `#[mutants::skip]`; and `project`,
/// whether a JavaScript, TypeScript, Python, Go or Java file has a project, a
/// directory above it where its tester runs.
pub fn scope(
    whole: &[Changed],
    judged: &[Changed],
    (visited, marked): (&BTreeSet<String>, &BTreeSet<String>),
    project: &dyn Fn(Language, &str) -> bool,
    policy: &Policy,
) -> Scope {
    let mut scope = Scope::default();
    for file in whole {
        let path = file.path.clone();
        let left = judged.iter().find(|left| left.path == file.path);
        let unproven = |reason: &str| Unproven {
            path: path.clone(),
            reason: reason.to_string(),
        };
        if Policy::matches(&policy.review, &path) {
            scope.unproven.push(unproven(
                "the policy names it for review: it changes what is built or how, which no mutant shows the tests catch",
            ));
        } else if let Some((language, none)) = in_project(&path, policy) {
            if file.deleted || left.is_some_and(|left| left.added == 0) {
                scope.deleted.push(path);
            } else if Policy::matches(&policy.exclude, &path) {
                scope.excluded.push(path);
            } else if left.is_none() {
                scope.left_out.push(path);
            } else if !project(language, &path) {
                scope.unproven.push(unproven(none));
            } else {
                scope.judged.push(path);
            }
        } else if !Policy::matches(&policy.rust.code, &path) {
            match Language::of(&path) {
                // Code of a language the gate judges that the policy does
                // not name as code is left to it.
                None
                | Some(
                    Language::Rust
                    | Language::JavaScript
                    | Language::Python
                    | Language::Go
                    | Language::Java,
                ) => scope.other.push(path),
                Some(_) if file.deleted => scope.deleted.push(path),
                Some(_) if Policy::matches(&policy.exclude, &path) => scope.excluded.push(path),
                Some(language) => scope.unproven.push(unproven(&format!(
                    "flot gate has no mutation tester for {} yet",
                    language.name()
                ))),
            }
        } else if file.deleted {
            scope.deleted.push(path);
        } else if Policy::matches(&policy.exclude, &path) {
            scope.excluded.push(path);
        } else if left.is_none() {
            scope.left_out.push(path);
        } else if left.is_some_and(|left| left.added == 0) {
            scope.deleted.push(path);
        } else if !visited.contains(&path) {
            scope.unproven.push(unproven(
                "cargo-mutants does not mutate it: it is in no library, binary or proc-macro target, or is a build script",
            ));
        } else if marked.contains(&path) {
            scope.unproven.push(unproven(
                "it has `#[mutants::skip]`, which hides code from the mutants; the gate cannot tell which changed code that is",
            ));
        } else {
            scope.judged.push(path);
        }
    }
    scope
}

/// The language of `path`, when it is code the policy names of a language
/// judged in its project, and why a file of it with no project is unproven.
fn in_project(path: &str, policy: &Policy) -> Option<(Language, &'static str)> {
    match Language::of(path)? {
        Language::JavaScript if Policy::matches(&policy.js.code, path) => Some((
            Language::JavaScript,
            "no directory above it in the work tree has a package.json, where the gate runs StrykerJS",
        )),
        Language::Python if Policy::matches(&policy.python.code, path) => Some((
            Language::Python,
            "no directory above it in the work tree has a pyproject.toml, setup.py or setup.cfg, where the gate runs mutmut",
        )),
        Language::Go if Policy::matches(&policy.go.code, path) => Some((
            Language::Go,
            "no directory above it in the work tree has a go.mod, where the gate runs gremlins",
        )),
        Language::Java if Policy::matches(&policy.java.code, path) => Some((
            Language::Java,
            "no directory above it in the work tree has a pom.xml, where the gate runs PIT",
        )),
        _ => None,
    }
}

/// Whether `text`, a Rust file, has an attribute that keeps cargo-mutants
/// from mutating some of it: `#[mutants::skip]`, or the same inside
/// `cfg_attr`. Named in a comment or a string, it hides nothing.
pub fn hides_mutants(text: &str) -> bool {
    skips(&code::code(text)) > 0
}

/// How many times `text` names cargo-mutants' `skip` attribute, in code,
/// comments or strings alike.
pub fn skips(text: &str) -> usize {
    text.matches("mutants::skip").count()
}
