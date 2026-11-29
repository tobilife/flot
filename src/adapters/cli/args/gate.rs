//! `flot gate`'s grammar: judging a commit, checking a receipt, and making
//! the key that signs one.

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub(in super::super) struct GateArgs {
    /// The revision HEAD's change is judged since, such as `origin/main`.
    #[arg(long, value_name = "REV", required = true)]
    pub(in super::super) base: Option<String>,
    /// The gate's policy, a TOML file outside the work tree.
    #[arg(long, value_name = "PATH", required = true)]
    pub(in super::super) policy: Option<PathBuf>,
    /// The directory the receipt and cargo-mutants' output go to, outside
    /// the work tree, empty or not there yet.
    #[arg(long, value_name = "DIR", required = true)]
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
        #[arg(long, value_name = "PATH")]
        policy: PathBuf,
        /// The public key the receipt must be signed by, `ed25519:<hex>`.
        #[arg(long, value_name = "KEY")]
        trust: Option<String>,
    },
    /// Make a key to sign receipts with at PATH, outside any work tree, and
    /// print its public key.
    Key { path: PathBuf },
}
