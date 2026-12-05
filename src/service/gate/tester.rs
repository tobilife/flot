//! A mutation tester, one for each language the gate judges: given the
//! files of its language the change judges, it tests the mutants of their
//! changed lines and gives each as the receipt holds it.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use anyhow::Result;

use crate::core::gate::{Language, Mutant, Policy, Shard, Sharded, Unproven};
use crate::core::mutants::Tested;
use crate::engine::exec::StopSignal;
use crate::engine::gate::Told;

mod cargo;
mod gremlins;
mod mutmut;
mod pit;
mod stryker;

pub(super) use cargo::CargoMutants;
pub(super) use gremlins::{go_module, Gremlins};
pub(super) use mutmut::{python_project, Mutmut};
pub(super) use pit::{maven_project, Pit};
pub(super) use stryker::{js_package, StrykerJs};

/// What a tester tests, and how.
pub(super) struct Job<'a> {
    /// The top of the work tree.
    pub(super) root: &'a Path,
    pub(super) policy: &'a Policy,
    /// The change as the gate judges it, a unified diff, and where it is
    /// written as cargo-mutants' `--in-diff` reads it.
    pub(super) changes: &'a str,
    pub(super) changes_path: &'a Path,
    /// The files of the tester's language the change judges.
    pub(super) files: &'a [&'a String],
    pub(super) out: &'a Path,
    /// The shard of the mutants to test, when the change is judged in
    /// shards.
    pub(super) shard: Option<Shard>,
    /// The most mutants to test at once, and the bytes each process may
    /// hold.
    pub(super) jobs: usize,
    pub(super) memory: u64,
    /// The gate's cache for the work tree, when the request names one.
    pub(super) cache: Option<&'a Path>,
    /// When the gate's budget runs out.
    pub(super) deadline: Instant,
    pub(super) stop: &'a StopSignal,
    pub(super) tell: &'a Told<'a>,
}

impl Job<'_> {
    /// The time left of the budget.
    pub(super) fn left(&self) -> std::time::Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    /// The changed lines of each file of the job, by its project, as
    /// `package` tells the projects, the file named from its project: a
    /// judged file has one.
    pub(super) fn by_project(
        &self,
        package: impl Fn(&str) -> Option<crate::core::gate::Package>,
    ) -> BTreeMap<String, BTreeMap<String, Vec<(u32, u32)>>> {
        let mut projects: BTreeMap<String, BTreeMap<String, Vec<(u32, u32)>>> = BTreeMap::new();
        for (path, ranges) in crate::core::gate::ranges(self.changes) {
            if !self.files.contains(&&path) {
                continue;
            }
            let Some(project) = crate::core::gate::project_of(&path, &package) else {
                continue;
            };
            let file = match project.as_str() {
                "" => path.clone(),
                project => path[project.len() + 1..].to_string(),
            };
            projects.entry(project).or_default().insert(file, ranges);
        }
        projects
    }
}

/// What a tester's run came to.
pub(super) struct Tried {
    /// Each mutant it tested, as the receipt holds it.
    pub(super) mutants: Vec<Mutant>,
    /// Each it left untested when the budget ran out, as `file:line:
    /// mutation`.
    pub(super) untested: Vec<String>,
    /// The name and version of each engine that tested them.
    pub(super) engines: Vec<String>,
    /// How many it tested at once.
    pub(super) jobs: usize,
    /// The shard it tested, of all the mutants of its language.
    pub(super) shard: Option<Sharded>,
    /// Each file it was given that its engine did not mutate, with why.
    pub(super) unproven: Vec<Unproven>,
}

impl Tried {
    /// A run of a shard that left the tester nothing to test.
    pub(super) fn none(shard: Option<Sharded>) -> Tried {
        Tried {
            mutants: Vec::new(),
            untested: Vec::new(),
            engines: Vec::new(),
            jobs: 1,
            shard,
            unproven: Vec::new(),
        }
    }
}

/// A mutation tester of one language.
pub(super) trait Tester {
    /// The language whose code it tests.
    fn language(&self) -> Language;
    /// Test the mutants of the changed lines of `job.files`.
    fn test(&self, job: &Job) -> Result<Tried>;
}

/// A mutant of `file` as the receipt holds it: one no test caught carries
/// what `diff` gives and, when the policy allows it, why.
pub(super) struct Made<'a> {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) mutation: String,
    pub(super) code: String,
    pub(super) result: Tested,
    pub(super) diff: &'a dyn Fn() -> Option<String>,
}

impl Made<'_> {
    pub(super) fn mutant(self, language: Language, policy: &Policy) -> Mutant {
        let unproved = !matches!(self.result, Tested::Caught | Tested::Unviable);
        Mutant {
            allowed: unproved
                .then(|| policy.allowed(&self.file, &self.mutation, &self.code))
                .flatten()
                .map(String::from),
            diff: unproved.then(self.diff).flatten(),
            file: self.file,
            line: self.line,
            mutation: self.mutation,
            language,
            code: self.code,
            result: self.result,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::gate::{parse_policy, Language};
    use crate::core::mutants::Tested;

    use super::Made;

    #[test]
    fn only_a_mutant_no_test_caught_carries_its_diff_and_why_the_policy_allows_it() {
        let policy = parse_policy(
            "[[allow]]\nfile = \"src/a.ts\"\nmutation = \"M: x\"\ncode = \"sha256:c\"\nreason = \"the same either way\"\n",
        )
        .unwrap();
        let made = |result, mutation: &str| {
            Made {
                file: "src/a.ts".into(),
                line: 3,
                mutation: mutation.into(),
                code: "sha256:c".into(),
                result,
                diff: &|| Some("-a\n+b\n".to_string()),
            }
            .mutant(Language::JavaScript, &policy)
        };
        for result in [Tested::Missed, Tested::Timeout, Tested::OutOfMemory] {
            let mutant = made(result, "M: x");
            assert_eq!(mutant.diff.as_deref(), Some("-a\n+b\n"));
            assert_eq!(mutant.allowed.as_deref(), Some("the same either way"));
        }
        for result in [Tested::Caught, Tested::Unviable] {
            let mutant = made(result, "M: x");
            assert_eq!((mutant.diff, mutant.allowed), (None, None));
        }
        let other = made(Tested::Missed, "M: y");
        assert_eq!((other.diff.is_some(), other.allowed), (true, None));
        assert_eq!(
            (other.language, other.line, other.result),
            (Language::JavaScript, 3, Tested::Missed)
        );
    }
}
