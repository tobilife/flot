//! Lines no mutant can tell from what they replace: those that change only
//! comments or layout, and those of tests.

use super::parse::Patch;

/// Extensions of languages where `//` starts a comment and the space
/// between tokens means nothing but where it parts them: not those that
/// end a statement at a line's end, as JavaScript, Go or Kotlin may, nor
/// C's preprocessor lines.
const BRACED: &[&str] = &["rs", "java", "cs"];

/// Mark as left out each line of a test's file, and of a run of changed
/// lines that, outside of strings and less its comment lines, deletes what
/// it adds but for whitespace.
pub(super) fn mark_inert(patches: &mut [Patch]) {
    for patch in patches {
        let Some(path) = patch.path() else {
            continue;
        };
        let (test, braced) = (is_test(path), is_braced(path));
        for hunk in &mut patch.hunks {
            let changed = |line: &str| line.starts_with(['-', '+']);
            if test {
                for (line, left) in hunk.lines.iter().zip(&mut hunk.left) {
                    *left |= changed(line);
                }
                continue;
            }
            if !braced {
                continue;
            }
            // Runs of changed lines, a mark of no newline going with its line.
            let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
            for (at, line) in hunk.lines.iter().enumerate() {
                if !(changed(line) || line.starts_with('\\')) {
                    continue;
                }
                match runs.last_mut() {
                    Some(run) if run.end == at => run.end += 1,
                    _ => runs.push(at..at + 1),
                }
            }
            for run in runs {
                let open: Vec<usize> = run
                    .filter(|&at| changed(hunk.lines[at]) && !hunk.left[at])
                    .collect();
                let side = |sign: char| -> Vec<&str> {
                    open.iter()
                        .map(|&at| hunk.lines[at])
                        .filter(|line| line.starts_with(sign))
                        .map(|line| &line[1..])
                        .collect()
                };
                if !open.is_empty()
                    && code(&side('-')).is_some_and(|old| code(&side('+')) == Some(old))
                {
                    for at in open {
                        hunk.left[at] = true;
                    }
                }
            }
        }
    }
}

/// Whether `path` is of tests: in a `tests`, `test` or `__tests__`
/// directory, or a file named for them, as `tests.rs`, `x_test.go`,
/// `x.test.ts`, `x.spec.js` or `test_x.py`.
fn is_test(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let file = parts.pop().unwrap_or_default();
    let stem = file.split_once('.').map_or(file, |(stem, _)| stem);
    parts
        .iter()
        .any(|part| matches!(*part, "tests" | "test" | "__tests__"))
        || matches!(stem, "tests" | "test")
        || stem.ends_with("_test")
        || stem.starts_with("test_")
        || [".test.", ".spec."]
            .iter()
            .any(|infix| file.contains(infix))
}

/// Whether `path` is in a language of [`BRACED`].
fn is_braced(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.rsplit_once('.')
        .is_some_and(|(_, extension)| BRACED.contains(&extension))
}

/// The code of `lines` as layout does not change it: without comment
/// lines, and outside strings without space, but for one between two
/// words or two marks, as `a b` or `- -`, which it parts. `None`
/// when that cannot be told: a string not closed within the lines, or a
/// raw string or a `'"'`, which a string's quotes cannot be told in.
fn code(lines: &[&str]) -> Option<String> {
    let mut out = String::new();
    let (mut string, mut escaped, mut space) = (false, false, false);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mark = |c: char| c.is_ascii_punctuation() && !"()[]{},;.\"'".contains(c);
    for line in lines {
        let line = line.trim_end_matches(['\n', '\r']);
        if !string && line.trim_start().starts_with("//") {
            continue;
        }
        if ["r\"", "r#", "'\"'"]
            .iter()
            .any(|unknown| line.contains(unknown))
        {
            return None;
        }
        for c in line.chars() {
            if string {
                out.push(c);
                match c {
                    _ if escaped => escaped = false,
                    '\\' => escaped = true,
                    '"' => string = false,
                    _ => {}
                }
                continue;
            }
            if c.is_whitespace() {
                space = !out.is_empty();
                continue;
            }
            let last = out.chars().last().unwrap_or(' ');
            if space && ((word(last) && word(c)) || (mark(last) && mark(c))) {
                out.push(' ');
            }
            space = false;
            string = c == '"';
            out.push(c);
        }
        if string {
            out.push('\n');
        } else {
            space = !out.is_empty();
        }
    }
    (!string).then_some(out)
}
