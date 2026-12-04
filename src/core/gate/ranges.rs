//! The lines a diff adds, by file, as ranges a mutation tester that takes
//! them, as StrykerJS's `mutate` does, mutates.

use std::collections::BTreeMap;

/// The lines on the new side of `changes`, a unified diff as
/// [`crate::core::mutants::changes`] leaves it, that it adds, by file, as
/// runs of `(first, last)` line, both counted from 1. Lines left as
/// context are not.
pub fn ranges(changes: &str) -> BTreeMap<String, Vec<(u32, u32)>> {
    let mut found: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
    let mut path: Option<String> = None;
    let mut line = 0u32;
    let mut in_hunk = false;
    for text in changes.lines() {
        if text.starts_with("diff ") {
            (path, in_hunk) = (None, false);
        } else if let Some(name) = text.strip_prefix("+++ ").filter(|_| !in_hunk) {
            path = name.strip_prefix("b/").map(String::from);
        } else if let Some(header) = text.strip_prefix("@@ ") {
            in_hunk = true;
            line = header
                .split_whitespace()
                .find_map(|part| part.strip_prefix('+'))
                .and_then(|new| new.split(',').next())
                .and_then(|start| start.parse().ok())
                .unwrap_or(0);
        } else if in_hunk {
            match text.as_bytes().first() {
                Some(b'+') => {
                    if let Some(path) = &path {
                        let runs = found.entry(path.clone()).or_default();
                        match runs.last_mut() {
                            Some(run) if run.1 + 1 == line => run.1 = line,
                            _ => runs.push((line, line)),
                        }
                    }
                    line += 1;
                }
                Some(b'-' | b'\\') => {}
                _ => line += 1,
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::ranges;

    #[test]
    fn the_lines_a_diff_adds_are_runs_by_file() {
        let diff = "diff --git a/src/a.ts b/src/a.ts
--- a/src/a.ts
+++ b/src/a.ts
@@ -1,3 +1,5 @@
 one
-two
+TWO
+three
 four
+five
\\ No newline at end of file
@@ -10,2 +12,3 @@ fn f
 ten
+++plus
 eleven
diff --git a/old.ts b/old.ts
deleted file mode 100644
--- a/old.ts
+++ /dev/null
@@ -1 +0,0 @@
-gone
diff --git a/b.js b/b.js
new file mode 100644
--- /dev/null
+++ b/b.js
@@ -0,0 +1,2 @@
+a
+b
";
        let found = ranges(diff);
        assert_eq!(found["src/a.ts"], [(2, 3), (5, 5), (13, 13)]);
        assert_eq!(found["b.js"], [(1, 2)]);
        assert_eq!(found.len(), 2);
    }
}
