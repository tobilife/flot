//! PIT run again, for the changed files it made no mutant of on their
//! changed lines, with its filter of static initializers (`FSTATI`) off.
//! That filter leaves out the code a class's static initialization runs,
//! and what only it calls: a lambda kept in a static field of a type of
//! the project's, as each of commons-cli's `Converter`s, is such code,
//! though the tests run it as any other.
//!
//! What a test caught it ran, and what no test ran is missed, as ever. But
//! a mutant the tests ran and did not catch may be in code that ran once,
//! as the JVM initialized its class, before PIT put the mutant in: it
//! proves nothing, and its file is unproven, naming its lines.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};

use crate::core::mutants::pit::{self, Status};

use super::{changed, maven, named, profiled, quoted, run, Pit, Pitted};

/// Those of `quiet`, each file's class and source, whose changed lines
/// may run as their class is initialized: in a static initializer or a
/// lambda it makes, as `javap` reads the class and those inside it from
/// the build in the project at `dir`. A file whose classes it cannot read
/// is kept, so PIT runs again for it.
fn initializing<'a>(
    pit: &Pit,
    dir: &Path,
    quiet: &BTreeMap<&'a String, &'a (String, String)>,
) -> BTreeMap<&'a String, &'a (String, String)> {
    let log = named(pit.out, pit.project, "javap.log");
    let read = |class: &str| -> Option<Vec<(u32, u32)>> {
        let (package, name) = class.rsplit_once('.').unwrap_or(("", class));
        let at = dir.join("target/classes").join(package.replace('.', "/"));
        let mut files: Vec<String> = std::fs::read_dir(&at)
            .ok()?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|file| {
                file.strip_suffix(".class").is_some_and(|stem| {
                    stem == name
                        || stem
                            .strip_prefix(name)
                            .is_some_and(|rest| rest.starts_with('$'))
                })
            })
            .map(|file| quoted(&at.join(file).to_string_lossy()))
            .collect();
        files.sort();
        if files.is_empty() {
            return None;
        }
        let script = format!(
            "\"${{JAVA_HOME:+$JAVA_HOME/bin/}}javap\" -p -l {}",
            files.join(" ")
        );
        let ran = run(&script, dir, &log, pit.left(), pit.stop).ok()?;
        let text = std::fs::read_to_string(&log).ok()?;
        ran.succeeded().then(|| pit::initialized(&text))
    };
    quiet
        .iter()
        .filter(|(file, (class, _))| {
            read(class).is_none_or(|lines| {
                pit.ranges[file.as_str()].iter().any(|&(from, to)| {
                    lines
                        .iter()
                        .any(|&(first, last)| from <= last && first <= to)
                })
            })
        })
        .map(|(&file, &classes)| (file, classes))
        .collect()
}

/// What a run of PIT with the filter off says of `file`: a reason when it
/// did not run.
fn not_run(file: &str, how: &str) -> (String, String) {
    let reason = format!("PIT made no mutant of its changed lines, and {how} when PIT ran again to mutate what runs as a class is initialized (its filter FSTATI off)");
    (file.to_string(), reason)
}

/// PIT run again in the project at `dir`, whose POM's own text is `pom`,
/// with its filter of static initializers off, for `quiet`, each file's
/// class and source, the mutants of their changed lines added to `pitted`.
pub(super) fn again(
    pit: &Pit,
    dir: &Path,
    pom: &str,
    quiet: &BTreeMap<&String, &(String, String)>,
    pitted: &mut Pitted,
) -> Result<()> {
    let quiet = &initializing(pit, dir, quiet);
    if quiet.is_empty() {
        return Ok(());
    }
    let classes: Vec<&str> = quiet.values().map(|(class, _)| class.as_str()).collect();
    let profile = profiled(pom, &pit.policy.java, &classes, pit.jobs, &["-FSTATI"])?;
    let path = dir.join("pom.xml");
    std::fs::write(&path, profile).with_context(|| format!("cannot write {}", path.display()))?;
    let (ran, reports, log) = maven(pit, dir, "pit-statics")?;
    let read = std::fs::read_to_string(reports.join("mutations.xml"));
    // PIT writes no report when it made no mutant.
    let how = match (ran.timed_out, ran.succeeded()) {
        (true, _) => Some("the budget ran out".to_string()),
        (false, false) => Some(format!("it failed; its log is {}", log.display())),
        (false, true) => None,
    };
    if let Some(how) = how {
        pitted.unmutated.retain(|file| !quiet.contains_key(file));
        let reasons = quiet.keys().map(|file| not_run(file, &how));
        pitted.unproven.extend(reasons);
        return Ok(());
    }
    let reported = pit::reported(&read.unwrap_or_default())?;
    for (&file, &(class, source)) in quiet {
        let mut survived = BTreeSet::new();
        let mut any = false;
        let of = reported
            .iter()
            .filter(|r| pit::of_file(r, file, class) && changed(&pit.ranges[file], r.line));
        for mutant in of {
            any = true;
            match mutant.status {
                Status::Tested(result) => pitted
                    .tested
                    .each
                    .push(pit::each(file, mutant, result, source)?),
                Status::Survived | Status::Untested => {
                    survived.insert(mutant.line);
                }
            }
        }
        if any {
            pitted.unmutated.retain(|unmutated| unmutated != file);
        }
        if !survived.is_empty() {
            let lines: Vec<String> = survived.iter().map(u32::to_string).collect();
            let noun = if lines.len() == 1 { "line" } else { "lines" };
            let reason = format!("its mutants on {noun} {} are of code PIT mutates only with its filter of static initializers (FSTATI) off, and no test caught them: a class's static initializer runs once in a JVM, before PIT puts a mutant in, so they may never have run", lines.join(", "));
            pitted.unproven.push((file.clone(), reason));
        }
    }
    Ok(())
}
