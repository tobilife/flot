//! Where commands run: what a `(` or `<(` opens and closes, and the
//! directory commands run in past the `cd`s.

use super::super::paths::{joined, lexical};
use super::super::vars::Variables;

/// The absolute directory commands run in, from `here`, where the line
/// starts, past the `cd`s that led to `dirs`: `None` unless that is one
/// directory this reader can name.
pub(super) fn here_at(here: Option<&str>, dirs: &[Option<String>]) -> Option<String> {
    match dirs {
        [Some(dir)] if dir.starts_with('/') => Some(lexical(dir)),
        [Some(dir)] if !dir.starts_with('~') => Some(lexical(&joined(here?, dir))),
        _ => None,
    }
}

/// A command that a `<(..)` in it interrupts, read on once that closes.
pub(super) struct Interrupted {
    pub(super) words: Vec<String>,
    pub(super) redirected: Vec<String>,
    pub(super) input: Option<String>,
    pub(super) from: Option<String>,
    pub(super) piped: bool,
    pub(super) output: Option<String>,
}

/// What a `(` or `<(` opened: the directories and variables to go back to
/// when it closes, and the command a `<(` interrupts.
pub(super) struct Scope {
    pub(super) dirs: Vec<Option<String>>,
    pub(super) vars: Variables,
    pub(super) outer: Option<Interrupted>,
}

/// The file a command reads what a `<(..)` prints from, as the shell
/// names it.
pub(super) const FED: &str = "/dev/fd/63";
