//! The call the judge is given: the files it names and the command lines
//! it runs, each in the language it is read in.

use std::path::PathBuf;

/// The language a command line is read in.
#[derive(Clone, Copy)]
pub enum Shell {
    Posix,
    PowerShell,
}

/// What one tool call would change: files it names, and command lines with
/// the directory they run in and their shell; and the files it only reads,
/// which are judged for the secrets among them.
#[derive(Default)]
pub struct Call {
    pub targets: Vec<PathBuf>,
    pub commands: Vec<(PathBuf, String, Shell)>,
    pub named: Vec<PathBuf>,
    /// What an edit writes: the file, the text it replaces (none for the
    /// whole file) and the text it puts there.
    pub edits: Vec<(PathBuf, Option<String>, String)>,
}

impl Call {
    /// Whether it changes nothing it names: it names no file it may change
    /// and runs no command, though it may read.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty() && self.commands.is_empty()
    }
}
