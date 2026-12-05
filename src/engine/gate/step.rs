//! What the gate tells as it goes: each part of its work as it starts, and
//! how many mutants each engine has tested, for an adapter to show. None of
//! it reaches the receipt.

use std::fmt;
use std::path::PathBuf;

/// A part of the gate's work as it starts, or how far one has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The gate judges `head` since `rev`, which it left at `merge_base`,
    /// in at most `budget_secs`, writing to `out`.
    Started {
        head: String,
        rev: String,
        merge_base: String,
        budget_secs: u64,
        out: PathBuf,
    },
    /// The change holds `mutants` mutants, in `files` files it judges.
    Listed { mutants: usize, files: usize },
    /// The schemata of `mutants` mutants are built.
    Building { mutants: usize },
    /// The tests run unmutated on the schemata.
    Unmutated,
    /// The schemata have tested `done` of `of` mutants, and caught `caught`.
    Schemata {
        done: usize,
        of: usize,
        caught: usize,
    },
    /// cargo-mutants has tested `done` of `of` mutants; before any, it runs
    /// the tests unmutated.
    CargoMutants { done: usize, of: usize },
    /// StrykerJS tests the mutants of `files` files.
    Stryker { files: usize },
    /// mutmut tests the mutants of `files` files.
    Mutmut { files: usize },
    /// gremlins tests the mutants of `files` files.
    Gremlins { files: usize },
    /// PIT tests the mutants of `files` files' classes.
    Pit { files: usize },
    /// `step` still runs, `secs` into the gate.
    Still { step: Box<Step>, secs: u64 },
}

/// Told each step as the gate comes to it, from any of its threads.
pub type Told<'a> = dyn Fn(&Step) + Sync + 'a;

impl Step {
    /// The word a line of it leads with.
    fn tag(&self) -> &'static str {
        match self {
            Step::Started { .. } => "gate",
            Step::Listed { .. } => "diff",
            Step::Building { .. } => "building",
            Step::Unmutated => "baseline",
            Step::Schemata { .. } => "mutants",
            Step::CargoMutants { .. } => "cargo-mutants",
            Step::Stryker { .. } => "stryker",
            Step::Mutmut { .. } => "mutmut",
            Step::Gremlins { .. } => "gremlins",
            Step::Pit { .. } => "pit",
            Step::Still { step, .. } => step.tag(),
        }
    }
}

/// `count` of `noun`, as many as there are.
fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
}

/// The first 12 of a commit's name.
fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Step::Still { step, secs } = self {
            return write!(f, "{step}, {secs} s in");
        }
        write!(f, "{}  ", self.tag())?;
        match self {
            Step::Started {
                head,
                rev,
                merge_base,
                budget_secs,
                out,
            } => write!(
                f,
                "HEAD {} since it left {rev} at {}, budget {budget_secs} s, output {}",
                short(head),
                short(merge_base),
                out.display()
            ),
            Step::Listed { mutants: 0, .. } => write!(f, "no mutant in the change"),
            Step::Listed { mutants, files } => write!(
                f,
                "{} in {}",
                counted(*mutants, "mutant"),
                counted(*files, "file")
            ),
            Step::Building { mutants } => write!(f, "{} as schemata", counted(*mutants, "mutant")),
            Step::Unmutated => write!(f, "the tests run unmutated on the schemata"),
            Step::Schemata { done, of, caught } => {
                write!(f, "{done}/{of} on the schemata, {caught} caught")
            }
            Step::CargoMutants { done: 0, of } => {
                write!(f, "{}, the tests unmutated first", counted(*of, "mutant"))
            }
            Step::CargoMutants { done, of } => write!(f, "{done}/{of}"),
            Step::Stryker { files } | Step::Mutmut { files } | Step::Gremlins { files } => write!(
                f,
                "the mutants of {}, the tests unmutated first",
                counted(*files, "file")
            ),
            Step::Pit { files } => write!(
                f,
                "the mutants of the classes of {}, the tests unmutated first",
                counted(*files, "file")
            ),
            Step::Still { .. } => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Step;

    #[test]
    fn the_first_step_says_where_head_left_the_base() {
        let started = Step::Started {
            head: "c0f66b89390d1111".into(),
            rev: "main".into(),
            merge_base: "230a34d0e8932222".into(),
            budget_secs: 3600,
            out: "/out".into(),
        };
        assert_eq!(
            started.to_string(),
            "gate  HEAD c0f66b89390d since it left main at 230a34d0e893, budget 3600 s, output /out"
        );
        assert_eq!(
            Step::Stryker { files: 2 }.to_string(),
            "stryker  the mutants of 2 files, the tests unmutated first"
        );
        assert_eq!(
            Step::Mutmut { files: 1 }.to_string(),
            "mutmut  the mutants of 1 file, the tests unmutated first"
        );
        assert_eq!(
            Step::Gremlins { files: 3 }.to_string(),
            "gremlins  the mutants of 3 files, the tests unmutated first"
        );
        assert_eq!(
            Step::Pit { files: 1 }.to_string(),
            "pit  the mutants of the classes of 1 file, the tests unmutated first"
        );
    }
}
