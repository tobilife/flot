//! Tests of running one command: what it reads, prints and exits with, and
//! the helpers the exec tests share.

use std::collections::BTreeMap;
use std::path::Path;

use super::*;

mod output;
mod strays;

pub(super) const CAP: usize = 1 << 20;

pub(super) fn env() -> BTreeMap<String, String> {
    BTreeMap::new()
}

pub(super) fn run(command: &str) -> Outcome {
    run_command(
        command,
        Path::new("."),
        &env(),
        Duration::from_secs(10),
        CAP,
        &StopSignal::default(),
    )
    .unwrap()
}

#[test]
fn captures_stdout_and_exit_code() {
    let outcome = run("printf 'hi'");
    assert_eq!(outcome.stdout, b"hi");
    assert_eq!(outcome.exit_code, Some(0));
    assert!(outcome.succeeded());
}

#[test]
fn captures_stderr_separately_from_stdout() {
    let outcome = run("printf 'out'; printf 'err' >&2");
    assert_eq!(outcome.stdout, b"out");
    assert_eq!(outcome.stderr, b"err");
}

#[test]
fn reports_nonzero_exit_without_claiming_success() {
    let outcome = run("exit 3");
    assert_eq!(outcome.exit_code, Some(3));
    assert!(!outcome.succeeded());
}

#[test]
fn declared_environment_reaches_the_command() {
    let mut env = env();
    env.insert("FLOT_TEST_VALUE".into(), "present".into());
    let outcome = run_command(
        "printf '%s' \"$FLOT_TEST_VALUE\"",
        Path::new("."),
        &env,
        Duration::from_secs(10),
        CAP,
        &StopSignal::default(),
    )
    .unwrap();
    assert_eq!(outcome.stdout, b"present");
}

#[test]
fn runs_in_the_requested_directory() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("marker"), "x").unwrap();
    let outcome = run_command(
        "ls",
        dir.path(),
        &env(),
        Duration::from_secs(10),
        CAP,
        &StopSignal::default(),
    )
    .unwrap();
    assert_eq!(String::from_utf8_lossy(&outcome.stdout).trim(), "marker");
}

#[test]
fn a_step_over_its_budget_is_stopped_and_marked_timed_out() {
    let outcome = run_command(
        "sleep 30",
        Path::new("."),
        &env(),
        Duration::from_millis(150),
        CAP,
        &StopSignal::default(),
    )
    .unwrap();
    assert!(outcome.timed_out);
    assert!(!outcome.succeeded());
    assert!(outcome.duration_ms < 10_000, "{}ms", outcome.duration_ms);
}

#[test]
fn a_failing_line_fails_a_multi_line_command() {
    let outcome = run("false\necho after");
    assert_eq!(outcome.exit_code, Some(1));
    assert!(outcome.stdout.is_empty(), "the script stops at the failure");
    // Conditions remain the author's to handle.
    assert!(run("false || true\necho ok").succeeded());
}

#[test]
fn a_part_of_a_run_stops_with_it_and_stops_alone() {
    let run = StopSignal::default();
    let (part, other) = (run.part(), run.part());
    let within = part.part();
    part.stop();
    assert!(part.is_set() && within.is_set());
    assert!(!run.is_set() && !other.is_set());
    run.stop();
    assert!(other.is_set());
}

// Windows has no signals: a killed process exits with whatever code its
// killer chose.
#[cfg(unix)]
#[test]
fn a_signal_death_is_reported_as_a_signal() {
    let outcome = run("kill -9 $$");
    assert_eq!(outcome.exit_code, None);
    assert_eq!(outcome.signal, Some(9));
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_past_its_memory_fails_to_allocate_and_its_children_are_held_too() {
    let held = |command: &str| {
        run_confined(
            command,
            Path::new("."),
            &env(),
            Limits {
                timeout: Duration::from_secs(10),
                max_output_bytes: CAP,
                memory: Some(64 << 20),
            },
            &StopSignal::default(),
            None,
            None,
        )
        .unwrap()
    };
    let limit = held("sh -c 'ulimit -d'");
    assert_eq!(String::from_utf8_lossy(&limit.stdout).trim(), "65536");
    let small =
        held("awk 'BEGIN { s = \"x\"; for (i = 0; i < 20; i++) s = s s; print length(s) }'");
    assert_eq!(
        (small.exit_code, small.stdout),
        (Some(0), b"1048576\n".to_vec())
    );
    // Doubling a string without end: held, it fails at once, not at 10s.
    let runaway = held("awk 'BEGIN { s = \"x\"; while (1) s = s s }'");
    assert!(!runaway.timed_out, "{runaway:?}");
    assert_ne!(runaway.exit_code, Some(0), "{runaway:?}");
}
