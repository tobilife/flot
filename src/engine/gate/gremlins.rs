//! gremlins testing the mutants of a change to Go: in the module's
//! directory of a checkout of HEAD outside the work tree. gremlins takes
//! the lines to mutate as those a git diff adds since a commit, so the
//! module is made a repository there whose one commit has each changed
//! file without its changed lines: since it, the diff adds those alone.
//! It is run twice: once dry, to list the mutants and run the tests
//! unmutated, and once to test them.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::core::gate::Policy;
use crate::core::mutants::gremlins::{self, Reported, Status};
use crate::engine::exec::StopSignal;

use super::scratch::{named, run, tail, Scratch};
use super::stryker::Tested;
use super::{past_budget, Step, Told};

/// How gremlins tests the mutants of one module.
pub struct Gremlins<'a> {
    pub policy: &'a Policy,
    /// The module's directory, relative to the top of the work tree.
    pub module: &'a str,
    /// The lines of each file to mutate, as runs of first and last line,
    /// each file relative to the module.
    pub ranges: &'a BTreeMap<String, Vec<(u32, u32)>>,
    /// Where it writes its logs.
    pub out: &'a Path,
    pub jobs: usize,
    /// When the gate's budget runs out.
    pub deadline: Instant,
    pub stop: &'a StopSignal,
    pub tell: &'a Told<'a>,
}

impl Gremlins<'_> {
    fn left(&self) -> std::time::Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

/// git's variables, which would point it at another repository than the
/// one made for gremlins.
const GITS: &str = "unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY";

/// The mutators gremlins runs: every one it has, its defaults and those it
/// leaves off: `&&` and `||`, `break` and `continue`, the bitwise
/// operators and their assignments, and `+=` and the like, each swapped,
/// and `+=` and the like made `=`. A change to how bits are put together
/// is code a test should catch, as much as one to arithmetic.
const MUTATORS: &str = "--invert-logical --invert-loopctrl --invert-bitwise --invert-bwassign --invert-assignments --remove-self-assignments";

/// gremlins' name and version in the module at `module` of the checkout,
/// as `gremlins 0.7.0`; `gremlins dev` for one built without its version
/// whose binary does not say it either.
pub fn version(
    scratch: &Scratch,
    module: &str,
    policy: &Policy,
    out: &Path,
    deadline: Instant,
    stop: &StopSignal,
) -> Result<String> {
    let log = named(out, module, "gremlins-version.log");
    let command = &policy.go.gremlins;
    let first = command.split_whitespace().next().unwrap_or_default();
    let script =
        format!("{command} --version || exit 1\ngo version -m \"$(command -v {first})\" || true");
    let left = deadline.saturating_duration_since(Instant::now());
    let ran = run(&script, &scratch.at(module), &log, left, stop)?;
    let printed = std::fs::read_to_string(&log).unwrap_or_default();
    match versioned(&printed) {
        Some(version) if ran.succeeded() => Ok(format!("gremlins {version}")),
        _ => {
            let module = match module {
                "" => "the module".to_string(),
                module => format!("the module in {module}"),
            };
            bail!("gremlins is not installed for {module}: `go install github.com/go-gremlins/gremlins/cmd/gremlins@latest`, or name how to run it in the policy's `go.gremlins`");
        }
    }
}

/// gremlins' version in what `--version` and `go version -m` printed: the
/// module's, as the binary records it, else as gremlins says it.
fn versioned(printed: &str) -> Option<String> {
    let said = printed
        .lines()
        .find_map(|line| line.trim().strip_prefix("gremlins version "))?;
    let built = printed.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some("mod"), Some("github.com/go-gremlins/gremlins"), Some(version)) => {
                Some(version.trim_start_matches('v').to_string())
            }
            _ => None,
        }
    });
    let said = said.split_whitespace().next()?.trim_start_matches('v');
    Some(built.unwrap_or_else(|| said.to_string()))
}

/// `text` without the lines of `ranges`, runs of first and last line.
fn without(text: &str, ranges: &[(u32, u32)]) -> String {
    text.split_inclusive('\n')
        .enumerate()
        .filter(|(at, _)| {
            let line = *at as u32 + 1;
            !ranges
                .iter()
                .any(|(from, to)| (*from..=*to).contains(&line))
        })
        .map(|(_, line)| line)
        .collect()
}

/// The module at `dir` made a repository whose commit has each file of
/// `ranges` without the lines of its runs, the files left as they were.
fn based(gremlins: &Gremlins, dir: &Path) -> Result<()> {
    let mut texts = Vec::new();
    for (file, runs) in gremlins.ranges {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        std::fs::write(&path, without(&text, runs))
            .with_context(|| format!("cannot write {}", path.display()))?;
        texts.push((path, text));
    }
    let files: Vec<String> = gremlins.ranges.keys().map(|f| super::quoted(f)).collect();
    let script = format!(
        "{GITS}\ngit init -q . && git add -f -- {} && git -c user.name=flot -c user.email=flot@localhost -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -q --no-verify -m 'the lines gremlins mutates, taken out'",
        files.join(" ")
    );
    let log = named(gremlins.out, gremlins.module, "gremlins-base.log");
    let ran = run(&script, dir, &log, gremlins.left(), gremlins.stop)?;
    for (path, text) in texts {
        std::fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))?;
    }
    if !ran.succeeded() {
        bail!(
            "cannot give gremlins the lines to mutate: git failed; {}",
            tail(&log)
        );
    }
    Ok(())
}

/// What testing each mutant of the changed lines came to, in the
/// checkout's module: once the budget stops it, what it had tested.
pub fn test(gremlins: &Gremlins, scratch: &Scratch) -> Result<Tested> {
    let (policy, out, module) = (gremlins.policy, gremlins.out, gremlins.module);
    let dir = scratch.at(module);
    // gremlins given no line to mutate mutates every line.
    if gremlins.ranges.is_empty() {
        return Ok(Tested {
            each: Vec::new(),
            untested: Vec::new(),
        });
    }
    (gremlins.tell)(&Step::Gremlins {
        files: gremlins.ranges.len(),
    });
    based(gremlins, &dir)?;
    let command = &policy.go.gremlins;
    let log = named(out, module, "gremlins-list.log");
    let script = format!("{GITS}\n{command} unleash --dry-run --diff HEAD {MUTATORS} .");
    let ran = run(&script, &dir, &log, gremlins.left(), gremlins.stop)?;
    if ran.timed_out {
        let while_ = "gremlins listed the mutants and ran the tests unmutated";
        return Err(past_budget(policy, while_).into());
    }
    if !ran.succeeded() {
        bail!(
            "gremlins failed listing the mutants or running the tests unmutated; {}",
            tail(&log)
        );
    }
    let listed = gremlins::reported(&std::fs::read_to_string(&log).unwrap_or_default());
    let runnable = listed.iter().any(|r| r.status == Status::Runnable);
    let reported = match runnable {
        true => {
            let log = named(out, module, "gremlins.log");
            let script = format!(
                "{GITS}\n{command} unleash --diff HEAD {MUTATORS} --workers {} .",
                gremlins.jobs
            );
            let ran = run(&script, &dir, &log, gremlins.left(), gremlins.stop)?;
            if !ran.timed_out && !ran.succeeded() {
                bail!("gremlins failed; {}", tail(&log));
            }
            let reported = gremlins::reported(&std::fs::read_to_string(&log).unwrap_or_default());
            if ran.timed_out && reported.is_empty() {
                let while_ = format!(
                    "gremlins tested the mutants, before it had tested any; its log is {}",
                    log.display()
                );
                return Err(past_budget(policy, &while_).into());
            }
            Some((reported, ran.timed_out))
        }
        false => None,
    };
    judged(&dir, &listed, reported)
}

/// What each mutant `listed` came to, as gremlins `reported` it once it
/// tested them, and whether its budget stopped it; a mutant no test covers
/// is listed as missed already.
fn judged(
    dir: &Path,
    listed: &[Reported],
    reported: Option<(Vec<Reported>, bool)>,
) -> Result<Tested> {
    let mut tested = Tested {
        each: Vec::new(),
        untested: Vec::new(),
    };
    let mut sources = BTreeMap::new();
    let (reported, stopped) = reported.unwrap_or_default();
    for mutant in listed {
        let source = match sources.get(&mutant.file) {
            Some(source) => source,
            None => {
                let path = dir.join(&mutant.file);
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("cannot read {}", path.display()))?;
                sources.entry(mutant.file.clone()).or_insert(text)
            }
        };
        let same = |r: &&Reported| {
            (&r.file, r.line, r.column, &r.kind)
                == (&mutant.file, mutant.line, mutant.column, &mutant.kind)
        };
        let status = match mutant.status {
            Status::Runnable => reported.iter().find(same).map(|r| r.status),
            status => Some(status),
        };
        match status {
            Some(Status::Tested(result)) => {
                tested
                    .each
                    .push(gremlins::each(&mutant.file, mutant, result, source)?)
            }
            Some(Status::Skipped) => {}
            Some(Status::Runnable) | None => {
                let (mutation, _, _) = gremlins::change(mutant, source)?;
                if !stopped {
                    bail!(
                        "gremlins never tested {}:{}: {mutation}",
                        mutant.file,
                        mutant.line
                    );
                }
                tested
                    .untested
                    .push((mutant.file.clone(), mutant.line, mutation));
            }
        }
    }
    Ok(tested)
}

#[cfg(test)]
mod tests;
