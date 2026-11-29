//! A run slid to keep the earlier of two alike lines where git kept the
//! later, when that leaves more out; and left as git aligned it where that
//! leaves no more out, would end a hunk on a change before the end of its
//! file, or would part a mark of no newline from its line.

use super::*;
use crate::core::mutants::changes::slide::WORK;

/// A real diff: `shout` moved from `src/lib.rs` to a new `src/extra.rs`,
/// and `long`, before it, reflowed and commented. git keeps `shout`'s `}`
/// and the blank line after it as the context after `long`, and deletes
/// `long`'s with `shout`.
const CASE: [&str; 49] = [
    "diff --git a/src/extra.rs b/src/extra.rs",
    "new file mode 100644",
    "index 0000000..1194f69",
    "--- /dev/null",
    "+++ b/src/extra.rs",
    "@@ -0,0 +1,4 @@",
    "+/// A word, loud.",
    "+pub fn shout(word: &str) -> String {",
    "+    word.to_uppercase()",
    "+}",
    "diff --git a/src/lib.rs b/src/lib.rs",
    "index d983189..6177483 100644",
    "--- a/src/lib.rs",
    "+++ b/src/lib.rs",
    "@@ -1,16 +1,25 @@",
    "-/// Each word, owned.",
    "+mod extra;",
    "+",
    "+pub use extra::shout;",
    "+",
    "+/// Each word, owned, one at a time.",
    " pub fn owned(words: &[&str]) -> Vec<String> {",
    "-    words.iter().map(|word| word.to_string()).collect()",
    "+    let mut out = Vec::new();",
    "+    let mut at = 0;",
    "+    while at < words.len() {",
    "+        out.push(words[at].to_string());",
    "+        at += 1;",
    "+    }",
    "+    out",
    " }",
    " ",
    "-/// How many words are long.",
    "+/// How many words are long: more than three letters.",
    " pub fn long(words: &[&str]) -> usize {",
    "-    words.iter().filter(|word| word.len() > 3).count()",
    "-}",
    "-",
    "-/// A word, loud.",
    "-pub fn shout(word: &str) -> String {",
    "-    word.to_uppercase()",
    "+    // Short words are left out.",
    "+    words",
    "+        .iter()",
    "+        .filter(|word| word.len() > 3)",
    "+        .count()",
    " }",
    " ",
    " #[cfg(test)]",
];

/// `diff` as the slide aligns it, no line left out.
fn slid(diff: &str) -> String {
    let mut patches = parse(diff).unwrap();
    slide(&mut patches, mark, WORK);
    let mut out = String::new();
    for patch in &mut patches {
        out.extend(patch.header.iter().copied());
        for hunk in &mut patch.hunks {
            hunk.left.fill(false);
            out.extend(render(hunk, 0));
        }
    }
    out
}

/// What `diff` says the old files held, by file and line: what it applies
/// to.
fn old_side(diff: &str) -> Vec<(String, usize, String)> {
    let mut lines = Vec::new();
    for patch in parse(diff).unwrap() {
        let file = patch.header.iter().find(|line| line.starts_with("--- "));
        let file = file.unwrap().trim_end().to_string();
        for hunk in patch.hunks {
            let old = hunk
                .lines
                .iter()
                .filter(|line| !line.starts_with(['+', '\\']));
            for (step, line) in old.enumerate() {
                lines.push((file.clone(), hunk.old_start + step, line[1..].to_string()));
            }
        }
    }
    lines
}

#[test]
fn a_block_git_parts_from_its_end_slides_back_to_it() {
    let case = diff(&CASE);
    let left = changes(&case).unwrap();
    // Each line extra.rs adds is moved: nothing of it is left.
    assert!(!left.contains("src/extra.rs"), "{left}");
    // Of lib.rs, what `owned` changes and the lines that name the module.
    assert_eq!(edits(&left), [&CASE[15..21], &CASE[22..30]].concat());
    // `long`, only reflowed and commented, is context.
    let long: String = [&CASE[34..35], &CASE[41..]]
        .concat()
        .iter()
        .map(|line| format!(" {}\n", &line[1..]))
        .collect();
    assert!(left.ends_with(&long), "{left}");
    let mut tree = new_side(&case);
    tree.retain(|(file, ..)| file == "+++ b/src/lib.rs");
    assert_eq!(new_side(&left), tree);
}

#[test]
fn a_slide_changes_neither_side_of_the_diff() {
    let case = diff(&CASE);
    let aligned = slid(&case);
    assert_eq!(old_side(&aligned), old_side(&case));
    assert_eq!(new_side(&aligned), new_side(&case));
    // `long` keeps its `}` and blank line, and `shout` goes whole, before
    // the context that ends the hunk.
    let mut long = CASE[34..36].to_vec();
    long.extend(&CASE[41..48]);
    long.extend(&CASE[38..41]);
    long.extend(&CASE[36..38]);
    long.push(CASE[48]);
    assert!(aligned.ends_with(&diff(&long)), "{aligned}");
}

#[test]
fn a_slide_that_leaves_no_more_out_is_not_kept() {
    // Slid, `a` would keep its `}` and blank line and `b` go whole; but no
    // more is moved or only laid out anew, so git's alignment stays.
    let code = diff(&[
        "diff --git a/src/a.rs b/src/a.rs",
        "--- a/src/a.rs",
        "+++ b/src/a.rs",
        "@@ -1,9 +1,5 @@",
        " fn a() -> u8 {",
        "-    1",
        "-}",
        "-",
        "-fn b() -> u8 {",
        "-    2",
        "+    3",
        " }",
        " ",
        " fn c() {}",
    ]);
    // A test's change, left out however the diff is aligned.
    let test = diff(&[
        "diff --git a/tests/a.rs b/tests/a.rs",
        "--- a/tests/a.rs",
        "+++ b/tests/a.rs",
        "@@ -1,3 +1,3 @@",
        " fn t() {",
        "-    assert!(a);",
        "+    assert!(b);",
        " }",
    ]);
    assert_eq!(changes(&format!("{code}{test}")).unwrap(), code);
}

/// Context lines that start a hunk of `at_end`.
const LEAD: [&str; 2] = [" mod extra;", " "];

/// `CASE` at the end of `src/lib.rs`: `long` reflowed and `shout` after it
/// moved to `src/extra.rs`, under `header`, after the context lines `lead`
/// and before `last`.
fn at_end(header: &str, lead: &[&str], last: &[&str]) -> String {
    let mut lines = CASE[..10].to_vec();
    lines.extend([
        "diff --git a/src/lib.rs b/src/lib.rs",
        "--- a/src/lib.rs",
        "+++ b/src/lib.rs",
        header,
    ]);
    lines.extend(lead);
    lines.extend(&CASE[34..47]);
    lines.extend(last);
    diff(&lines)
}

/// What is left of `at_end` as git aligned it: what `long` changes, and
/// the `}` that extra.rs adds and lib.rs keeps.
fn unslid() -> Vec<&'static str> {
    let mut lines = vec!["+}"];
    lines.extend(&CASE[35..37]);
    lines.extend(&CASE[41..46]);
    lines
}

#[test]
fn a_slide_ends_a_hunk_on_a_change_only_at_the_end_of_a_file() {
    // Fewer context lines end the hunk than start it, so it ends the file:
    // slid, nothing is left.
    let ended = changes(&at_end("@@ -1,10 +1,9 @@", &LEAD, &[])).unwrap();
    assert_eq!(ended, "");
    // As many end it as start it: lines may follow, so its last stays.
    let left = changes(&at_end("@@ -1,8 +1,7 @@", &[], &[])).unwrap();
    assert_eq!(edits(&left), unslid());
}

#[test]
fn a_slide_keeps_a_mark_of_no_newline_after_its_line() {
    // Both files end on `long`'s `}`, without a newline.
    let no_newline = ["\\ No newline at end of file"];
    let left = changes(&at_end("@@ -1,10 +1,9 @@", &LEAD, &no_newline)).unwrap();
    assert_eq!(edits(&left), unslid());
    assert!(
        left.ends_with(" }\n\\ No newline at end of file\n"),
        "{left}"
    );
}

/// How many times [`counted`] has marked.
static MARKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// [`mark`], counted in [`MARKED`].
fn counted(patches: &mut [Patch]) {
    MARKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    mark(patches);
}

#[test]
fn the_splits_tried_mark_no_more_lines_than_the_work_allows() {
    // A run deletes 100 rows alike, each a split by the rows after it.
    let mut lines = vec!["diff --git a/t.rs b/t.rs", "--- a/t.rs", "+++ b/t.rs"];
    lines.push("@@ -1,104 +1,4 @@");
    lines.push(" fn t() {");
    lines.extend(["-    0,"; 100]);
    lines.extend(["     0,"; 3]);
    let diff = diff(&lines);
    let mut patches = parse(&diff).unwrap();
    // 104 lines a marking, so 2_000 lines of work tries 19 splits.
    slide(&mut patches, counted, 2_000);
    assert_eq!(MARKED.load(std::sync::atomic::Ordering::Relaxed), 1 + 19);
    // Nothing slid: the rows are still as git aligned them.
    assert_eq!(slid(&diff), diff);
}
