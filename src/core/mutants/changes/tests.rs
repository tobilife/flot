use super::*;

mod edges;
mod inert;
mod slide;

/// A diff of `lines`, each ended by a newline.
fn diff(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// The lines `diff` adds and deletes, without their file headers.
fn edits(diff: &str) -> Vec<&str> {
    diff.lines()
        .filter(|line| {
            (line.starts_with('+') || line.starts_with('-'))
                && !line.starts_with("+++ ")
                && !line.starts_with("--- ")
        })
        .collect()
}

/// What `diff` says the new files hold, by file and line: what a mutation
/// tester checks against the tree.
fn new_side(diff: &str) -> Vec<(String, usize, String)> {
    let mut lines = Vec::new();
    for patch in parse(diff).unwrap() {
        let file = patch.header.iter().find(|line| line.starts_with("+++ "));
        let file = file.unwrap().trim_end().to_string();
        for hunk in patch.hunks {
            let new = hunk
                .lines
                .iter()
                .filter(|line| !line.starts_with(['-', '\\']));
            for (step, line) in new.enumerate() {
                lines.push((file.clone(), hunk.new_start + step, line[1..].to_string()));
            }
        }
    }
    lines
}

/// Each line `left` says a new file holds is one `diff` says it holds:
/// the new side still matches the tree.
fn assert_in_tree(left: &str, diff: &str) {
    let tree = new_side(diff);
    for line in new_side(left) {
        assert!(tree.contains(&line), "{line:?} is not in the tree");
    }
}

/// `old` deleted from `src/a.rs` after `fn keep() {}`, which `mod b;`
/// comes before, and `new` the whole new `src/b.rs`.
fn split(old: &[&str], new: &[&str]) -> String {
    let mut lines = vec![
        "diff --git a/src/a.rs b/src/a.rs".to_string(),
        "index 1111111..2222222 100644".to_string(),
        "--- a/src/a.rs".to_string(),
        "+++ b/src/a.rs".to_string(),
        format!("@@ -1,{} +1,3 @@", old.len() + 1),
        "+mod b;".to_string(),
        "+".to_string(),
        " fn keep() {}".to_string(),
    ];
    lines.extend(old.iter().map(|line| format!("-{line}")));
    lines.extend([
        "diff --git a/src/b.rs b/src/b.rs".to_string(),
        "new file mode 100644".to_string(),
        "index 0000000..3333333".to_string(),
        "--- /dev/null".to_string(),
        "+++ b/src/b.rs".to_string(),
        format!("@@ -0,0 +1,{} @@", new.len()),
    ]);
    lines.extend(new.iter().map(|line| format!("+{line}")));
    diff(&lines.iter().map(String::as_str).collect::<Vec<_>>())
}

const MOVED: [&str; 5] = [
    "",
    "fn moved(x: u32) -> u32 {",
    "    let doubled = x * 2;",
    "    doubled + 1",
    "}",
];

#[test]
fn a_pure_move_leaves_nothing_to_mutate() {
    // Moved to b.rs, its indentation changed: only `mod b;` and a blank
    // line, in no function, are left.
    let moved = split(
        &MOVED,
        &[
            "fn moved(x: u32) -> u32 {",
            "        let doubled = x * 2;",
            "    doubled  + 1",
            "}",
        ],
    );
    let left = changes(&moved).unwrap();
    assert_eq!(edits(&left), ["+mod b;", "+"]);
    assert_in_tree(&left, &moved);
    // Moved within the file, nothing is left at all.
    let within = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,7 +1,7 @@",
        "+fn second(value: u32) -> u32 { value + 2 }",
        " fn first(x: u32) -> u32 {",
        "     x + 1",
        " }",
        "-fn second(value: u32) -> u32 { value + 2 }",
        " ",
        " fn third() {}",
        " fn fourth() {}",
    ]);
    assert_eq!(changes(&within).unwrap(), "");
}

#[test]
fn a_line_changed_in_a_move_is_all_that_is_left_of_it() {
    let moved = split(
        &MOVED,
        &[
            "fn moved(x: u32) -> u32 {",
            "    let doubled = x * 2;",
            "    doubled + 2",
            "}",
        ],
    );
    let left = changes(&moved).unwrap();
    assert_eq!(edits(&left), ["+mod b;", "+", "+    doubled + 2"]);
    assert_in_tree(&left, &moved);
    assert!(left.contains("@@ -1,3 +1,4 @@\n fn moved"), "{left}");
}

#[test]
fn what_a_move_changes_in_a_line_is_left() {
    let moved = split(
        &MOVED,
        &[
            "pub(super) fn moved(x: u32) -> u32 {",
            "    let doubled = x * 2;",
            "    doubled + 1",
            "}",
        ],
    );
    let left = changes(&moved).unwrap();
    assert_eq!(
        edits(&left),
        [
            "+mod b;",
            "+",
            "-",
            "-fn moved(x: u32) -> u32 {",
            "+pub(super) fn moved(x: u32) -> u32 {"
        ]
    );
    assert_in_tree(&left, &moved);
}

/// `src/a.rs`, holding `lines`, renamed to `src/b.rs`, as a diff that
/// does not look for renames shows it, with `changed` for its third line.
fn renamed(lines: &[&str], changed: &str) -> String {
    let mut text = vec![
        "diff --git a/src/a.rs b/src/a.rs".to_string(),
        "deleted file mode 100644".to_string(),
        "--- a/src/a.rs".to_string(),
        "+++ /dev/null".to_string(),
        format!("@@ -1,{} +0,0 @@", lines.len()),
    ];
    text.extend(lines.iter().map(|line| format!("-{line}")));
    text.extend([
        "diff --git a/src/b.rs b/src/b.rs".to_string(),
        "new file mode 100644".to_string(),
        "--- /dev/null".to_string(),
        "+++ b/src/b.rs".to_string(),
        format!("@@ -0,0 +1,{} @@", lines.len()),
    ]);
    let mut new: Vec<&str> = lines.to_vec();
    new[2] = changed;
    text.extend(new.iter().map(|line| format!("+{line}")));
    diff(&text.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn a_rename_is_a_move() {
    let lines = MOVED[1..].to_vec();
    assert_eq!(changes(&renamed(&lines, lines[2])).unwrap(), "");
    let left = changes(&renamed(&lines, "    doubled - 1")).unwrap();
    assert_eq!(edits(&left), ["+    doubled - 1"]);
    assert!(left.contains("@@ -1,3 +1,4 @@"), "{left}");
}

#[test]
fn added_and_changed_lines_are_left_as_they_were() {
    // A line changed in place, a function added, and a `}` and a blank
    // line that match ones deleted elsewhere: no move.
    let changed = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "index 1111111..2222222 100644",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,5 +1,3 @@ fn keep() {}",
        " fn moved(x: u32) -> u32 {",
        "-    x * 2",
        "+    x * 3",
        " }",
        "-",
        "-const GONE: u8 = 0;",
        "@@ -9 +9,5 @@",
        " fn other() {}",
        "+",
        "+fn added(name: &str) -> usize {",
        "+    name.len()",
        "+}",
        "diff --git a/src/c.rs b/src/c.rs",
        "--- a/src/c.rs",
        "+++ b/src/c.rs",
        "@@ -1,3 +1,3 @@",
        " fn c() {",
        "-    x();",
        "-}",
        "+    y();",
        "+}",
    ]);
    assert_eq!(changes(&changed).unwrap(), changed);
}

#[test]
fn a_deleted_line_backs_one_move_at_most() {
    // The block added twice is moved once and copied once.
    let copied = split(
        &MOVED,
        &[MOVED[1], MOVED[2], MOVED[3], MOVED[4], MOVED[1], MOVED[2]],
    );
    let left = changes(&copied).unwrap();
    assert_eq!(
        edits(&left),
        [
            "+mod b;",
            "+",
            "+fn moved(x: u32) -> u32 {",
            "+    let doubled = x * 2;"
        ]
    );
}

#[test]
fn cargo_mutants_is_given_each_path_with_its_prefix_twice_and_the_hunks_as_they_are() {
    let diff = "diff --git a/b/src/lib.rs b/b/src/lib.rs\n--- a/b/src/lib.rs\n+++ b/b/src/lib.rs\n@@ -1,2 +1,2 @@\n--- a/x\n+++ b/y\n diff --git\n";
    assert_eq!(
        super::in_diff(diff),
        "diff --git a/b/src/lib.rs b/b/src/lib.rs\n--- a/a/b/src/lib.rs\n+++ b/b/b/src/lib.rs\n@@ -1,2 +1,2 @@\n--- a/x\n+++ b/y\n diff --git\n"
    );
}
