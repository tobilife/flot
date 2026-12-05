//! What the gate concludes of a change: whether its tests caught every
//! mutant of it, let one through, or could show nothing.

use serde::{Deserialize, Serialize};

use crate::core::mutants::Tested;
use crate::core::words::counted;

use super::{Language, Mutant, Policy, Scope};

/// The gate's verdict. It shows how well the tests catch a change to the
/// changed code, not that the code is right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Verdict {
    /// The tests caught every mutant of the changed code, and every changed
    /// code file had one.
    Pass,
    /// A mutant of the changed code survived the tests, or timed out where
    /// the policy does not allow it.
    Fail,
    /// Nothing shows the tests catch a change: no mutant was made of it,
    /// none built, or a changed file is one no mutant can prove.
    Unproven,
    /// The gate could not judge: the tree was not committed, a build or the
    /// tests failed unmutated, or flot failed.
    Error,
}

impl Verdict {
    /// The exit code a command line gives it.
    pub fn exit_code(self) -> u8 {
        match self {
            Verdict::Pass => 0,
            Verdict::Fail => 1,
            Verdict::Unproven => 2,
            Verdict::Error => 3,
        }
    }
}

/// The verdict on `mutants`, tested of the files `scope` judges, and on
/// `untested` more made of them that the policy's budget left untested,
/// with each reason it is not a pass. A mutant that timed out or ran out of
/// memory fails it unless the policy allows timeouts; one the policy
/// allows fails it never, nor counts as caught. A mutant no test caught
/// fails it however many are untested: it is a change the tests miss.
pub fn judge(
    mutants: &[Mutant],
    untested: usize,
    scope: &Scope,
    policy: &Policy,
) -> (Verdict, Vec<String>) {
    let count = |tested: Tested| {
        mutants
            .iter()
            .filter(|m| m.result == tested && m.allowed.is_none())
            .count()
    };
    let (caught, missed, unviable) = (
        count(Tested::Caught),
        count(Tested::Missed),
        count(Tested::Unviable),
    );
    let unfinished = count(Tested::Timeout) + count(Tested::OutOfMemory);
    let mut failed = Vec::new();
    if missed > 0 {
        failed.push(format!(
            "{missed} of {} no test catches",
            counted(mutants.len(), "mutant")
        ));
    }
    if unfinished > 0 && !policy.allow_timeouts {
        failed.push(format!(
            "{} whose tests timed out or ran out of memory, which no test caught; the policy does not allow them",
            counted(unfinished, "mutant")
        ));
    }
    // How many the budget left untested, which a FAIL says as well.
    let budget = (untested > 0).then(|| {
        format!(
            "tested {} of {} within the budget of {} s, the policy's `budget_secs`; {untested} untested",
            mutants.len(),
            counted(mutants.len() + untested, "mutant"),
            policy.budget_secs
        )
    });
    if !failed.is_empty() {
        failed.extend(budget);
        return (Verdict::Fail, failed);
    }
    let mut unproven = Vec::new();
    if !scope.unproven.is_empty() {
        let paths: Vec<&str> = scope.unproven.iter().map(|u| u.path.as_str()).collect();
        unproven.push(format!(
            "{} no mutant can prove: {}",
            counted(paths.len(), "changed file"),
            paths.join(", ")
        ));
    }
    if let Some(budget) = budget {
        unproven.push(budget);
    } else if caught == 0 {
        unproven.extend(if !mutants.is_empty() && unviable == mutants.len() {
            Some(match unviable {
                1 => "the one mutant made of the change did not build, so it was not tested"
                    .to_string(),
                _ => format!(
                    "none of the {unviable} mutants made of the change built, so none was tested"
                ),
            })
        } else if !mutants.is_empty() {
            Some("the tests caught no mutant of the change".to_string())
        } else if !scope.judged.is_empty() {
            Some("the changed lines hold no code the mutation testers mutate".to_string())
        } else if !scope.deleted.is_empty() && scope.left_out.is_empty() {
            Some("the change only deletes code; no mutant shows the tests catch a deletion".to_string())
        } else if !scope.left_out.is_empty() {
            Some("the change only moves code, or changes comments, layout or tests, so no mutant was made of it".to_string())
        } else {
            unjudged(scope)
        });
    }
    if unproven.is_empty() {
        (Verdict::Pass, Vec::new())
    } else {
        (Verdict::Unproven, unproven)
    }
}

/// Why no mutant was made of a change with no file the gate judges: the
/// policy leaves its Rust out of `rust.code`, its JavaScript or
/// TypeScript out of `js.code`, or excludes its code, or no code changed.
/// None when its files no mutant can prove are why.
fn unjudged(scope: &Scope) -> Option<String> {
    let outside = |language: Language| -> Vec<&String> {
        scope
            .other
            .iter()
            .filter(|path| Language::of(path) == Some(language))
            .collect()
    };
    let excluded: Vec<&String> = scope.excluded.iter().collect();
    let why: Vec<String> = [
        (outside(Language::Rust), "outside rust.code"),
        (outside(Language::JavaScript), "outside js.code"),
        (outside(Language::Python), "outside python.code"),
        (outside(Language::Go), "outside go.code"),
        (outside(Language::Java), "outside java.code"),
        (excluded, "excluded"),
    ]
    .into_iter()
    .filter_map(|(paths, why)| {
        let (first, rest) = paths.split_first()?;
        Some(match rest.len() {
            0 => format!("{first} is {why}"),
            more => format!("{first} and {more} more are {why}"),
        })
    })
    .collect();
    if !why.is_empty() {
        Some(format!(
            "no changed file is code the policy judges: {}",
            why.join("; ")
        ))
    } else if scope.unproven.is_empty() {
        Some("no code changed since the base".to_string())
    } else {
        None
    }
}
