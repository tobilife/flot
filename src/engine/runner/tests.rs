//! The runner's tests: a run it refuses, and the runner end to end.

use super::{RunOptions, Runner};
use crate::core::flow::Flow;
use crate::store::{HostSecret, Store};

#[test]
fn zero_jobs_is_refused_before_anything_runs() {
    let dir = tempfile::tempdir().unwrap();
    let flow =
        Flow::parse("[flow]\nname = \"j\"\n\n[[step]]\nid = \"s\"\nrun = \"true\"\n").unwrap();
    let store = Store::open(dir.path(), HostSecret::from_bytes([7; 32])).unwrap();
    let error = Runner::new(&flow, dir.path(), &store)
        .run(&RunOptions {
            jobs: Some(0),
            ..RunOptions::default()
        })
        .unwrap_err();
    assert!(error.to_string().contains("at least 1"), "{error}");
    assert!(store.list_runs().unwrap().is_empty());
}

#[test]
fn runs_at_once_are_each_recorded_and_the_last_recorded_is_latest() {
    let dir = tempfile::tempdir().unwrap();
    let flow =
        Flow::parse("[flow]\nname = \"j\"\n\n[[step]]\nid = \"s\"\nrun = \"true\"\n").unwrap();
    let store = Store::open(dir.path(), HostSecret::from_bytes([7; 32])).unwrap();
    // The same steps, so the same root: only the start tells them apart.
    let ids: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| Runner::new(&flow, dir.path(), &store).run(&RunOptions::default()))
            })
            .collect();
        let runs = runs.into_iter().map(|run| run.join().unwrap().unwrap());
        runs.map(|report| report.manifest.run_id).collect()
    });
    let listed = store.list_runs().unwrap();
    assert_eq!(listed.len(), 6, "{ids:?}");
    assert_eq!(store.resolve_run("latest").unwrap().run_id, listed[0]);
}

/// The runner end to end, pinned: which steps run, what each receipt,
/// manifest and cache entry then holds, byte for byte. Its steps are
/// shell commands, so it runs where `sh` is the shell.
#[cfg(unix)]
mod scenario;

/// A flow in a workspace and a store of its own, for the tests below. They
/// run shell commands too.
#[cfg(unix)]
mod support;

/// Running a step's command: one that cannot start, a stray tolerated, and
/// outputs the store cannot take.
#[cfg(unix)]
mod execution;

/// What a mutation run is given and its report read with.
#[cfg(unix)]
mod mutation;

/// What a step's candidates leave in the workspace and their receipts.
#[cfg(unix)]
mod candidates;

/// What a run counts as spent: its proofs', and against its ceiling.
#[cfg(unix)]
mod spend;

/// What a plan predicts: what is reused, and what each step reads.
#[cfg(unix)]
mod plan;

/// What a run takes from the runs before it.
#[cfg(unix)]
mod earlier;

/// A recorded run checked against the workspace as it is now.
#[cfg(unix)]
mod stale;

/// A mutation run with no change to judge: not run, its claim left to
/// stand.
#[cfg(unix)]
mod unchanged;

/// A mutation run that made no mutant of a change with no source in it:
/// its claim left to stand, named so.
#[cfg(unix)]
mod unmade;
