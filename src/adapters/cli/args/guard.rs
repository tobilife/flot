//! `flot guard`'s grammar: the paths, a command line, a Claude Code hook
//! payload, or transcripts to judge.

use std::path::PathBuf;

use clap::Args;

#[derive(Args, Debug)]
pub(in super::super) struct GuardArgs {
    /// The files or directories to judge.
    pub(in super::super) paths: Vec<PathBuf>,
    /// Also read a shell command line for the files it writes, the
    /// scripts and interpreter code it runs, what it reads of the
    /// signing key, and downloaded code piped into an interpreter.
    #[arg(long)]
    pub(in super::super) command: Option<String>,
    /// Read --command as PowerShell, as the hook reads Claude Code's
    /// PowerShell tool.
    #[arg(long, requires = "command")]
    pub(in super::super) powershell: bool,
    /// Answer the Claude Code PreToolUse payload on stdin: deny a call the
    /// guard refuses, or one it cannot judge where a flow is, and note the
    /// denial for the next run to record.
    #[arg(long)]
    pub(in super::super) hook: bool,
    /// Judge every edit and shell command in Claude Code transcripts
    /// (the PATHS, files or directories; by default ~/.claude/projects)
    /// as the hook would now, and list what it would refuse. Exits 2
    /// when it finds no transcript or can judge no call.
    #[arg(long, conflicts_with_all = ["command", "hook"])]
    pub(in super::super) replay: bool,
}
