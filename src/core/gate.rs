//! The gate: whether the tests of a commit catch the mutants its language's
//! mutation tester makes of what it changed since a base, by a policy the orchestrator
//! owns, with a receipt that binds the verdict to the commits, tree, diff
//! and policy. It shows how well the tests catch a change, not that the
//! code is right.

mod language;
mod policy;
mod projects;
mod ranges;
mod receipt;
pub mod schemata;
mod scope;
mod shard;
mod verdict;

pub use language::Language;
pub use policy::{parse as parse_policy, Go, Java, Js, Policy, Python, BUDGET_SECS};
pub use projects::{
    ancestors, in_project, installed_at, project_of, Package, JS_LOCKFILES, PY_LOCKFILES,
    PY_PROJECT,
};
pub use ranges::ranges;
pub use receipt::{Base, Envelope, Head, Mutant, Receipt, Signature, Signed, Unsigned, SCHEMA};
pub use scope::{hides_mutants, scope, skips, Scope, Unproven};
pub use shard::{combined, merge, planned_digest, runs_of, Runs, Shard, Sharded};
pub use verdict::{judge, Verdict};

#[cfg(test)]
mod tests;
