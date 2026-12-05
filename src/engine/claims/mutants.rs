//! The mutants hold: a verified claim stands only when no mutant the allow
//! list does not allow survives its proof.

use crate::core::gate::Language;
use crate::core::mutants::Survivor;
use crate::core::receipt::{ClaimRecord, ClaimStatus, Mutated};

use super::Proof;

/// What testing a step's proof against mutants came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mutation {
    /// The mutation tester could not be run.
    Unchecked(String),
    /// It was not started: its mutants would take past its budget, as this
    /// says.
    PastBudget(String),
    /// It was not started: no file the step reads changed since `commit`,
    /// so there is no change for a mutant to judge. `output_digest` is of
    /// the empty output it did not print.
    Unchanged {
        command: String,
        commit: String,
        output_digest: String,
    },
    /// It ran `command`, with `commit` as `$FLOT_PROOFS_FROM`, ending as
    /// `run` says.
    Ran {
        command: String,
        commit: Option<String>,
        run: Proof,
        /// Digest of the report it wrote, when it wrote one.
        report_digest: Option<String>,
        /// The report, judged against the allow list, or why it could not
        /// be read.
        judged: Result<Box<Judged>, String>,
        /// Files the verdict judged that the run changed.
        changed: Vec<String>,
        /// The files the step reads that changed since `commit`; none
        /// without one.
        read: Option<Vec<String>>,
    },
}

/// A complete report, its survivors split by the allow list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judged {
    pub caught: u32,
    pub untested: u32,
    pub survived: Vec<Survivor>,
    pub allowed: Vec<Survivor>,
    pub timed_out: Vec<Survivor>,
    pub out_of_memory: Vec<Survivor>,
    /// Code files changed only where no mutant can be made, as the report
    /// tells them apart.
    pub left_out: Option<Vec<String>>,
}

/// Hold the claims verified so far to the mutants of the work: one whose
/// proof let a mutant survive that no entry of the allow list allows stays
/// unverified, since the proof cannot tell that change from the work. So
/// does one whose mutants could not all be tested, one with a mutant whose
/// tests did not end or ran out of memory unless `allow_timeouts`, and one
/// of whose mutants the proof caught none: no mutant made, or none that
/// built, shows nothing of the tests. With no change to judge, a claim
/// stands, its record and a limitation saying no mutant was made. Other
/// claims are left as they are.
pub fn hold_mutants(
    step_id: &str,
    claims: Vec<ClaimRecord>,
    mutation: Mutation,
    allow_timeouts: bool,
    limitations: &mut Vec<String>,
) -> Vec<ClaimRecord> {
    let read = format!("read `flot log {step_id} --mutants`");
    let (mutated, reason) = match mutation {
        Mutation::Unchecked(error) => (
            None,
            Some(format!(
                "could not test the proof against mutants ({error})"
            )),
        ),
        Mutation::PastBudget(told) => (None, Some(told)),
        Mutation::Unchanged {
            command,
            commit,
            output_digest,
        } => {
            limitations.push(format!(
                "no mutant was made: no file the step reads changed since {}, so its claims stand on the proof alone",
                &commit[..commit.len().min(12)]
            ));
            (
                Some(Mutated {
                    command,
                    commit: Some(commit),
                    exit_code: None,
                    output_digest,
                    report_digest: None,
                    caught: 0,
                    untested: 0,
                    survived: Vec::new(),
                    allowed: Vec::new(),
                    timed_out: Vec::new(),
                    out_of_memory: Vec::new(),
                    unchanged: true,
                }),
                None,
            )
        }
        Mutation::Ran {
            command,
            commit,
            run,
            report_digest,
            judged,
            changed,
            read: reads,
        } => {
            let reason = if run.timed_out {
                Some(format!("the mutation run timed out; {read}"))
            } else if run.exit_code.is_none() {
                Some(format!("the mutation run was stopped; {read}"))
            } else if !changed.is_empty() {
                Some(format!(
                    "the mutation run changed {}, which the verdict judged",
                    changed.join(", ")
                ))
            } else {
                match &judged {
                    Err(error) => Some(format!(
                        "the mutation report shows nothing: {error}; {read}"
                    )),
                    Ok(judged) if judged.survived.is_empty() => unfinished(judged, allow_timeouts)
                        .or_else(|| {
                            match nothing_to_judge(judged, reads.as_deref(), commit.as_deref()) {
                                Some(said) => {
                                    limitations.push(said);
                                    None
                                }
                                None => none_caught(judged, commit.as_deref()),
                            }
                        }),
                    Ok(judged) => {
                        let count = judged.survived.len();
                        let named: Vec<String> = judged
                            .survived
                            .iter()
                            .take(3)
                            .map(|survivor| {
                                format!(
                                    "{}:{}: {}",
                                    survivor.file, survivor.line, survivor.mutation
                                )
                            })
                            .collect();
                        Some(format!(
                            "{count} {} the proof: {}{}; `flot show` names each as the allow list does",
                            if count == 1 { "mutant survived" } else { "mutants survived" },
                            named.join("; "),
                            if count > 3 {
                                format!("; and {} more", count - 3)
                            } else {
                                String::new()
                            }
                        ))
                    }
                }
            };
            let judged = judged.map(|judged| *judged).unwrap_or_default();
            (
                Some(Mutated {
                    command,
                    commit,
                    exit_code: run.exit_code,
                    output_digest: run.output_digest,
                    report_digest,
                    caught: judged.caught,
                    untested: judged.untested,
                    survived: judged.survived,
                    allowed: judged.allowed,
                    timed_out: judged.timed_out,
                    out_of_memory: judged.out_of_memory,
                    unchanged: false,
                }),
                reason,
            )
        }
    };
    if let Some(reason) = &reason {
        limitations.push(format!("{reason}; claims stay unverified"));
    }
    claims
        .into_iter()
        .map(|claim| {
            if claim.status != ClaimStatus::Verified {
                return claim;
            }
            match &reason {
                None => ClaimRecord {
                    mutants: mutated.clone(),
                    ..claim
                },
                Some(reason) => ClaimRecord {
                    status: ClaimStatus::Unverified,
                    reason: Some(reason.clone()),
                    mutants: mutated.clone(),
                    ..claim
                },
            }
        })
        .collect()
}

/// Why `judged` does not hold for the mutants whose tests did not end or
/// ran out of memory: no test caught them, unless `allowed`.
fn unfinished(judged: &Judged, allowed: bool) -> Option<String> {
    if allowed || (judged.timed_out.is_empty() && judged.out_of_memory.is_empty()) {
        return None;
    }
    let (timed_out, out_of_memory) = (judged.timed_out.len(), judged.out_of_memory.len());
    let named: Vec<String> = judged
        .timed_out
        .iter()
        .chain(&judged.out_of_memory)
        .take(3)
        .map(|mutant| format!("{}:{}: {}", mutant.file, mutant.line, mutant.mutation))
        .collect();
    Some(format!(
        "{timed_out} timed out and {out_of_memory} ran out of memory, which no test caught: {}; `allow_timeouts = true` in the step's `[step.mutants]` lets them stand",
        named.join("; ")
    ))
}

/// The limitation when no mutant was made and there was nothing for one
/// to judge, as when no file the step reads changed since `commit`: no
/// file it reads that changed is source code, such as a change only to a
/// version, a lock file or docs, or the report tells the code changed
/// only in moved lines, comments, layout or tests. A change to source that
/// made no mutant, of which the report tells nothing more, still proves
/// nothing.
fn nothing_to_judge(
    judged: &Judged,
    read: Option<&[String]>,
    commit: Option<&str>,
) -> Option<String> {
    let (read, commit) = (read?, commit?);
    if judged.caught + judged.untested > 0 {
        return None;
    }
    let since = &commit[..commit.len().min(12)];
    let named = |files: &[String]| {
        let shown: Vec<&str> = files.iter().take(3).map(String::as_str).collect();
        match files.len() {
            n if n > 3 => format!("{} and {} more", shown.join(", "), n - 3),
            _ => shown.join(", "),
        }
    };
    let how = match &judged.left_out {
        Some(left_out) => format!(
            "the code that changed since {since} ({}) changed only in moved lines, comments, layout or tests",
            named(left_out)
        ),
        None if !read.is_empty() && !read.iter().any(|path| Language::of(path).is_some()) => {
            format!(
                "of the files the step reads, only {} changed since {since}, none of them source code",
                named(read)
            )
        }
        None => return None,
    };
    Some(format!(
        "no mutant was made: {how}, so its claims stand on the proof alone"
    ))
}

/// Why `judged` does not hold when the proof caught no mutant: none was
/// made of the change since `commit`, or none of those made built.
fn none_caught(judged: &Judged, commit: Option<&str>) -> Option<String> {
    if judged.caught > 0 {
        return None;
    }
    let since = commit.map_or(String::new(), |commit| {
        format!(" since {}", &commit[..commit.len().min(12)])
    });
    Some(if judged.untested > 0 {
        format!(
            "the proof caught no mutant of the change{since}: all {} made did not build, so nothing shows the tests catch a change to it",
            judged.untested
        )
    } else {
        format!(
            "no mutant was made of the change{since}, such as one only to comments, layout, tests or moved code, so nothing shows the tests catch a change to it"
        )
    })
}
