//! What a shell command line visibly does to files, read without running it.
//!
//! This is not a shell. It splits a command the way `sh` would split words,
//! quotes, comments and operators, and recognises literal shapes: a
//! redirection into a file; a program that changes the files it is given
//! (`rm`, `sed -i`, `tee`, `git checkout --`, `curl -o`, `tar -x`, ...),
//! also behind reserved words such as `if` or `!` and wrappers such as
//! `sudo`, `timeout` or `xargs`; code handed to a shell as a string
//! (`eval`, `sh -c`, `$(..)`, a here-document or an `echo` piped into
//! `sh`), read again; and code fetched from the network piped into an
//! interpreter. A `cd` moves the relative paths after it, and a variable
//! the line sets (`f=x; rm $f`, `for f in x`) is put in where it is used
//! after. Code given to an interpreter (`python3 -c`, `node -e`, a
//! here-document piped into `perl`) and the script files a shell or an
//! interpreter runs are handed back for the caller to look into: this
//! module never reads the disk. A command whose code or program is built
//! when the line runs (`sh -c "$(..)"`) is named as one no reading can
//! know. A command that writes some other way, through a program that does
//! it on its own or a variable set before the line, is not seen. Seeing
//! less is the point: what is reported is a write the command line itself
//! names.

mod command;
mod lex;
mod paths;
mod read;
mod run;
mod substitution;
mod tables;
mod vars;
mod writers;

pub use crate::core::reading::{
    shown, Code, Command, Reading, Runner, Script, Unread, BUILT, MKTEMP, SPELLED,
};
pub(crate) use paths::{joined, located};
pub use read::read_at;

// `run.rs` calls PowerShell's reader as `super::powershell`.
use crate::core::powershell;

use run::{changed, Input};
use vars::Variables;

/// What one simple command of `words` changes and runs, `depth` strings
/// deep.
pub(crate) fn changed_by(words: &[String], depth: usize) -> Reading {
    changed(
        words,
        Input::Unknown,
        depth,
        &Variables::default(),
        &Origin::default(),
    )
}

/// Read `command` for the writes and downloads it names.
pub fn read(command: &str) -> Reading {
    read_at(command, 0, &Origin::default())
}

/// Where code is read: what `pwd` prints where it starts and, for a script
/// read from the disk, what `$0` and `$BASH_SOURCE` are in it.
#[derive(Debug, Clone, Default)]
pub struct Origin {
    /// The absolute directory the code starts in.
    pub dir: Option<String>,
    /// `$0`: the script the shell runs, as its command named it.
    pub zero: Option<String>,
    /// `$BASH_SOURCE`: the file the code is read from, as named.
    pub source: Option<String>,
}

#[cfg(test)]
mod tests;
