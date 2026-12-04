//! The start a run's manifest records, kept after the run before it.

use super::after_the_run_before;

#[test]
fn a_run_starts_after_the_one_recorded_before_it() {
    assert_eq!(after_the_run_before(500, 900, None), (500, None));
    assert_eq!(after_the_run_before(500, 900, Some(499)), (500, None));
    let (start, note) = after_the_run_before(500, 500, Some(500));
    assert_eq!(start, 501);
    assert!(note.unwrap().contains("this host's clock read no later than the start of the newest run recorded here (0 ms earlier)"));
    let (start, note) = after_the_run_before(300, 400, Some(1000));
    assert_eq!(start, 1001);
    assert!(note.unwrap().contains("(700 ms earlier)"));
}

/// A run that started later but was recorded first is no clock set back:
/// the clock reads past its start by the time this run is recorded.
#[test]
fn a_run_overtaken_by_a_later_one_says_so_and_not_that_the_clock_was_set_back() {
    let (start, note) = after_the_run_before(500, 2000, Some(800));
    assert_eq!(start, 801);
    let note = note.unwrap();
    assert!(
        note.starts_with("a run started 300 ms after this one and was recorded before it; the start is recorded 1 ms after that run's"),
        "{note}"
    );
    assert!(!note.contains("clock"), "{note}");
}
