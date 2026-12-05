//! No source file, tests included, is longer than 300 lines, but those
//! that were when the rule came, each at the length it may not pass.

use std::path::Path;

/// The most lines a source file may have.
const MOST_LINES: usize = 300;

/// Files longer than [`MOST_LINES`] from before the limit, each with the
/// length it may not pass while it is split. Lower an entry as its file
/// shrinks, and remove it once the file is short enough.
const LONG: &[(&str, usize)] = &[
    ("src/core/powershell.rs", 515),
    ("src/core/powershell/read.rs", 308),
    ("src/core/powershell/run.rs", 629),
    ("src/core/secrets.rs", 452),
    ("src/core/shell.rs", 1036),
    ("src/core/shell/lex.rs", 723),
    ("src/core/shell/read.rs", 355),
    ("src/core/shell/run.rs", 629),
    ("src/core/shell/tables.rs", 323),
    ("src/core/shell/writers.rs", 631),
    ("src/service/audit.rs", 418),
    ("src/service/bundle.rs", 1393),
    ("tests/architecture.rs", 407),
    ("tests/guard_corpus.rs", 364),
];

/// The Rust files under `dir`, relative to the crate root with `/` between
/// their parts, and their lengths in lines.
fn lengths(dir: &str, found: &mut Vec<(String, usize)>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut pending = vec![root.join(dir)];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                let relative = path.strip_prefix(root).unwrap();
                let name = relative
                    .iter()
                    .map(|part| part.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                let text = std::fs::read_to_string(&path).unwrap();
                found.push((name, text.lines().count()));
            }
        }
    }
}

/// Every file longer than it may be. An entry of [`LONG`] may outlast the
/// length it names: a proof held to the tests of an earlier revision reads
/// that revision's list, and must still pass on the work that split a file.
fn length_violations(found: &[(String, usize)], long: &[(&str, usize)]) -> Vec<String> {
    let mut violations = Vec::new();
    for (name, lines) in found {
        match long.iter().find(|(path, _)| path == name) {
            None if *lines > MOST_LINES => violations.push(format!(
                "{name} has {lines} lines, more than {MOST_LINES}; split it by what its parts do, the children in a directory named after it, the file itself staying"
            )),
            Some((_, most)) if lines > most => violations.push(format!(
                "{name} has {lines} lines, more than the {most} it had; split it instead"
            )),
            _ => {}
        }
    }
    violations
}

#[test]
fn no_source_file_grows_past_300_lines() {
    let mut found = Vec::new();
    lengths("src", &mut found);
    lengths("tests", &mut found);
    let violations = length_violations(&found, LONG);
    assert!(violations.is_empty(), "{violations:#?}");
}

/// Every entry of `long` that is not the length of its file, or names a
/// file that is short enough or gone. Checked only where `FLOT_EXACT_LONG`
/// is set, as CI's `check` job does: a proof held to an earlier revision's
/// list must still pass on the work that shortened a file.
fn stale_entries(found: &[(String, usize)], long: &[(&str, usize)]) -> Vec<String> {
    let mut stale = Vec::new();
    for (path, most) in long {
        match found.iter().find(|(name, _)| name == path) {
            // One grown past its entry is a length violation.
            Some((_, lines)) if *lines > MOST_LINES && lines >= most => {}
            Some((_, lines)) if *lines > MOST_LINES => stale.push(format!(
                "LONG says {path} may have {most} lines; it has {lines}: lower the entry"
            )),
            _ => stale.push(format!(
                "LONG names {path}, which is gone or no longer than {MOST_LINES} lines: remove the entry"
            )),
        }
    }
    stale
}

#[test]
fn each_long_file_is_listed_at_its_length() {
    if std::env::var_os("FLOT_EXACT_LONG").is_none() {
        return;
    }
    let mut found = Vec::new();
    lengths("src", &mut found);
    lengths("tests", &mut found);
    let stale = stale_entries(&found, LONG);
    assert!(stale.is_empty(), "{stale:#?}");
}

#[test]
fn the_length_rule_itself_names_each_way_to_break_it() {
    let found = [
        ("src/short.rs".to_string(), 300),
        ("src/new.rs".to_string(), 301),
        ("src/old.rs".to_string(), 401),
        ("src/smaller.rs".to_string(), 350),
        ("src/same.rs".to_string(), 500),
    ];
    let long = [
        ("src/old.rs", 400),
        ("src/smaller.rs", 360),
        ("src/same.rs", 500),
        ("src/gone.rs", 900),
    ];
    assert_eq!(
        length_violations(&found, &long),
        [
            "src/new.rs has 301 lines, more than 300; split it by what its parts do, the children in a directory named after it, the file itself staying",
            "src/old.rs has 401 lines, more than the 400 it had; split it instead",
        ]
    );
    assert_eq!(
        stale_entries(&found, &long),
        [
            "LONG says src/smaller.rs may have 360 lines; it has 350: lower the entry",
            "LONG names src/gone.rs, which is gone or no longer than 300 lines: remove the entry",
        ]
    );
}
