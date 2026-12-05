//! What changes no code a mutant could tell: comments, layout and tests,
//! left out; and code changes, left as they were.

use super::*;

/// A diff of one file at `path`: one hunk, `old` lines deleted for `new`
/// ones between a line before and one after.
fn edit(path: &str, old: &[&str], new: &[&str]) -> String {
    let mut lines = vec![
        format!("diff --git a/{path} b/{path}"),
        format!("--- a/{path}"),
        format!("+++ b/{path}"),
        format!("@@ -1,{} +1,{} @@", old.len() + 2, new.len() + 2),
        "fn before() {}".replace("fn", " fn"),
    ];
    lines.extend(old.iter().map(|line| format!("-{line}")));
    lines.extend(new.iter().map(|line| format!("+{line}")));
    lines.push(" fn after() {}".into());
    diff(&lines.iter().map(String::as_str).collect::<Vec<_>>())
}

/// What is left of `edit` at `path`.
fn left(path: &str, old: &[&str], new: &[&str]) -> String {
    changes(&edit(path, old, new)).unwrap()
}

#[test]
fn a_change_only_to_comments_leaves_nothing_to_mutate() {
    for (old, new) in [
        (&[][..], &["// Why the next line is as it is."][..]),
        (&["/// Doubled."], &["/// Doubled, then one more."]),
        (&["//! The module.", "    // gone"], &[]),
        (&["    // one", "fn a() {}"], &["fn a() {}", "    // two"]),
    ] {
        assert_eq!(left("src/a.rs", old, new), "", "{old:?} {new:?}");
    }
}

#[test]
fn a_change_only_to_layout_leaves_nothing_to_mutate() {
    for (old, new) in [
        // rustfmt reflowing a call and its indentation.
        (
            &["    let total = parts.iter().map(|part| part.len()).sum::<usize>();"][..],
            &[
                "    let total = parts",
                "        .iter()",
                "        .map(|part| part.len())",
                "        .sum::<usize>();",
            ][..],
        ),
        (
            &["fn a(x: u8) {", "x", "}"],
            &["    fn a(x: u8) {", "        x", "    }"],
        ),
        (&["", "", "fn a() {}"], &["fn a() {}  "]),
        (&["if a && b {"], &["if a", "    && b", "{"]),
        (&["f(x - -1);"], &["f(x -", "  -1);"]),
        (&["f (x);"], &["f(x);"]),
        (&["return", "x;"], &["return x;"]),
        (&["x - 1"], &["x-1"]),
        // A quote escaped in a string does not end it.
        (&["say(\"a\\\" b\",  1);"], &["say(\"a\\\" b\", 1);"]),
        // A string's own spaces kept, its line split elsewhere.
        (
            &["say(\"a  b\", 1);"],
            &["say(", "    \"a  b\",", "    1);"],
        ),
    ] {
        assert_eq!(left("src/a.rs", old, new), "", "{old:?} {new:?}");
    }
}

#[test]
fn a_change_to_tests_leaves_nothing_to_mutate() {
    for path in [
        "tests/cli.rs",
        "tests/cli/mutants.rs",
        "src/core/shell/tests.rs",
        "src/core/shell/lex/tests/quotes.rs",
        "pkg/lexer_test.go",
        "web/__tests__/app.js",
        "web/app.test.ts",
        "web/app.spec.js",
        "lib/test_app.py",
    ] {
        assert_eq!(left(path, &["assert!(a);"], &["assert!(b);"]), "", "{path}");
    }
}

#[test]
fn a_file_only_named_like_a_test_is_code() {
    for path in [
        "src/attest.rs",
        "src/contest/a.rs",
        "src/testing/a.rs",
        "src/spec/a.rs",
        "lib/latest.py",
        "web/app.specs.ts",
        "pkg/testdata.go",
    ] {
        assert_ne!(left(path, &["assert!(a);"], &["assert!(b);"]), "", "{path}");
    }
}

proptest::proptest! {
    /// A change to code is left out as a test's only when its path says
    /// so, with `test` or `.spec.` in it: no other file is taken for one.
    #[test]
    fn only_a_path_that_says_test_is_left_out_as_one(
        dirs in proptest::collection::vec("[a-z_]{1,8}", 0..4),
        stem in "[a-z_.]{1,10}",
        extension in proptest::sample::select(vec!["rs", "py", "go", "java", "ts", "js"]),
    ) {
        let path = [dirs.join("/"), format!("{stem}.{extension}")]
            .iter()
            .filter(|part| !part.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("/");
        proptest::prop_assume!(!path.contains("test") && !path.contains(".spec."));
        proptest::prop_assert_ne!(left(&path, &["assert!(a);"], &["assert!(b);"]), "");
    }
}

#[test]
fn a_change_to_code_is_left_as_it_was() {
    for (path, old, new) in [
        ("src/a.rs", &[][..], &["mod b;"][..]),
        (
            "src/a.rs",
            &["use crate::core::shell::read;"],
            &["use super::read;"],
        ),
        ("src/a.rs", &["fn read() {}"], &["pub(super) fn read() {}"]),
        (
            "src/a.rs",
            &["fn read(at: usize) {}"],
            &["fn read(at: &mut usize) {}"],
        ),
        ("src/a.rs", &["    x += 1; // one"], &["    x += 2; // two"]),
        (
            "src/a.rs",
            &["    // one", "    x += 1;"],
            &["    // one", "    x -= 1;"],
        ),
        // Space in a string, between tokens, or in a raw string tells.
        ("src/a.rs", &["say(\"a b\");"], &["say(\"a  b\");"]),
        ("src/a.rs", &["let ab = 1;"], &["let a b = 1;"]),
        ("src/a.rs", &["r#\"a b\"#"], &["r#\"a  b\"#"]),
        (
            "src/a.rs",
            &["let s = r\"\\\";  1"],
            &["let s = r\"\\\"; 1"],
        ),
        ("src/a.rs", &["say(\"a\\\" b\");"], &["say(\"a\\\"  b\");"]),
        (
            "src/a.rs",
            &["let q = '\"'; let s = \"a b\";"],
            &["let q = '\"'; let s = \"a  b\";"],
        ),
        // A string open past the lines changed: what is in it is unknown.
        ("src/a.rs", &["    a b"], &["    a  b\""]),
        ("src/a.rs", &["\"a", "b\""], &["\"a", "  b\""]),
        // A comment in a string is not one, and a tuple's comma tells.
        ("src/a.rs", &["\"x", "// y\""], &["\"x", "// z\""]),
        ("src/a.rs", &["(a)"], &["(a,)"]),
        ("src/a.rs", &["x - -1"], &["x --1"]),
        ("src/a.rs", &["a & &b"], &["a && b"]),
        // Where layout means something, or is not known to mean nothing.
        ("lib/app.py", &["if a:", "    b()"], &["if a:", "b()"]),
        ("Makefile", &["\tcc a.c"], &["    cc a.c"]),
        ("web/a.js", &["return x;"], &["return", "x;"]),
        ("src/a.c", &["#define A 1"], &["#define A", "1"]),
        ("README", &["a  b"], &["a b"]),
    ] {
        let edited = edit(path, old, new);
        assert_eq!(changes(&edited).unwrap(), edited, "{path} {old:?} {new:?}");
    }
}

#[test]
fn of_a_hunk_only_what_changes_code_is_left() {
    let mixed = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,5 +1,8 @@",
        " fn a() {",
        "+    // Count it.",
        "     let x = 1;",
        "-    x + 1",
        "+    x + 2",
        " }",
        "-fn b() { a() }",
        "+fn b() {",
        "+    a()",
        "+}",
    ]);
    let left = changes(&mixed).unwrap();
    assert_eq!(edits(&left), ["-    x + 1", "+    x + 2"]);
    assert!(left.contains("\n@@ -1,8 +1,8 @@\n"), "{left}");
    assert_in_tree(&left, &mixed);
}

#[test]
fn a_comment_beside_a_move_goes_with_it() {
    let block = "fn moved() -> u32 { 4_000_000_000 }";
    let moved = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,2 +1,2 @@",
        " fn keep() {}",
        &format!("-{block}"),
        "+// The moved function is in b.rs.",
        "diff --git a/src/b.rs b/src/b.rs",
        "--- a/src/b.rs",
        "+++ b/src/b.rs",
        "@@ -0,0 +1 @@",
        &format!("+{block}"),
    ]);
    assert_eq!(changes(&moved).unwrap(), "");
}

#[test]
fn a_blank_line_moves_with_its_block_where_layout_is_not_known_to_mean_nothing() {
    let block = ["", "def moved():", "    return 4_000_000_000"];
    let mut lines = vec![
        "diff --git a/lib/a.py b/lib/a.py",
        "--- a/lib/a.py",
        "+++ b/lib/a.py",
        "@@ -1,4 +1 @@",
        " keep = 1",
    ];
    let deleted: Vec<String> = block.iter().map(|line| format!("-{line}")).collect();
    let added: Vec<String> = block.iter().map(|line| format!("+{line}")).collect();
    lines.extend(deleted.iter().map(String::as_str));
    lines.extend([
        "diff --git a/lib/b.py b/lib/b.py",
        "--- a/lib/b.py",
        "+++ b/lib/b.py",
        "@@ -0,0 +1,2 @@",
    ]);
    // The blank line before it in a.py is not in b.py.
    lines.extend(added[1..].iter().map(String::as_str));
    assert_eq!(changes(&diff(&lines)).unwrap(), "");
}
