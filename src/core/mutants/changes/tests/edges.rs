//! The marks of no newline, the counts of a hunk left with no old lines,
//! which of two blocks moves, diffs that are not, and the paths a diff
//! names.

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

#[test]
fn the_hunks_after_one_that_lines_left_out_grow_start_as_much_later() {
    let comments = ["+// c1", "+// c2", "+// c3", "+// c4", "+// c5", "+// c6"];
    let mut lines = vec!["diff --git a/src/a.rs b/src/a.rs", "--- a/src/a.rs"];
    lines.extend([
        "+++ b/src/a.rs",
        "@@ -1,4 +1,10 @@",
        " fn a() {}",
        "-// old",
    ]);
    lines.extend(comments);
    lines.extend([" fn b() {}", "+fn real() {}", " fn c() {}"]);
    lines.extend(["@@ -6,3 +12,4 @@", " fn d() {}", "+fn x() {}"]);
    lines.extend([" fn e() {}", " fn f() {}"]);
    let left = changes(&diff(&lines)).unwrap();
    // Six comment lines added and one deleted are left out, so the old
    // side of the first hunk is five lines longer, and so is the second's
    // start: the hunks neither overlap nor part from the lines they hold.
    let first: Vec<String> = comments
        .iter()
        .map(|line| format!(" {}", &line[1..]))
        .collect();
    let mut kept = vec!["diff --git a/src/a.rs b/src/a.rs", "--- a/src/a.rs"];
    kept.extend(["+++ b/src/a.rs", "@@ -1,9 +1,10 @@", " fn a() {}"]);
    kept.extend(first.iter().map(String::as_str));
    kept.extend([" fn b() {}", "+fn real() {}", " fn c() {}"]);
    kept.extend(["@@ -11,3 +12,4 @@", " fn d() {}", "+fn x() {}"]);
    kept.extend([" fn e() {}", " fn f() {}"]);
    assert_eq!(left, diff(&kept));
}

#[test]
fn each_file_a_diff_changes_is_named_with_lines_or_without() {
    let diff = concat!(
        "diff --git a/src/a.rs b/src/a.rs\n",
        "--- a/src/a.rs\n",
        "+++ b/src/a.rs\n",
        "@@ -1 +1 @@\n",
        "-a\n",
        "+b\n",
        "diff --git a/gone.rs b/gone.rs\n",
        "deleted file mode 100644\n",
        "--- a/gone.rs\n",
        "+++ /dev/null\n",
        "@@ -1 +0,0 @@\n",
        "-gone\n",
        "diff --git a/logo.png b/logo.png\n",
        "index 1111111..2222222 100644\n",
        "Binary files a/logo.png and b/logo.png differ\n",
        "diff --git a/a b/c b/a b/c\n",
        "new file mode 100644\n",
        "index 0000000..e69de29\n",
        "diff --git a/odd b/even\n",
        "index 1111111..2222222 100644\n",
    );
    let changed = |path: &str, deleted, added| Changed {
        path: path.into(),
        deleted,
        added,
    };
    assert_eq!(
        files(diff).unwrap(),
        [
            changed("src/a.rs", false, 1),
            changed("gone.rs", true, 0),
            changed("logo.png", false, 0),
            changed("a b/c", false, 0),
        ]
    );
}
