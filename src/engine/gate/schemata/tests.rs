//! A package named from its id, and what a run of tests shows.

use super::trace::{failed, failed_line, timeout};
use super::work::package;
use super::{caught, locked, Fast};
use crate::core::gate::parse_policy;
use crate::engine::exec::{Outcome, StopSignal};

#[test]
fn a_package_is_named_from_its_id_as_cargo_spells_it() {
    assert_eq!(package("path+file:///a/b/gated#0.1.0"), "gated");
    assert_eq!(package("path+file:///a/b/dir#gated@0.1.0"), "gated");
    assert_eq!(package("registry+https://x/y#serde@1.0.0"), "serde");
}

#[test]
fn a_run_shows_a_test_failed_only_when_libtest_says_so_and_it_exited_in_time() {
    let ran = |code: Option<i32>, stdout: &str| Outcome {
        exit_code: code,
        signal: None,
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
        timed_out: false,
        interrupted: false,
        output_overflow: false,
        strays_stopped: false,
        output_detached: false,
        escaped: Vec::new(),
        started_at_ms: 0,
        duration_ms: 0,
    };
    let said = "running 1 test\ntest a ... FAILED\n\ntest result: FAILED. 0 passed; 1 failed\n";
    assert!(failed(&ran(Some(101), said)));
    assert!(!failed(&ran(Some(0), said)));
    assert!(!failed(&ran(None, said)));
    assert!(!failed(&ran(Some(101), "thread 'main' panicked\n")));
    for flag in 0..3 {
        let mut stopped = ran(Some(101), said);
        *[
            &mut stopped.timed_out,
            &mut stopped.interrupted,
            &mut stopped.output_overflow,
        ][flag] = true;
        assert!(!failed(&stopped));
    }
    // Only both halves of the message say memory ran out.
    for half in ["memory allocation of 8", "8 bytes failed"] {
        assert!(failed(&ran(Some(101), &format!("{said}{half}\n"))));
    }
    let starved = format!("{said}memory allocation of 8 bytes failed\n");
    assert!(!failed(&ran(Some(101), &starved)));
    let mut on_stderr = ran(Some(101), said);
    on_stderr.stderr = b"memory allocation of 8 bytes failed\n".to_vec();
    assert!(!failed(&on_stderr));
}

#[test]
fn a_line_says_a_test_failed_only_as_libtest_says_it_of_one_of_the_tests() {
    let tests = ["a::b".to_string()].into();
    assert!(failed_line(b"test a::b ... FAILED", &tests));
    assert!(!failed_line(b"test a::b ... ok", &tests));
    assert!(!failed_line(b"test a::c ... FAILED", &tests));
    assert!(!failed_line(b"  test a::b ... FAILED", &tests));
}

#[test]
fn the_schemata_are_not_used_when_the_policy_passes_cargo_arguments_or_no_mutant_is_in_a_function()
{
    let outside = tempfile::tempdir().unwrap();
    let mutant = |function: bool| -> crate::core::mutants::CargoMutant {
        let span =
            serde_json::json!({"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 2}});
        serde_json::from_value(serde_json::json!({
            "name": "src/lib.rs:1:1: m",
            "file": "src/lib.rs",
            "span": span,
            "function": function.then(|| serde_json::json!({"span": span})),
            "replacement": "0",
        }))
        .unwrap()
    };
    let tried = |test_args: &str, function: bool| {
        let policy = parse_policy(&format!("[rust]\ntest_args = {test_args}")).unwrap();
        let fast = Fast {
            policy: &policy,
            cache: &outside.path().join("cache"),
            jobs: 1,
            memory: 1 << 30,
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
            stop: &Default::default(),
            tell: &|_| {},
        };
        let mut notes = Vec::new();
        // Not a git work tree: used, it fails.
        let caught = caught(
            &outside.path().join("none"),
            &fast,
            &[mutant(function)],
            &mut notes,
        );
        caught
            .map(|caught| (caught.mutants.len(), notes.len()))
            .map_err(|_| ())
    };
    assert_eq!(tried(r#"["--release"]"#, true), Ok((0, 1)));
    assert_eq!(tried(r#"["--", "--skip", "x"]"#, false), Ok((0, 1)));
    assert_eq!(tried(r#"["--", "--skip", "x"]"#, true), Err(()));
    assert_eq!(tried("[]", true), Err(()));
}

#[test]
fn a_mutant_may_run_five_times_as_long_as_its_tests_did_and_20_s_at_least_unless_the_policy_says() {
    let secs = std::time::Duration::from_secs;
    assert_eq!(timeout(None, secs(1)), secs(20));
    assert_eq!(timeout(None, secs(5)), secs(25));
    assert_eq!(timeout(None, secs(10)), secs(50));
    assert_eq!(timeout(Some(3), secs(10)), secs(3));
}

#[test]
fn the_cache_another_gate_holds_is_waited_for_until_the_budget_or_a_stop() {
    let outside = tempfile::tempdir().unwrap();
    let path = outside.path().join("lock");
    let open = || std::fs::File::create(&path).unwrap();
    let held = open();
    held.lock().unwrap();
    let policy = parse_policy("").unwrap();
    let (stop, going) = (StopSignal::default(), StopSignal::default());
    let waited = |millis: u64, stop: &StopSignal| {
        let fast = Fast {
            policy: &policy,
            cache: outside.path(),
            jobs: 1,
            memory: 1 << 30,
            deadline: std::time::Instant::now() + std::time::Duration::from_millis(millis),
            stop,
            tell: &|_| {},
        };
        locked(&open(), &fast).map_err(|error| error.to_string())
    };
    let ran_out = "the gate's budget ran out while another gate of this work tree held its cache";
    assert_eq!(waited(300, &stop), Err(ran_out.into()));
    stop.stop();
    assert_eq!(waited(60_000, &stop), Err("the gate was stopped".into()));
    // Let go, it is taken. A child another test forks in the meantime
    // holds the lock until it execs, so this waits a little for that.
    drop(held);
    assert_eq!(waited(10_000, &going), Ok(()));
}
