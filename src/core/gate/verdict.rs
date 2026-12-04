//! What the gate concludes of a change: whether its tests caught every
//! mutant of it, let one through, or could show nothing.

use serde::{Deserialize, Serialize};

use crate::core::mutants::Tested;

use super::{Mutant, Scope};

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

/// The verdict on `mutants`, tested of the files `scope` judges, with
/// each reason it is not a pass. A mutant that timed out or ran out of
/// memory fails it unless `allow_timeouts`; one the policy allows fails it
/// never, nor counts as caught.
pub fn judge(mutants: &[Mutant], scope: &Scope, allow_timeouts: bool) -> (Verdict, Vec<String>) {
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
            "{missed} of {} mutants no test catches",
            mutants.len()
        ));
    }
    if unfinished > 0 && !allow_timeouts {
        failed.push(format!(
            "{unfinished} mutants whose tests timed out or ran out of memory, which no test caught; the policy does not allow them"
        ));
    }
    if !failed.is_empty() {
        return (Verdict::Fail, failed);
    }
    let mut unproven = Vec::new();
    if !scope.unproven.is_empty() {
        let paths: Vec<&str> = scope.unproven.iter().map(|u| u.path.as_str()).collect();
        unproven.push(format!(
            "{} changed files no mutant can prove: {}",
            paths.len(),
            paths.join(", ")
        ));
    }
    if caught == 0 {
        unproven.push(if !mutants.is_empty() && unviable == mutants.len() {
            format!("none of the {unviable} mutants made of the change built, so none was tested")
        } else if !mutants.is_empty() {
            "the tests caught no mutant of the change".to_string()
        } else if !scope.judged.is_empty() {
            "the changed lines hold no code cargo-mutants mutates".to_string()
        } else if !scope.deleted.is_empty() && scope.left_out.is_empty() {
            "the change only deletes code; no mutant shows the tests catch a deletion".to_string()
        } else if !scope.left_out.is_empty() {
            "the change only moves code, or changes comments, layout or tests, so no mutant was made of it".to_string()
        } else {
            "no code changed since the base".to_string()
        });
    }
    if unproven.is_empty() {
        (Verdict::Pass, Vec::new())
    } else {
        (Verdict::Unproven, unproven)
    }
}
