//! The files a build compiled, read from the dep-info rustc writes beside
//! each crate it builds: every source file the crate was built from, as
//! `cfg` left it. A file of a package the build built that none names is
//! one `cfg` leaves out here, as `#[cfg(windows)] mod windows;` does on
//! Linux, so no test here runs its code and none can catch its mutants.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::core::mutants::CargoMutant;

use super::{Binary, Fast};

/// What the schemata came to.
#[derive(Debug, Default)]
pub struct Caught {
    /// The indexes of the mutants a test caught.
    pub mutants: BTreeSet<usize>,
    /// The files of the mutants, relative to the work tree, that the build
    /// did not compile though it built their package.
    pub unbuilt: BTreeSet<String>,
    /// The indexes of the mutants that do not build, here as alone.
    pub unviable: BTreeSet<usize>,
    /// The indexes of the mutants no test caught that are in a function
    /// the build left out of a file it compiled, as a `cfg` does.
    pub uncompiled: BTreeSet<usize>,
}

/// The files of `mutants` the build of the copy at `copy`, whose test
/// binaries are `binaries`, left out though it built their package. Cargo
/// names the files of the copy as the directory it ran in, links resolved.
pub(super) fn unbuilt(
    fast: &Fast,
    copy: &Path,
    binaries: &[Binary],
    mutants: &[CargoMutant],
) -> BTreeSet<String> {
    let Ok(copy) = std::fs::canonicalize(copy) else {
        return BTreeSet::new();
    };
    let packages = binaries.iter().map(|binary| binary.dir.clone()).collect();
    let files = mutants.iter().map(|mutant| mutant.file.as_str());
    left_out(&copy, &fast.cache.join("target"), &packages, files)
}

/// Which of `files`, relative to the work tree copied to `copy`, the
/// build into `target` did not compile though it built the tests of their
/// package, whose directories are `packages`. Cargo names a file of the
/// workspace relative to where it ran, the copy, and any other in full;
/// a file is left out only when the dep-info names another of its
/// package, so a workspace that is not the copy's tells nothing.
fn left_out<'a>(
    copy: &Path,
    target: &Path,
    packages: &BTreeSet<PathBuf>,
    files: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<String> {
    let mut sources = BTreeSet::new();
    read(target, &mut sources);
    let built: BTreeSet<PathBuf> = sources
        .iter()
        .filter_map(|source| {
            let source = normal(source);
            match source.strip_prefix(copy) {
                Ok(inside) => Some(inside.to_path_buf()),
                Err(_) => source.is_relative().then_some(source),
            }
        })
        .collect();
    files
        .into_iter()
        .filter(|file| !built.contains(Path::new(file)))
        .filter(|file| {
            package_of(copy, file).is_some_and(|dir| {
                let Ok(package) = dir.strip_prefix(copy) else {
                    return false;
                };
                packages.contains(&dir) && built.iter().any(|path| path.starts_with(package))
            })
        })
        .map(str::to_owned)
        .collect()
}

/// Add each file the dep-info below `dir` names to `sources`. Incremental
/// state and fingerprints hold none.
fn read(dir: &Path, sources: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some("incremental" | ".fingerprint")
            ) {
                read(&path, sources);
            }
        } else if path.extension().is_some_and(|extension| extension == "d") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                sources.extend(named(&text));
            }
        }
    }
}

/// The paths a dep-info file names, each made rule's and each of its
/// prerequisites: Makefile rules, a space in a path escaped with `\`.
pub(super) fn named(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let mut path = String::new();
        let mut chars = line.chars().peekable();
        while let Some(char) = chars.next() {
            match char {
                '\\' if chars.peek() == Some(&' ') => path.push(chars.next().unwrap_or(' ')),
                ' ' => paths.extend(finished(&mut path)),
                char => path.push(char),
            }
        }
        paths.extend(finished(&mut path));
    }
    paths
}

/// The path read so far, without the colon that ends a rule's target.
fn finished(path: &mut String) -> Option<PathBuf> {
    let taken = std::mem::take(path);
    let taken = taken.strip_suffix(':').unwrap_or(&taken);
    (!taken.is_empty()).then(|| PathBuf::from(taken))
}

/// `path` with each `.` dropped and each `..` taking off what came before.
fn normal(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            component => normal.push(component),
        }
    }
    normal
}

/// The directory of the package `file` is of in `copy`: the nearest above
/// it with a `Cargo.toml`.
fn package_of(copy: &Path, file: &str) -> Option<PathBuf> {
    copy.join(file)
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(copy))
        .find(|dir| dir.join("Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests;
