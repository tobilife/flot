//! Testing a step's proof against mutants: the mutation run, and its report
//! judged against the allow list the proof read.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::core::digest;
use crate::core::flow::{Mutants, ResolvedBudget, Step};
use crate::core::metrics::Metrics;
use crate::core::mutants;
use crate::core::receipt::FileDigest;
use crate::engine::capacity;
use crate::engine::claims::{Judged, Mutation};
use crate::engine::exec;
use crate::engine::git::Git;
use crate::engine::keying::{self, Facts};
use crate::engine::runner::{RunOptions, Runner};

mod estimate;

use super::scratch::Scratch;
use super::verify::Place;

impl Runner<'_> {
    /// What `step`'s mutation tester finds of its proof: run from the flow
    /// root with `$FLOT_MUTANTS_DIR`, an empty directory for its report, and
    /// `$FLOT_PROOFS_FROM`, the commit proofs are checked against, when there
    /// is one, with `$FLOT_CHANGES`, the diff since it without what it only
    /// moves. Each process it starts may hold [`capacity::MEMORY`], or the
    /// MiB `$FLOT_MUTANT_MEMORY_MB` of the step's or flot's environment
    /// says, and `$CARGO_MUTANTS_JOBS`, unless set, tests as many mutants at
    /// once as the cores and the memory free for that many allow, up to
    /// [`capacity::MOST_JOBS`]. Its report
    /// is judged against the allow list as the proof read it, and only while
    /// the run left the files the verdict judged as they were: the outputs
    /// as recorded and the proof inputs as `after` has them. That run counts
    /// as the step's spend. With a `list` command first, it is not started
    /// when its mutants, each as long as the proof took, `proof_took`, would
    /// go past the budget.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mutated(
        &self,
        step: &Step,
        after: &Facts,
        files: &[FileDigest],
        budget: ResolvedBudget,
        proof_took: Duration,
        options: &RunOptions,
        escaped: &mut Vec<exec::Escaped>,
    ) -> (Mutation, Option<Metrics>, Vec<String>) {
        let mutants = step
            .mutants
            .as_ref()
            .expect("a step that tests mutants declares them");
        let ran = (|| -> Result<_> {
            let scratch = Scratch::new(self.store.root(), "mutants")?;
            let dir = scratch.path.join("out");
            std::fs::create_dir_all(&dir)
                .with_context(|| format!("cannot create {}", dir.display()))?;
            let commit = self.baseline.map(|baseline| baseline.commit.clone());
            let mut extra = vec![("FLOT_MUTANTS_DIR", dir.to_string_lossy().into_owned())];
            let (mut moved, mut read) = (None, None);
            if let Some(commit) = &commit {
                extra.push(("FLOT_PROOFS_FROM", commit.clone()));
                let changes = scratch.path.join("changes.diff");
                let whole =
                    Git::open(&self.root)?.diff_since(commit, &scratch.path.join("index"))?;
                let changed: Vec<String> = mutants::files(&whole)
                    .context("cannot read what git says changed since the proofs' commit")?
                    .into_iter()
                    .map(|file| file.path)
                    .collect();
                let reads: Vec<String> = changed
                    .into_iter()
                    .filter(|path| reads_any(step, std::slice::from_ref(path)))
                    .collect();
                if reads.is_empty() {
                    return Ok((
                        Mutation::Unchanged {
                            command: mutants.run.clone(),
                            commit: commit.clone(),
                            output_digest: self.store.put_bytes(b"")?,
                        },
                        None,
                        Vec::new(),
                    ));
                }
                let diff = mutants::changes(&whole)
                    .context("cannot read what git says changed since the proofs' commit")?;
                moved = Some(estimate::moved(&whole, &diff));
                read = Some(reads);
                std::fs::write(&changes, mutants::in_diff(&diff))
                    .with_context(|| format!("cannot write {}", changes.display()))?;
                extra.push(("FLOT_CHANGES", changes.to_string_lossy().into_owned()));
            }
            let ours = std::env::var("FLOT_MUTANT_MEMORY_MB").ok();
            let mib = step.env.get("FLOT_MUTANT_MEMORY_MB").or(ours.as_ref());
            let memory = capacity::memory(mib.map(String::as_str))?;
            let ours = std::env::var("CARGO_MUTANTS_JOBS").ok();
            let jobs = match step.env.get("CARGO_MUTANTS_JOBS").or(ours.as_ref()) {
                // cargo-mutants reads it; one it cannot is its to refuse.
                Some(jobs) => jobs.trim().parse().unwrap_or(1),
                None => {
                    let cores = std::thread::available_parallelism().map_or(1, usize::from);
                    let jobs = capacity::jobs(cores, capacity::available(), memory);
                    extra.push(("CARGO_MUTANTS_JOBS", jobs.to_string()));
                    jobs
                }
            };
            let limits = exec::Limits {
                memory: Some(memory),
                ..exec::Limits::of(budget)
            };
            if let Some(list) = &mutants.list {
                let mut env = self.step_env(step);
                env.extend(
                    extra
                        .iter()
                        .map(|(name, value)| (name.to_string(), value.clone())),
                );
                let listed =
                    exec::run_confined(list, &self.root, &env, limits, &options.stop, None, None)
                        .context("the mutants' listing could not start")?;
                if !listed.succeeded() {
                    anyhow::bail!(
                        "the mutants' listing {}: {}",
                        match listed.exit_code {
                            Some(code) => format!("exited {code}"),
                            None => "was stopped".into(),
                        },
                        String::from_utf8_lossy(&listed.stderr).trim()
                    );
                }
                let listed = String::from_utf8_lossy(&listed.stdout);
                let cost = estimate::estimate(&listed, proof_took, jobs);
                if let Some(told) =
                    estimate::past_budget(&cost, budget.timeout_secs, proof_took, jobs, moved)
                {
                    return Ok((Mutation::PastBudget(told), None, Vec::new()));
                }
            }
            let (run, metrics, notes) = self.prove_with(
                step,
                &mutants.run,
                Place::Work,
                &extra,
                limits,
                options,
                escaped,
            )?;
            let mut changed = self.changed_outputs(step, files);
            changed.extend(keying::changed_paths(
                &after.verify_inputs,
                &self.facts(step).verify_inputs,
            ));
            changed.sort();
            changed.dedup();
            let report_path = dir.join(&mutants.report);
            let (report_digest, judged) = match std::fs::read(&report_path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let how = match run.exit_code {
                        Some(0) => "succeeded".to_string(),
                        Some(code) => format!("exited {code}"),
                        None => "was stopped".to_string(),
                    };
                    (
                        None,
                        Err(format!(
                            "the run {how} and wrote no report at $FLOT_MUTANTS_DIR/{}",
                            mutants.report
                        )),
                    )
                }
                Err(error) => (
                    None,
                    Err(format!(
                        "cannot read $FLOT_MUTANTS_DIR/{}: {error}",
                        mutants.report
                    )),
                ),
                Ok(report) => (
                    Some(self.store.put_bytes(&report)?),
                    self.judge(mutants, &report, &report_path, after)
                        .map(Box::new)
                        .map_err(|error| format!("{error:#}")),
                ),
            };
            Ok((
                Mutation::Ran {
                    command: mutants.run.clone(),
                    commit,
                    run,
                    report_digest,
                    judged,
                    changed,
                    read,
                },
                metrics,
                notes,
            ))
        })();
        match ran {
            Ok((mutation, metrics, notes)) => (
                mutation,
                metrics,
                notes
                    .into_iter()
                    .map(|note| format!("testing mutants, {note}"))
                    .collect(),
            ),
            Err(error) => (Mutation::Unchecked(format!("{error:#}")), None, Vec::new()),
        }
    }

    /// The mutation report at `path`, its survivors split by the allow list
    /// the proof read, as `after` records it.
    fn judge(
        &self,
        mutants: &Mutants,
        report: &[u8],
        path: &Path,
        after: &Facts,
    ) -> Result<Judged> {
        // cargo-mutants lists the mutants it was to test beside its outcomes.
        let planned = path
            .parent()
            .map(|dir| dir.join("mutants.json"))
            .and_then(|planned| std::fs::read(planned).ok());
        let root = std::fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        let source = |file: &str| -> Option<String> {
            if !crate::core::flow::is_contained(file) {
                return None;
            }
            std::fs::read_to_string(self.root.join(file)).ok()
        };
        let dir = path.parent().unwrap_or(Path::new("."));
        let log = |file: &str| -> Option<Vec<u8>> {
            if !crate::core::flow::is_contained(file) {
                return None;
            }
            std::fs::read(dir.join(file)).ok()
        };
        let read = mutants::read_report(report, planned.as_deref(), &source, &log, &root)?;
        let allowed = match &mutants.allow {
            None => Vec::new(),
            Some(allow) => match after.verify_inputs.iter().find(|file| &file.path == allow) {
                // No allow list: nothing is allowed.
                None => Vec::new(),
                Some(file) => {
                    let text = std::fs::read(self.root.join(allow))
                        .with_context(|| format!("cannot read {allow}"))?;
                    if digest::bytes(&text) != file.digest {
                        anyhow::bail!("{allow} changed since the proof ran");
                    }
                    let text =
                        String::from_utf8(text).with_context(|| format!("{allow} is not UTF-8"))?;
                    mutants::read_allow(&text).with_context(|| format!("in {allow}"))?
                }
            },
        };
        let (survived, allowed) = mutants::judge(read.survived, &allowed);
        Ok(Judged {
            caught: read.caught,
            untested: read.untested,
            survived,
            allowed,
            timed_out: read.timed_out,
            out_of_memory: read.out_of_memory,
            left_out: read.left_out,
        })
    }
}

/// Whether `step` reads any of `paths`: its inputs or its proof's. A step
/// that declares no inputs is taken to read every file.
fn reads_any(step: &Step, paths: &[String]) -> bool {
    if step.inputs.is_empty() {
        return true;
    }
    let patterns: Vec<glob::Pattern> = step
        .inputs
        .iter()
        .chain(&step.proof_inputs())
        .filter_map(|pattern| glob::Pattern::new(pattern).ok())
        .collect();
    paths.iter().any(|path| {
        patterns
            .iter()
            .any(|pattern| pattern.matches_with(path, keying::match_options()))
    })
}
