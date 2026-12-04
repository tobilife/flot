//! What StrykerJS had tested when the budget stopped it, from the events
//! its event recorder writes as they come: the mutants it planned, and
//! each it had tested.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    mutant_plans: Vec<Planned>,
}

#[derive(Deserialize)]
struct Planned {
    plan: String,
    mutant: Mutant,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mutant {
    id: String,
    file_name: String,
    mutator_name: String,
    #[serde(default)]
    replacement: Option<String>,
    location: Value,
    #[serde(default)]
    status: Option<String>,
}

impl Mutant {
    /// What it does, as the gate names a mutation: `MutatorName: replacement`.
    fn mutation(&self) -> String {
        match &self.replacement {
            Some(replacement) => format!("{}: {replacement}", self.mutator_name),
            None => self.mutator_name.clone(),
        }
    }
}

/// What StrykerJS had tested: a report of the mutation testing report
/// schema of each mutant it had, and each it planned and had not, as its
/// file, line and mutation.
pub struct Partial {
    pub report: Value,
    pub untested: Vec<(String, u32, String)>,
}

/// The file at `name`, as StrykerJS names it, relative to `project`, where
/// it ran: refused when it is outside.
fn relative(name: &str, project: &Path) -> Result<String> {
    let path = Path::new(name);
    let canonical = std::fs::canonicalize(project).ok();
    let within = path
        .strip_prefix(project)
        .ok()
        .or_else(|| path.strip_prefix(canonical.as_deref()?).ok());
    match within {
        Some(within) => Ok(within.to_string_lossy().replace('\\', "/")),
        None => bail!("StrykerJS names {name}, outside the project it ran in"),
    }
}

/// What the events in `dir` say StrykerJS, run in `project`, had tested,
/// each file's source read from `sources`; none when it had not planned
/// the mutants. An event cut short as StrykerJS was stopped is left out,
/// and its mutant counted untested.
pub fn partial(dir: &Path, project: &Path, sources: &Path) -> Result<Option<Partial>> {
    let mut names: Vec<_> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect(),
        Err(_) => return Ok(None),
    };
    names.sort();
    let read = |name: &str| std::fs::read(dir.join(name)).ok();
    let mut plan = None;
    let mut tested = Vec::new();
    for name in &names {
        if name.ends_with("-onMutationTestingPlanReady.json") {
            plan = read(name).and_then(|bytes| serde_json::from_slice::<Plan>(&bytes).ok());
        } else if name.ends_with("-onMutantTested.json") {
            let mutant = read(name).and_then(|bytes| serde_json::from_slice::<Mutant>(&bytes).ok());
            tested.extend(mutant.filter(|mutant| mutant.status.is_some()));
        }
    }
    let Some(plan) = plan else {
        return Ok(None);
    };
    let mut files: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for mutant in &tested {
        seen.insert(mutant.id.clone());
        files
            .entry(relative(&mutant.file_name, project)?)
            .or_default()
            .push(json!({
                "id": mutant.id,
                "mutatorName": mutant.mutator_name,
                "replacement": mutant.replacement,
                "location": mutant.location,
                "status": mutant.status,
            }));
    }
    let mut report = serde_json::Map::new();
    for (file, mutants) in files {
        let source = std::fs::read_to_string(sources.join(&file))
            .with_context(|| format!("cannot read {file}, which StrykerJS tested"))?;
        report.insert(file, json!({ "source": source, "mutants": mutants }));
    }
    let mut untested = Vec::new();
    for Planned { plan, mutant } in plan.mutant_plans {
        let ignored = plan == "EarlyResult" && mutant.status.as_deref() == Some("Ignored");
        if ignored || seen.contains(&mutant.id) {
            continue;
        }
        // A plan's lines count from 0, a report's from 1.
        let line = mutant.location["start"]["line"].as_u64().unwrap_or(0) as u32 + 1;
        untested.push((
            relative(&mutant.file_name, project)?,
            line,
            mutant.mutation(),
        ));
    }
    Ok(Some(Partial {
        report: json!({ "schemaVersion": "2", "files": report }),
        untested,
    }))
}

#[cfg(test)]
mod tests;
