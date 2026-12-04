//! The commands the guard refuses whatever files they name, and why.

use super::Refused;

/// Why downloaded code piped into an interpreter is refused.
const REMOTE: &str = "it runs code fetched from the network, which no step or receipt records";

/// Why adding cargo-mutants' `skip` attribute is refused.
const HIDES: &str = "it adds `#[mutants::skip]`, which hides code from the mutants: the gate cannot judge a file with it, and a flow's mutants step makes no mutant of that code";

/// What to do instead of hiding code from the mutants.
const UNHIDDEN: &str = ". Write a test that fails on the mutant instead, or ask the user to allow it in the gate's policy";

/// What a `flot` command the guard leaves to the user does.
const VERB: &str = "changes whose evidence counts";

impl Refused {
    pub(super) fn remote(shape: String) -> Self {
        Refused {
            why: REMOTE.to_string(),
            said: format!("`{shape}` is refused: {REMOTE}"),
            instead: ". Download the file, read it, and run it as its own command, or ask the user",
            shape,
        }
    }

    pub(super) fn verb(shape: String) -> Self {
        Refused {
            why: format!("it {VERB}; ask the user to run it"),
            said: format!("`{shape}` {VERB}"),
            instead: "; ask the user to run it",
            shape,
        }
    }

    /// An edit of `file` that hides code from the mutants.
    pub(super) fn hides_by_edit(file: &str) -> Self {
        Refused {
            why: HIDES.to_string(),
            said: format!("the change to {file} is refused: {HIDES}"),
            instead: UNHIDDEN,
            shape: file.to_string(),
        }
    }

    /// A command line that hides code from the mutants.
    pub(super) fn hides_by_command(shape: &str) -> Self {
        Refused {
            why: HIDES.to_string(),
            said: format!("`{shape}` is refused: {HIDES}"),
            instead: UNHIDDEN,
            shape: shape.to_string(),
        }
    }

    /// A command whose code the guard cannot read, and why.
    pub(super) fn unread(shape: String, why: String) -> Self {
        Refused {
            said: format!("`{shape}` is refused: {why}"),
            why,
            instead: ". Run what it would run as a command of its own, or ask the user",
            shape,
        }
    }

    /// A whole-tree git command git cannot say the files of.
    pub(super) fn unknowable(shape: String, error: &anyhow::Error) -> Self {
        let why = format!(
            "git cannot say which files it would change ({error:#}), so it may change a protected one"
        );
        Refused {
            said: format!("`{shape}` is refused: {why}"),
            why,
            instead: "; ask the user to run it",
            shape,
        }
    }
}
