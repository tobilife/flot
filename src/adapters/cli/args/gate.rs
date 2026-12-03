//! `flot gate`'s grammar: judging a commit, checking a receipt, and making
//! the key that signs one.

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true)]
pub(in super::super) struct GateArgs {
    /// The revision HEAD's change is judged since, such as `origin/main`.
    /// Without it, the first of the branch `origin/HEAD` names,
    /// `origin/main`, `origin/master`, `main` and `master` that is not
    /// HEAD's commit.
    #[arg(long, value_name = "REV")]
    pub(in super::super) base: Option<String>,
    /// The gate's policy, a TOML file outside the work tree. Without it,
    /// the policy an empty file is.
    #[arg(long, value_name = "PATH")]
    pub(in super::super) policy: Option<PathBuf>,
    /// The directory the receipt and cargo-mutants' output go to, outside
    /// the work tree, empty or not there yet. Without it, a new directory
    /// under `$XDG_STATE_HOME/flot/gate` (`~/.local/state/flot/gate`;
    /// `%LOCALAPPDATA%\flot\gate` on Windows).
    #[arg(long, value_name = "DIR")]
    pub(in super::super) out: Option<PathBuf>,
    /// The key that signs the receipt, outside the work tree. Without it
    /// the receipt says it is unsigned.
    #[arg(long, value_name = "PATH")]
    pub(in super::super) key: Option<PathBuf>,
    #[command(subcommand)]
    pub(in super::super) action: Option<GateAction>,
}

#[derive(Subcommand, Debug)]
pub(in super::super) enum GateAction {
    /// Check a receipt against HEAD here and the policy: exits as the
    /// receipt's verdict when it holds, 4 when it does not.
    Verify {
        receipt: PathBuf,
        /// The policy it was judged by; without it, the policy an empty
        /// file is.
        #[arg(long, value_name = "PATH")]
        policy: Option<PathBuf>,
        /// The public key the receipt must be signed by, `ed25519:<hex>`.
        #[arg(long, value_name = "KEY")]
        trust: Option<String>,
    },
    /// Make a key to sign receipts with at PATH, outside any work tree, and
    /// print its public key.
    Key { path: PathBuf },
}
