use super::*;

/// What `cargo mutants --list` printed of the shell split, cut to three
/// files.
const LISTED: &str = "\
src/core/shell/lex/tokens.rs:17:5: replace tokens -> Vec<Token> with vec![]
src/core/shell/lex/quoted.rs:110:16: replace += with -= in double_quoted
src/core/shell/lex/tokens.rs:148:13: delete match arm '\\n' in tokens
src/core/shell/read.rs:31:14: replace > with >= in read_in

src/core/shell/lex/tokens.rs:219:13: delete match arm '>' in tokens
";

#[test]
fn a_listing_comes_to_its_mutants_by_file_each_as_long_as_the_proof() {
    let estimate = estimate(LISTED, Duration::from_millis(40_500), 2);
    assert_eq!(estimate.mutants, 5);
    // 5 at 40.5s, 2 at a time: 101.25s, rounded up.
    assert_eq!(estimate.secs, 102);
    assert_eq!(
        estimate.files,
        [
            ("src/core/shell/lex/tokens.rs".to_string(), 3),
            ("src/core/shell/lex/quoted.rs".to_string(), 1),
            ("src/core/shell/read.rs".to_string(), 1),
        ]
    );
    assert_eq!(super::estimate(LISTED, Duration::from_secs(10), 1).secs, 50);
    assert_eq!(super::estimate(LISTED, Duration::from_secs(10), 0).secs, 50);
    assert_eq!(super::estimate(LISTED, Duration::from_millis(1), 3).secs, 1);
    let none = super::estimate("\n \n", Duration::from_secs(60), 4);
    assert_eq!((none.mutants, none.secs, none.files.len()), (0, 0, 0));
    let unplaced = super::estimate("a mutant\n", Duration::from_secs(1), 1);
    assert_eq!(unplaced.files, [("a mutant".to_string(), 1)]);
}

#[test]
fn a_run_within_its_budget_is_started() {
    let each = Duration::from_secs(40);
    let estimate = estimate(LISTED, each, 2);
    assert_eq!(estimate.secs, 100);
    assert_eq!(past_budget(&estimate, 100, each, 2, None), None);
    assert_eq!(past_budget(&estimate, 1200, each, 2, Some((10, 2))), None);
}

#[test]
fn a_run_past_its_budget_says_what_it_would_take_where_and_what_to_do() {
    let each = Duration::from_millis(39_200);
    let estimate = estimate(LISTED, each, 2);
    let told = past_budget(&estimate, 97, each, 2, Some((5722, 2597))).unwrap();
    assert_eq!(
        told,
        "the mutation run would take about 1m 38s, past its budget of 1m 37s, so no mutant was tested: 5 mutants, 2 at a time, 39s each as the proof took; most are in src/core/shell/lex/tokens.rs 60%, src/core/shell/lex/quoted.rs 20%, src/core/shell/read.rs 20%; of the 5722 lines the change adds and deletes, 2597 are left out as moves, comments, layout or tests; test fewer at once (`cargo mutants --shard k/n` or `--file`), split the change, or raise the step's budget"
    );
    assert!(told.contains("tokens.rs 60%"), "{told}");
    let told = past_budget(&estimate, 60, each, 2, None).unwrap();
    assert!(told.contains("past its budget of 1m, so"), "{told}");
    let quick = Duration::from_millis(1_250);
    let told = past_budget(&super::estimate(LISTED, quick, 1), 1, quick, 1, None).unwrap();
    assert!(told.contains("5 mutants, 1 at a time, 1.2s each"), "{told}");
    assert!(told.ends_with("src/core/shell/read.rs 20%; test fewer at once (`cargo mutants --shard k/n` or `--file`), split the change, or raise the step's budget"), "{told}");
}

#[test]
fn a_span_reads_as_a_person_says_it() {
    for (secs, said) in [
        (0, "0s"),
        (45, "45s"),
        (60, "1m"),
        (200, "3m 20s"),
        (3600, "1h 0m"),
        (7_680, "2h 8m"),
        (7_699, "2h 8m"),
    ] {
        assert_eq!(span(secs), said);
    }
}

#[test]
fn what_only_moves_is_counted_of_the_lines_a_diff_changes() {
    let block = "fn moved() -> u32 {\n    4_000_000_000\n}\n";
    let deleted: String = block.lines().map(|line| format!("-{line}\n")).collect();
    let added: String = block.lines().map(|line| format!("+{line}\n")).collect();
    let whole = format!(
        "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,4 +1,2 @@\n+mod b;\n{deleted} fn keep() {{}}\n\
         diff --git a/src/b.rs b/src/b.rs\n--- a/src/b.rs\n+++ b/src/b.rs\n@@ -0,0 +1,3 @@\n{added}"
    );
    let changes = crate::core::mutants::changes(&whole).unwrap();
    assert_eq!(moved(&whole, &changes), (7, 6));
    assert_eq!(moved(&whole, &whole), (7, 0));
    assert_eq!(moved("", &whole), (0, 0));
}

#[test]
fn the_lines_a_diff_changes_leave_out_its_file_names() {
    let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n-a\n+b\n c\n+--d\n-++e\n";
    assert_eq!(changed_lines(diff), 4);
    assert_eq!(changed_lines(""), 0);
}
