//! The code and the scripts a command runs: code read again, scripts
//! handed back for the caller to read.

use crate::core::reading::{Reading, Runner, Script, Unread, BUILT, SPELLED};

use super::super::read::read_in;
use super::super::vars::Variables;
use super::super::Origin;

/// Why a command whose code is built when the line runs is not seen.
const BUILT_CODE: &str =
    "what it runs is built when the command runs, so flot cannot read it before it runs";

/// A command whose code is built when the line runs, as `program $(..)`.
pub(super) fn built(program: &str) -> Reading {
    Reading {
        unread: vec![Unread {
            shape: format!("{program} $(..)"),
            why: BUILT_CODE.to_string(),
        }],
        ..Reading::default()
    }
}

/// What `program` runs of `code`, a string it reads as commands: the code
/// read again, `depth` strings deep, with `vars` the variables it sees,
/// where `origin` says. A
/// part of it some other program prints is as unknown as a variable that
/// is not set; code spelled by a program that makes text is not read.
pub(super) fn code_of(
    program: &str,
    code: &str,
    depth: usize,
    vars: &Variables,
    origin: &Origin,
) -> Reading {
    if code.contains(SPELLED) {
        built(program)
    } else {
        read_in(code, depth + 1, vars, origin)
    }
}

/// The script `program` runs at `path`, for the caller to read. A path a
/// program that makes text spells is refused; one built from what any
/// other program prints is not seen, as one a variable names that this
/// reader does not know is not found.
pub(super) fn script_of(program: &str, path: &str, runner: Runner, depth: usize) -> Reading {
    if path.contains(SPELLED) {
        return built(program);
    }
    if path.contains(BUILT) {
        return Reading::default();
    }
    Reading {
        scripts: vec![Script {
            path: path.to_string(),
            named: path.to_string(),
            sourced: matches!(program, "." | "source"),
            dir: String::new(),
            runner,
            depth,
            text: None,
        }],
        ..Reading::default()
    }
}
