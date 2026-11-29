//! The marks of no newline, the counts of a hunk left with no old lines,
//! which of two blocks moves, and diffs that are not.

use super::*;

#[test]
fn a_mark_of_no_newline_goes_with_its_line() {
    let moved = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,2 +1 @@",
        " fn keep() {}",
        "-fn moved() -> u32 { 4_000_000_000 }",
        "\\ No newline at end of file",
        "diff --git a/src/b.rs b/src/b.rs",
        "--- a/src/b.rs",
        "+++ b/src/b.rs",
        "@@ -1 +1,2 @@",
        "-fn b() {}",
        "+fn b() -> u8 { 1 }",
        "+fn moved() -> u32 { 4_000_000_000 }",
        "\\ No newline at end of file",
    ]);
    let left = changes(&moved).unwrap();
    assert_eq!(edits(&left), ["-fn b() {}", "+fn b() -> u8 { 1 }"]);
    assert!(
        left.ends_with(" fn moved() -> u32 { 4_000_000_000 }\n\\ No newline at end of file\n"),
        "{left}"
    );
    assert!(!left.contains("src/a.rs"), "{left}");
    assert_in_tree(&left, &moved);
}

#[test]
fn a_diff_that_is_not_one_is_refused() {
    assert_eq!(changes("").unwrap(), "");
    for broken in [
        "+fn a() {}\n",
        "diff --git a/x b/x\n@@ -1 +1 @@\n",
        "diff --git a/x b/x\n@@ -1 +1 @@\n+a\n+b\n",
        "diff --git a/x b/x\n@@ -1,x +1 @@\n a\n",
        "diff --git a/x b/x\n@@ +1 -1 @@\n a\n",
        "diff --git a/x b/x\n@@ -1 +1,2 @@\n a\n b\n",
        "diff --git a/x b/x\n@@ -1,2 +1 @@\n a\n b\n",
        "diff --git a/x b/x\n@@ -1 +1,2 @@\n-a\n-b\n",
    ] {
        assert!(changes(broken).is_err(), "{broken:?}");
    }
}

#[test]
fn a_hunk_left_with_no_old_lines_starts_at_the_line_before() {
    let moved = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -5 +5 @@ fn keep() {}",
        "-fn moved() -> u32 { 4_000_000_000 }",
        "\\ No newline at end of file",
        "+fn changed(x: u32) -> u32 { x + 1 }",
        "diff --git a/src/b.rs b/src/b.rs",
        "--- a/src/b.rs",
        "+++ b/src/b.rs",
        "@@ -1,0 +2 @@",
        "+fn moved() -> u32 { 4_000_000_000 }",
    ]);
    let left = changes(&moved).unwrap();
    // The mark of no newline went with its deleted line.
    assert_eq!(
        left,
        diff(&[
            "diff --git a/src/a.rs b/src/a.rs",
            "--- a/src/a.rs",
            "+++ b/src/a.rs",
            "@@ -4,0 +5,1 @@ fn keep() {}",
            "+fn changed(x: u32) -> u32 { x + 1 }",
        ])
    );
}

#[test]
fn of_two_blocks_it_could_be_the_one_deleted_first_moves() {
    let block = "fn moved() -> u32 { 4_000_000_000 }";
    let deleted = |file: &str| {
        [
            format!("diff --git a/{file} b/{file}"),
            format!("--- a/{file}"),
            format!("+++ b/{file}"),
            "@@ -1 +0,0 @@".to_string(),
            format!("-{block}"),
        ]
    };
    let mut lines: Vec<String> = deleted("src/a.rs")
        .into_iter()
        .chain(deleted("src/c.rs"))
        .collect();
    lines.extend(
        [
            "diff --git a/src/b.rs b/src/b.rs",
            "--- a/src/b.rs",
            "+++ b/src/b.rs",
            "@@ -0,0 +1 @@",
        ]
        .map(String::from),
    );
    lines.push(format!("+{block}"));
    let left = changes(&diff(&lines.iter().map(String::as_str).collect::<Vec<_>>())).unwrap();
    assert!(
        !left.contains("src/a.rs") && left.contains("+++ b/src/c.rs"),
        "{left}"
    );
    assert_eq!(edits(&left), [format!("-{block}")]);
}
