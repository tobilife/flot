//! An edit or a command that adds cargo-mutants' `skip` attribute to Rust
//! code: it hides that code from the mutants, so the gate cannot judge it
//! and a flow's mutants step makes no mutant of it.

use std::path::{Path, PathBuf};

use crate::core::gate::skips;

use super::Refused;

/// Whether `path` is Rust code, which alone cargo-mutants mutates.
fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
}

/// Refused when the edit leaves the file with more of the attribute than
/// it had: the text it replaces against what it puts there, or, writing
/// the whole file, the file as it is against what it writes.
pub(super) fn by_edit(
    (path, replaced, new): &(PathBuf, Option<String>, String),
) -> Option<Refused> {
    if !is_rust(path) || skips(new) == 0 {
        return None;
    }
    let before = match replaced {
        Some(replaced) => skips(replaced),
        None => std::fs::read_to_string(path).map_or(0, |text| skips(&text)),
    };
    (skips(new) > before).then(|| Refused::hides_by_edit(&path.display().to_string()))
}

/// Refused when a command line that names the attribute writes a file
/// that may be Rust: one ending in `.rs`, a directory, or one with no
/// extension, whose name may be built as the command runs.
pub(super) fn by_command(text: &str, writes: &[String]) -> Option<Refused> {
    let rust = |word: &String| {
        let path = Path::new(word.as_str());
        is_rust(path) || path.extension().is_none()
    };
    (skips(text) > 0 && writes.iter().any(rust)).then(|| Refused::hides_by_command(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rust_given_more_of_the_attribute_is_refused() {
        let edit = |path: &str, replaced: Option<&str>, new: &str| {
            by_edit(&(path.into(), replaced.map(str::to_string), new.to_string())).is_some()
        };
        assert!(edit(
            "src/lib.rs",
            Some("fn a() {}"),
            "#[mutants::skip]\nfn a() {}"
        ));
        assert!(edit(
            "/nowhere/lib.rs",
            None,
            "#[cfg_attr(test, mutants::skip)]\nfn a() {}"
        ));
        // Moved, or already there: none more.
        assert!(!edit(
            "src/lib.rs",
            Some("#[mutants::skip]\nfn a() {}"),
            "#[mutants::skip]\nfn b() {}"
        ));
        assert!(!edit(
            "docs/gate.md",
            Some(""),
            "never add `#[mutants::skip]`"
        ));
        assert!(!edit("src/lib.rs", Some("fn a() {}"), "fn b() {}"));

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lib.rs");
        std::fs::write(&file, "#[mutants::skip]\nfn a() {}\n").unwrap();
        let file = file.to_string_lossy().into_owned();
        assert!(!edit(&file, None, "#[mutants::skip]\nfn a() { 1 }\n"));
        assert!(edit(
            &file,
            None,
            "#[mutants::skip]\nfn a() {}\n#[mutants::skip]\nfn b() {}\n"
        ));

        let command = |text: &str, writes: &[&str]| {
            let writes: Vec<String> = writes.iter().map(|word| word.to_string()).collect();
            by_command(text, &writes).is_some()
        };
        assert!(command(
            "sed -i 's/^fn/#[mutants::skip] fn/' src/lib.rs",
            &["src/lib.rs"]
        ));
        assert!(command(
            "sed -i 's/^fn/#[mutants::skip] fn/' -- src",
            &["src"]
        ));
        assert!(!command(
            "echo 'no mutants::skip' >> notes.md",
            &["notes.md"]
        ));
        assert!(!command("grep -rn mutants::skip src", &[]));
        assert!(!command("sed -i 's/a/b/' src/lib.rs", &["src/lib.rs"]));
    }
}
