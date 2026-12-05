use std::path::Path;

use super::plugins;

/// A package `name` of `@stryker-mutator` in `dir`'s `node_modules`, whose
/// `package.json` is `manifest`.
fn package(dir: &Path, name: &str, manifest: &str) {
    let package = dir.join("node_modules/@stryker-mutator").join(name);
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("package.json"), manifest).unwrap();
}

/// Before, the gate left StrykerJS to look for its plugins beside its own
/// package, where pnpm does not put them: in a pnpm project, "Cannot find
/// TestRunner plugin".
#[test]
fn each_plugin_is_named_by_the_file_its_package_has_import_load() {
    let tree = tempfile::tempdir().unwrap();
    let (top, project) = (tree.path().to_path_buf(), tree.path().join("web"));
    package(&project, "core", r#"{"exports": "./dist/src/index.js"}"#);
    package(&project, "api", r#"{"main": "api.js"}"#);
    package(
        &project,
        "vitest-runner",
        r#"{"exports": {".": "./dist/src/index.js", "./package.json": "./package.json"}}"#,
    );
    package(
        &project,
        "jest-runner",
        r#"{"main": "x.js", "exports": {".": {"import": "./dist/jest.js", "require": "./j.cjs"}}}"#,
    );
    package(
        &project,
        "mocha-runner",
        r#"{"exports": {"require": "./r.cjs", "node": {"default": "./m.js"}, "import": "./i.js"}}"#,
    );
    package(&project, "karma-runner", r#"{"main": "./k.js"}"#);
    package(&project, "tap-runner", "{}");
    package(&project, "jasmine-runner", "not json");
    // Nearer first: the project's own, then the top's.
    package(&top, "vitest-runner", r#"{"main": "top.js"}"#);
    package(
        &top,
        "typescript-checker",
        r#"{"exports": {"default": "./t.js"}}"#,
    );
    let at = |dir: &Path, name: &str, file: &str| {
        let path = dir
            .join("node_modules/@stryker-mutator")
            .join(name)
            .join(file);
        path.to_string_lossy().into_owned()
    };
    assert_eq!(
        plugins(&[project.clone(), top.clone()]).unwrap(),
        [
            at(&project, "jest-runner", "dist/jest.js"),
            at(&project, "karma-runner", "k.js"),
            at(&project, "mocha-runner", "m.js"),
            at(&project, "tap-runner", "index.js"),
            at(&top, "typescript-checker", "t.js"),
            at(&project, "vitest-runner", "dist/src/index.js"),
        ]
    );
    // Without a plugin, StrykerJS looks for them as it does.
    let bare = tempfile::tempdir().unwrap();
    package(bare.path(), "core", "{}");
    assert_eq!(
        plugins(&[bare.path().to_path_buf(), tree.path().join("none")]),
        None
    );
}
