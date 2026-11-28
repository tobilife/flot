//! The commands the guard refuses whatever files they name, and why.

use super::Refused;

/// Why downloaded code piped into an interpreter is refused.
const REMOTE: &str = "it runs code fetched from the network, which no step or receipt records";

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
