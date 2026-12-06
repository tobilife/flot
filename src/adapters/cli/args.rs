//! The command line's grammar: each command, its arguments and the help
//! text clap prints for them.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

mod actions;
mod gate;
mod guard;
mod help;

pub(super) use actions::{KeyAction, Progress, TrustAction};
pub(super) use gate::{GateAction, GateArgs};
pub(super) use guard::GuardArgs;
pub(super) use help::parse;

#[derive(Parser, Debug)]
#[command(
    name = "flot",
    version,
    about = "Do the tests catch the change? `flot gate` checks, with a receipt; a flow's steps emit receipts, and every claim needs proof.",
    after_help = help::AFTER_HELP
)]
pub(super) struct Cli {
    /// Flow file to use, relative to the current directory. Without it, the
    /// nearest flot.toml here or above is used. The store sits beside the flow.
    #[arg(long, short = 'f', global = true)]
    pub(super) file: Option<PathBuf>,
    /// Machine-readable output.
    #[arg(long, global = true)]
    pub(super) json: bool,
    #[command(subcommand)]
    pub(super) command: Command,
}

#[derive(Subcommand, Debug)]
pub(super) enum Command {
    /// Write a starter flot.toml.
    Init {
        /// Overwrite an existing flow file.
        #[arg(long)]
        force: bool,
    },
    /// Show what would run or be reused, and which claims lack proof.
    Plan {
        /// Only this step and the steps it needs.
        #[arg(long, value_name = "STEP")]
        only: Option<String>,
        /// Ignore cached receipts: every step runs.
        #[arg(long)]
        force: bool,
        /// Check proofs against this git revision.
        #[arg(long, value_name = "REV")]
        proofs_from: Option<String>,
    },
    /// Execute the flow and record receipts.
    Run {
        /// Only this step and the steps it needs. The run is then partial,
        /// and exits 2 rather than 0 when they all pass.
        #[arg(long, value_name = "STEP")]
        only: Option<String>,
        /// Ignore cached receipts: every step runs.
        #[arg(long)]
        force: bool,
        /// Run up to this many steps at once, overriding the flow's
        /// `max_parallel`. Independent steps only; dependencies still wait.
        #[arg(long, short = 'j', value_parser = clap::value_parser!(u32).range(1..))]
        jobs: Option<u32>,
        /// Stop starting new steps once executed steps have reported this many
        /// dollars through $FLOT_METRICS. Overrides the flow's `max_cost_usd`.
        #[arg(long, value_name = "USD", allow_negative_numbers = true)]
        max_cost: Option<f64>,
        /// Sign the recorded run with the host key (see `flot key init`),
        /// whatever its verdict. The key is checked before anything runs.
        #[arg(long)]
        sign: bool,
        /// Check every proof against this git revision, such as origin/main:
        /// a claim whose proof differs there stays unverified. Overrides the
        /// flow's `proofs_from`.
        #[arg(long, value_name = "REV")]
        proofs_from: Option<String>,
        /// Show the steps on stderr as they run: `live` redraws the running
        /// steps below their output, `plain` prints one line per event, `off`
        /// prints nothing. `auto` is live on a terminal, plain elsewhere.
        #[arg(long, value_enum, value_name = "WHEN", default_value_t = Progress::Auto)]
        progress: Progress,
    },
    /// Check what this setup relies on.
    ///
    /// It checks the flow, proofs held to a revision, the store kept out of
    /// git, keys, trust, the sandbox, and agent settings that would switch
    /// the guard off. Exits 1 when one fails. Changes nothing.
    Doctor,
    /// Say whether a change would touch the flow's proofs.
    ///
    /// It names the paths whose change would touch the flow's proofs or
    /// decide whether they are checked, and those whose reading would hand
    /// out the signing key, and exits 2 when there is one. With --command,
    /// it reads a shell command line (a PowerShell one with --powershell);
    /// with --hook, a Claude Code PreToolUse payload on stdin, answering
    /// with a denial on stdout and noting it in the store for the next run
    /// to record.
    Guard(GuardArgs),
    /// Summarize a recorded run.
    Show {
        #[arg(default_value = "latest")]
        run: String,
    },
    /// Say why a recorded run did not pass.
    ///
    /// For each step that did not hold, it says what kept it from holding
    /// and the command to read next. Proofs are held to the flow's
    /// `proofs_from`, as `verify` holds them.
    Explain {
        /// Only this step, whether it held or not. Alone, one that names no
        /// step of the latest run is read as a run.
        step: Option<String>,
        #[arg(default_value = "latest")]
        run: String,
    },
    /// Re-authenticate a recorded run against the store.
    Verify {
        #[arg(default_value = "latest")]
        run: String,
        /// Also hold the run's proofs to this git revision, such as
        /// origin/main; exits 2 when one differs. Overrides the flow's
        /// `proofs_from`.
        #[arg(long, value_name = "REV")]
        proofs_from: Option<String>,
        /// Print a Markdown report of the run and this check, for a pull
        /// request comment or a CI job summary.
        #[arg(long)]
        markdown: bool,
    },
    /// Sign a run executed here with the host key (see `flot key init`).
    Sign {
        #[arg(default_value = "latest")]
        run: String,
    },
    /// Compare two runs step by step.
    ///
    /// By default it compares the latest run with the one before it.
    Diff {
        #[arg(default_value = "latest~1")]
        left: String,
        #[arg(default_value = "latest")]
        right: String,
    },
    /// Print one receipt as JSON.
    Receipt { receipt_id: String },
    /// Write a stored object, such as a step's complete output, to stdout.
    Cat { object: String },
    /// Print the complete output of one step of a run.
    ///
    /// By default it prints what the step printed on stdout; an option names
    /// another stream. Without a step, it names the steps of the latest run.
    Log {
        step: Option<String>,
        #[arg(default_value = "latest")]
        run: String,
        /// The step's stderr instead of its stdout.
        #[arg(long)]
        stderr: bool,
        /// What the step's proof printed (stdout and stderr together) instead.
        #[arg(long, conflicts_with = "stderr")]
        proof: bool,
        /// What the step's proof printed with its `held` files as the
        /// revision has them.
        #[arg(long, conflicts_with_all = ["stderr", "proof"])]
        held: bool,
        /// What the step's mutation tester printed.
        #[arg(long, conflicts_with_all = ["stderr", "proof", "held"])]
        mutants: bool,
        /// Another candidate the run executed, instead of the one it kept.
        #[arg(long, value_name = "NAME")]
        candidate: Option<String>,
        /// An earlier attempt, numbered from 1, instead of the last.
        #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
        attempt: Option<u32>,
    },
    /// Write a run's receipts and output objects to one portable file.
    Bundle {
        #[arg(default_value = "latest")]
        run: String,
        /// Destination file. Defaults to `<run-id>.flotbundle.json`.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
        /// Sign the run with the host key (see `flot key init`).
        #[arg(long)]
        sign: bool,
        /// Share the run even if it carries credential-shaped tokens, which
        /// are otherwise refused.
        #[arg(long)]
        allow_secrets: bool,
    },
    /// Authenticate a bundle and absorb it into this store.
    Import {
        path: PathBuf,
        /// Refuse the bundle unless a signer on the trust list signed it.
        #[arg(long)]
        require_trusted: bool,
    },
    /// Put a run on a git remote, in the ref refs/flot/runs.
    ///
    /// The run goes beside the runs already there. Branches and the working
    /// tree are not touched.
    Push {
        #[arg(default_value = "latest")]
        run: String,
        /// The git remote: a name such as origin, or a URL.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Sign the run with the host key first.
        #[arg(long)]
        sign: bool,
        /// Share the run even if it carries credential-shaped tokens, which
        /// are otherwise refused.
        #[arg(long)]
        allow_secrets: bool,
    },
    /// Import this flow's runs from a git remote's refs/flot/runs.
    ///
    /// Only the runs this store does not hold yet are imported.
    Pull {
        /// The git remote: a name such as origin, or a URL.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Refuse every bundle a signer on the trust list did not sign.
        #[arg(long)]
        require_trusted: bool,
    },
    /// Judge HEAD's change by whether its tests catch the mutants of it.
    ///
    /// The change is HEAD's since a base. Needs no flow. Exits 0 PASS, 1
    /// FAIL, 2 UNPROVEN, 3 ERROR.
    Gate(Box<GateArgs>),
    /// Manage the host signing key.
    Key {
        #[command(subcommand)]
        action: KeyAction,
    },
    /// Manage which signers this store believes.
    Trust {
        #[command(subcommand)]
        action: TrustAction,
    },
    /// Serve the same contract over MCP on stdio.
    Mcp,
    /// Drop receipts and objects that no recorded run references.
    Gc {
        /// Report what would be removed without deleting anything.
        #[arg(long)]
        dry_run: bool,
    },
    /// List recorded runs, newest first.
    Runs {
        /// How many of the newest runs to list.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Find text in what recorded runs printed, claimed and noted.
    ///
    /// Runs are searched newest first. The match is literal and ignores
    /// case.
    Search {
        query: String,
        /// How many of the newest runs to search.
        #[arg(long, default_value_t = 50)]
        runs: usize,
        /// Stop after this many hits.
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Name the steps and proofs whose results differ on the same inputs.
    ///
    /// Only runs executed here are read. Exits 2 when there is one.
    Flaky {
        /// How many of the newest runs to read.
        #[arg(long, default_value_t = 50)]
        runs: usize,
    },
}
