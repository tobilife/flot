//! The tests near a change: those of the modules its mutants are in, by
//! their names, which libtest gives as the path of their module. The gate
//! runs them first, as the likeliest to catch the mutants.

use std::collections::BTreeSet;

/// The path of the module `file` is in the target whose root is `root`,
/// both relative to one directory, with `/`: `a::b` for `src/a/b.rs` or
/// `src/a/b/mod.rs` of the root `src/lib.rs`, and empty for the root
/// itself; none for a file outside its tree. A root other than `lib.rs`,
/// `main.rs` or `mod.rs` holds its modules in a directory of its own name,
/// as `tests/cli.rs` does `tests/cli/a.rs`.
pub fn module_of(root: &str, file: &str) -> Option<String> {
    if file == root {
        return Some(String::new());
    }
    let (dir, name) = root.rsplit_once('/').unwrap_or(("", root));
    let stem = name.strip_suffix(".rs")?;
    let base = match (stem, dir) {
        ("lib" | "main" | "mod", dir) => dir.to_string(),
        (stem, "") => stem.to_string(),
        (stem, dir) => format!("{dir}/{stem}"),
    };
    let rest = match base.as_str() {
        "" => file,
        base => file.strip_prefix(base)?.strip_prefix('/')?,
    };
    let rest = rest.strip_suffix(".rs")?;
    let rest = rest.strip_suffix("/mod").unwrap_or(rest);
    if rest.is_empty() || rest == "mod" || rest.split('/').any(|part| !is_name(part)) {
        return None;
    }
    Some(rest.replace('/', "::"))
}

/// Whether `part` of a path can name a module.
fn is_name(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with(|c: char| c.is_ascii_digit())
        && part.chars().all(|c| c == '_' || c.is_alphanumeric())
}

/// Those of `tests` in one of `modules` or a module inside it; all of them
/// for the root, the empty path.
pub fn nearby(tests: &BTreeSet<String>, modules: &BTreeSet<String>) -> BTreeSet<String> {
    tests
        .iter()
        .filter(|test| {
            modules.iter().any(|module| {
                module.is_empty()
                    || test
                        .strip_prefix(module.as_str())
                        .is_some_and(|rest| rest.starts_with("::"))
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{module_of, nearby};

    #[test]
    fn a_file_is_in_the_module_its_path_names_from_its_target_root() {
        let of = |root, file| module_of(root, file);
        assert_eq!(of("src/lib.rs", "src/lib.rs").as_deref(), Some(""));
        assert_eq!(of("src/lib.rs", "src/a/b.rs").as_deref(), Some("a::b"));
        assert_eq!(of("src/lib.rs", "src/a/mod.rs").as_deref(), Some("a"));
        assert_eq!(of("src/main.rs", "src/cli.rs").as_deref(), Some("cli"));
        assert_eq!(
            of("crates/x/src/lib.rs", "crates/x/src/y.rs").as_deref(),
            Some("y")
        );
        assert_eq!(
            of("tests/cli.rs", "tests/cli/run.rs").as_deref(),
            Some("run")
        );
        assert_eq!(of("build.rs", "build/a.rs").as_deref(), Some("a"));
        // Outside its tree, or no module.
        assert_eq!(of("tests/cli.rs", "tests/other.rs"), None);
        assert_eq!(of("crates/x/src/lib.rs", "src/y.rs"), None);
        assert_eq!(of("src/lib.rs", "src/mod.rs"), None);
        assert_eq!(of("src/lib.rs", "src/a-b.rs"), None);
        assert_eq!(of("src/lib.rs", "src/1a.rs"), None);
        assert_eq!(of("src/lib.rs", "src/a//b.rs"), None);
        assert_eq!(of("src/lib.rs", "src/a.txt"), None);
        assert_eq!(of("src/lib", "src/a.rs"), None);
    }

    #[test]
    fn the_tests_near_are_those_of_the_modules_or_inside_them() {
        let set = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| name.to_string()).collect()
        };
        let tests = set(&["a::tests::x", "a::b::tests::y", "ab::tests::z", "c::t", "a"]);
        assert_eq!(
            nearby(&tests, &set(&["a"])),
            set(&["a::b::tests::y", "a::tests::x"])
        );
        assert_eq!(
            nearby(&tests, &set(&["a::b", "c"])),
            set(&["a::b::tests::y", "c::t"])
        );
        assert_eq!(nearby(&tests, &set(&[""])), tests);
        assert!(nearby(&tests, &set(&[])).is_empty());
    }
}
