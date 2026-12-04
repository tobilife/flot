//! End-to-end behavior through the real binary: the contract a user sees.

#[path = "cli/always.rs"]
mod always;
#[path = "cli/anchoring.rs"]
mod anchoring;
#[path = "cli/attempts.rs"]
mod attempts;
#[path = "cli/baseline.rs"]
mod baseline;
#[path = "cli/bundles.rs"]
mod bundles;
#[path = "cli/cache.rs"]
mod cache;
#[path = "cli/candidates.rs"]
mod candidates;
#[path = "cli/changes.rs"]
mod changes;
#[path = "cli/copies.rs"]
mod copies;
#[path = "cli/cost.rs"]
mod cost;
#[path = "cli/declared.rs"]
mod declared;
#[path = "cli/doctor.rs"]
mod doctor;
#[path = "cli/explain.rs"]
mod explain;
#[path = "cli/fails_before.rs"]
mod fails_before;
#[path = "cli/flaky.rs"]
mod flaky;
#[path = "cli/guard.rs"]
mod guard;
#[path = "cli/held.rs"]
mod held;
#[path = "cli/init.rs"]
mod init;
#[path = "cli/keying.rs"]
mod keying;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "cli/lifeline.rs"]
mod lifeline;
#[path = "cli/log.rs"]
mod log;
#[path = "cli/markdown.rs"]
mod markdown;
#[path = "cli/mcp.rs"]
mod mcp;
#[path = "cli/mutants.rs"]
mod mutants;
#[path = "cli/outputs.rs"]
mod outputs;
#[path = "cli/parallel.rs"]
mod parallel;
#[path = "cli/plan.rs"]
mod plan;
#[path = "cli/processes.rs"]
mod processes;
#[path = "cli/programs.rs"]
mod programs;
#[path = "cli/progress.rs"]
mod progress;
#[path = "cli/proofs.rs"]
mod proofs;
#[path = "cli/report.rs"]
mod report;
#[path = "cli/requests.rs"]
mod requests;
#[path = "cli/run.rs"]
mod run;
#[path = "cli/sandbox.rs"]
mod sandbox;
#[path = "cli/sharing.rs"]
mod sharing;
#[path = "cli/signing.rs"]
mod signing;
#[path = "cli/store.rs"]
mod store;
#[path = "cli/support.rs"]
mod support;
#[path = "cli/trust.rs"]
mod trust;
#[path = "cli/verify.rs"]
mod verify;
