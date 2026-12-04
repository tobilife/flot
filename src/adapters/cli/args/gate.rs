//! `flot gate`'s grammar: judging a commit, checking a receipt, making the
//! key that signs one, and printing what a policy allows.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Subcommand};

use crate::core::gate::Shard;

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true)]
#[command(after_help = super::help::GATE_AFTER_HELP)]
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
    /// Test only the shard `k/n` of the change's mutants, `k` counted from
    /// 0, as `0/4`: its receipt is no verdict on the change until `flot
    /// gate merge` merges it with the rest, so it exits 0 once written.
    #[arg(long, value_name = "K/N")]
    pub(in super::super) shard: Option<Shard>,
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
    /// Merge the receipts of every shard of one judgment into one receipt,
    /// its verdict judged anew by the policy, written to `--out`: exits as
    /// that verdict.
    Merge {
        #[arg(required = true)]
        receipts: Vec<PathBuf>,
        /// The policy the shards were judged by; without it, the policy an
        /// empty file is.
        #[arg(long, value_name = "PATH")]
        policy: Option<PathBuf>,
        /// The directory the merged receipt goes to, empty or not there
        /// yet.
        #[arg(long, value_name = "DIR")]
        out: PathBuf,
        /// The key that signs the merged receipt.
        #[arg(long, value_name = "PATH")]
        key: Option<PathBuf>,
        /// The public key each shard's receipt must be signed by,
        /// `ed25519:<hex>`.
        #[arg(long, value_name = "KEY")]
        trust: Option<String>,
    },
    /// Print a receipt for a pull request, not checked against the
    /// repository but refused if it changed since it was written: a comment
    /// in Markdown, or GitHub workflow commands marking each line no test
    /// caught a mutant of.
    #[command(group(ArgGroup::new("format").required(true).args(["markdown", "annotations"])))]
    Report {
        receipt: PathBuf,
        /// A pull request comment, led by `<!-- flot-gate -->`.
        #[arg(long)]
        markdown: bool,
        /// `::error` on each mutant's line, `::notice` where the policy
        /// allows it, `::warning` on each file unproven.
        #[arg(long)]
        annotations: bool,
    },
    /// Print the policy's `[[allow]]` entry that lets a mutant of a receipt
    /// no test caught stand, for a person to add to the policy.
    Allow {
        receipt: PathBuf,
        /// The mutant, as `file:line: mutation`, as the gate names it.
        mutant: String,
        /// Why no test can tell it apart from the code.
        #[arg(long)]
        reason: String,
    },
}
