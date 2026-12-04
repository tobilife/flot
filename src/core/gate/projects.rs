//! The JavaScript, TypeScript and Python projects of a work tree: a changed
//! file's is where its mutation tester runs for it, and a project is
//! installed where its lockfile is, so the packages of a workspace are
//! installed once, from its top.

/// What a directory says of the project it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    /// Its `package.json` names `@stryker-mutator/core`.
    Stryker,
    /// It names no StrykerJS, or is a Python project.
    Other,
}

/// The files that make a directory a Python project.
pub const PY_PROJECT: [&str; 3] = ["pyproject.toml", "setup.py", "setup.cfg"];

/// The files a Python package manager installs a project from.
pub const PY_LOCKFILES: [&str; 4] = ["uv.lock", "poetry.lock", "pdm.lock", "Pipfile.lock"];

/// The files a JavaScript package manager installs a project from.
pub const JS_LOCKFILES: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
];

/// Each directory from `dir` up to the top of the work tree, `""`, nearest
/// first.
pub fn ancestors(dir: &str) -> Vec<String> {
    let parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    (0..=parts.len())
        .rev()
        .map(|n| parts[..n].join("/"))
        .collect()
}

/// The directory a path is in, or `""` at the top of the work tree.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The project of the file at `path`, relative to the top of the work
/// tree (`""` for the top): the nearest directory above it whose
/// `package.json`, as `package` reads it, names StrykerJS, else the nearest
/// with a `package.json`; none when no directory above it has one.
pub fn project_of(path: &str, package: impl Fn(&str) -> Option<Package>) -> Option<String> {
    let mut nearest = None;
    for dir in ancestors(parent(path)) {
        match package(&dir) {
            Some(Package::Stryker) => return Some(dir),
            Some(Package::Other) if nearest.is_none() => nearest = Some(dir),
            _ => {}
        }
    }
    nearest
}

/// Where the project at `project` is installed: the nearest directory, it
/// or one above it, that `locked` says holds a lockfile, else the project.
pub fn installed_at(project: &str, locked: impl Fn(&str) -> bool) -> String {
    ancestors(project)
        .into_iter()
        .find(|dir| locked(dir))
        .unwrap_or_else(|| project.to_string())
}

/// `path`, relative to the project at `project`, as the work tree names it.
pub fn in_project(project: &str, path: &str) -> String {
    match project {
        "" => path.to_string(),
        project => format!("{project}/{path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{in_project, installed_at, project_of, Package};

    #[test]
    fn a_file_is_of_the_nearest_project_that_names_stryker_else_the_nearest() {
        let packages = |stryker: &'static [&'static str], other: &'static [&'static str]| {
            move |dir: &str| {
                if stryker.contains(&dir) {
                    Some(Package::Stryker)
                } else if other.contains(&dir) {
                    Some(Package::Other)
                } else {
                    None
                }
            }
        };
        // A workspace whose top names StrykerJS: every package is judged
        // from the top, as before.
        let top = packages(&[""], &["packages/a"]);
        assert_eq!(project_of("packages/a/src/x.ts", top).as_deref(), Some(""));
        // A package that names it is judged where it is.
        let own = packages(&["packages/a"], &[""]);
        assert_eq!(
            project_of("packages/a/src/x.ts", own).as_deref(),
            Some("packages/a")
        );
        assert_eq!(project_of("src/x.ts", own).as_deref(), Some(""));
        // None names it: the nearest, whose StrykerJS is then looked for.
        let none = packages(&[], &["", "web"]);
        assert_eq!(project_of("web/src/x.ts", none).as_deref(), Some("web"));
        assert_eq!(project_of("x.ts", none).as_deref(), Some(""));
        assert_eq!(project_of("tools/x.js", packages(&[], &["web"])), None);
    }

    #[test]
    fn a_project_is_installed_where_its_lockfile_is() {
        let at = |locked: &'static [&'static str]| move |dir: &str| locked.contains(&dir);
        assert_eq!(installed_at("packages/a", at(&[""])), "");
        assert_eq!(
            installed_at("packages/a", at(&["packages/a", ""])),
            "packages/a"
        );
        assert_eq!(installed_at("web", at(&[])), "web");
        assert_eq!(installed_at("", at(&[])), "");
    }

    #[test]
    fn the_ancestors_of_a_directory_run_from_it_to_the_top() {
        assert_eq!(super::ancestors("a/b"), ["a/b", "a", ""]);
        assert_eq!(super::ancestors(""), [""]);
    }

    #[test]
    fn a_path_of_a_project_is_named_from_the_top() {
        assert_eq!(in_project("", "src/a.ts"), "src/a.ts");
        assert_eq!(in_project("web", "src/a.ts"), "web/src/a.ts");
    }
}
