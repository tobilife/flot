//! The copy of the work tree the schemata are built in, and the build:
//! each arm, function or file the compiler refuses is put back as it was,
//! and the build tried again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::core::gate::schemata::{self, Function, Region};
use crate::engine::git::Git;

use super::{command, run, Binary, Fast};

/// Make `copy` hold what the work tree at `root` tracks, and its
/// `Cargo.lock`, writing only the files that differ, so cargo rebuilds only
/// what changed since the last run.
pub(super) fn copy(root: &Path, copy: &Path) -> Result<()> {
    let listed = Git::open(root)?.output(&["ls-files", "-z"], None, false)?;
    let mut paths: BTreeSet<PathBuf> = listed
        .split(|&byte| byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(String::from_utf8_lossy(path).into_owned()))
        .collect();
    if root.join("Cargo.lock").is_file() {
        paths.insert("Cargo.lock".into());
    }
    for path in &paths {
        let from = root.join(path);
        if !std::fs::symlink_metadata(&from)?.is_file() {
            bail!(
                "{} is not a file, which the copy does not hold",
                path.display()
            );
        }
        write(&copy.join(path), &std::fs::read(&from)?)?;
    }
    remove_others(copy, copy, &paths)
}

/// Write `bytes` to `path` unless it holds them already.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::read(path).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().context("a file has a directory")?)?;
    std::fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

/// Remove each file under `dir` of `copy` that is not one of `paths`.
fn remove_others(copy: &Path, dir: &Path, paths: &BTreeSet<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            remove_others(copy, &path, paths)?;
        } else if !paths.contains(path.strip_prefix(copy)?) {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// The schemata built, the mutants left out of them, and those of them
/// that would not build alone either.
pub(super) struct Built {
    pub(super) binaries: Vec<Binary>,
    pub(super) left: BTreeSet<u32>,
    pub(super) unviable: BTreeSet<u32>,
    pub(super) tries: usize,
}

#[derive(Deserialize)]
struct Message {
    reason: String,
    #[serde(default)]
    message: Option<Diagnostic>,
    #[serde(default)]
    package_id: String,
    #[serde(default)]
    manifest_path: Option<PathBuf>,
    #[serde(default)]
    profile: Option<Profile>,
    #[serde(default)]
    executable: Option<PathBuf>,
    #[serde(default)]
    success: Option<bool>,
}

#[derive(Deserialize)]
struct Diagnostic {
    level: String,
    message: String,
    #[serde(default)]
    code: Option<Code>,
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: u32,
    is_primary: bool,
}

#[derive(Deserialize)]
struct Profile {
    test: bool,
}

/// The tries a build may take, each putting back what the last refused.
const TRIES: usize = 6;

/// Build the tests of the packages of `files` in `copy`, each of `files`
/// rewritten with its functions' mutants.
pub(super) fn build(
    root: &Path,
    copy: &Path,
    fast: &Fast,
    files: &BTreeMap<String, Vec<Function>>,
) -> Result<Built> {
    let mut left: BTreeSet<u32> = BTreeSet::new();
    let mut unviable: BTreeSet<u32> = BTreeSet::new();
    let mut whole: BTreeSet<u32> = BTreeSet::new();
    let mut plain: BTreeSet<&str> = BTreeSet::new();
    let mut args: Vec<String> = ["test", "--no-run", "--message-format=json"]
        .map(String::from)
        .into();
    args.extend(features(fast));
    let mut env = super::super::environment(|key| std::env::var_os(key).is_some());
    let target = fast.cache.join("target");
    if fast.policy.rust.cap_lints {
        let flags = std::env::var("RUSTFLAGS").unwrap_or_default();
        env.insert(
            "RUSTFLAGS".into(),
            format!("{flags} --cap-lints=warn").trim().into(),
        );
    }
    for tries in 1..=TRIES {
        let mut written = BTreeMap::new();
        for (file, functions) in files {
            let text = std::fs::read_to_string(root.join(file))?;
            let kept: Vec<Function> = functions
                .iter()
                .filter(|f| !whole.contains(&f.id))
                .map(|f| Function {
                    arms: f
                        .arms
                        .iter()
                        .filter(|a| !left.contains(&a.mutant))
                        .cloned()
                        .collect(),
                    ..f.clone()
                })
                .collect();
            let rewritten = (!plain.contains(file.as_str()))
                .then(|| schemata::rewrite(&text, &kept, super::CHOOSE))
                .flatten();
            match rewritten {
                Some(rewritten) => {
                    left.extend(&rewritten.unplaced);
                    write(&copy.join(file), rewritten.text.as_bytes())?;
                    written.insert(file.as_str(), rewritten);
                }
                None => {
                    plain.insert(file);
                    write(&copy.join(file), text.as_bytes())?;
                }
            }
        }
        let script = format!(
            "CARGO_TARGET_DIR={} {}",
            super::quoted(&target.to_string_lossy()),
            command(Path::new("cargo"), &args)
        );
        let ran = run(fast, &script, copy, &env, Some(fast.memory))?;
        let messages: Vec<Message> = String::from_utf8_lossy(&ran.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        if messages
            .iter()
            .any(|m| m.reason == "build-finished" && m.success == Some(true))
        {
            let home = super::configured::home(&|name| std::env::var_os(name));
            let set = |key: &str| std::env::var_os(key).is_some();
            let binaries = binaries(
                &messages,
                &super::configured::env(copy, home.as_deref(), &set),
            );
            let mut left = left;
            for (file, functions) in files {
                for function in functions {
                    if plain.contains(file.as_str()) || whole.contains(&function.id) {
                        left.extend(function.arms.iter().map(|arm| arm.mutant));
                    }
                }
            }
            return Ok(Built {
                binaries,
                left,
                unviable,
                tries,
            });
        }
        let mut more = false;
        let errors = messages
            .iter()
            .filter_map(|m| m.message.as_ref())
            .filter(|d| d.level == "error");
        for (error, span) in
            errors.flat_map(|d| d.spans.iter().filter(|s| s.is_primary).map(move |s| (d, s)))
        {
            let Some(rewritten) = written.get(span.file_name.as_str()) else {
                bail!(
                    "the schemata do not build: an error in {}, which they leave as it is",
                    span.file_name
                );
            };
            more |= match rewritten.region(span.line_start) {
                Region::Arm(mutant) => {
                    let code = error.code.as_ref().map(|code| code.code.as_str());
                    let arm = files.values().flatten().flat_map(|f| &f.arms);
                    if arm
                        .filter(|arm| arm.mutant == mutant)
                        .any(|arm| schemata::unbuildable(arm, code, &error.message))
                    {
                        unviable.insert(mutant);
                    }
                    left.insert(mutant)
                }
                Region::Function(id) => whole.insert(id),
                Region::File => match files.get_key_value(span.file_name.as_str()) {
                    Some((file, _)) => plain.insert(file.as_str()),
                    None => false,
                },
            };
        }
        if !more {
            bail!(
                "the schemata do not build: {}",
                String::from_utf8_lossy(&ran.stderr).trim()
            );
        }
    }
    bail!("the schemata did not build in {TRIES} tries")
}

/// The policy's features as cargo takes them.
fn features(fast: &Fast) -> Vec<String> {
    if fast.policy.rust.all_features {
        vec!["--all-features".into()]
    } else if fast.policy.rust.features.is_empty() {
        Vec::new()
    } else {
        vec!["--features".into(), fast.policy.rust.features.join(",")]
    }
}

/// The test binaries of the build, with the package each is of.
fn binaries(messages: &[Message], env: &BTreeMap<String, String>) -> Vec<Binary> {
    messages
        .iter()
        .filter(|m| m.reason == "compiler-artifact" && m.profile.as_ref().is_some_and(|p| p.test))
        .filter_map(|m| {
            Some(Binary {
                package: package(&m.package_id),
                path: m.executable.clone()?,
                dir: m.manifest_path.as_deref()?.parent()?.to_path_buf(),
                env: env.clone(),
            })
        })
        .collect()
}

/// The name of the package `id` names, as cargo spells an id:
/// `path+file:///a/b#name@1.0`, or `…/name#1.0` when the name is the
/// directory's.
pub(super) fn package(id: &str) -> String {
    let (url, rest) = id.rsplit_once('#').unwrap_or((id, ""));
    match rest.split_once('@') {
        Some((name, _)) => name.to_string(),
        None => url.rsplit('/').next().unwrap_or(url).to_string(),
    }
}
