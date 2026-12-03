//! A package named from its id, and what a run of tests shows.

use super::trace::{failed, failed_line};
use super::work::package;
use crate::engine::exec::Outcome;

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
