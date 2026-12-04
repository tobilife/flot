//! Each mutant a mutation testing report holds, as the gate judges it:
//! where it is, what it does, the code it replaces, and what testing it
//! came to.

use anyhow::{bail, Context, Result};

use super::super::place::span;
use super::super::Tested;
use super::SchemaReport;
use crate::core::digest;
use crate::core::flow::is_contained;

/// One mutant of a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Each {
    /// Its file, relative to where the tester ran.
    pub file: String,
    pub line: u32,
    /// What it does, as `MutatorName: replacement`.
    pub mutation: String,
    /// Digest of the code it replaces, which stays as other code moves.
    pub code: String,
    /// The code it replaces and what replaces it, as a diff of the lines.
    pub diff: String,
    pub tested: Tested,
}

/// Each mutant `value`, a mutation testing report of version 1 or 2,
/// holds, but those its tester ignored by its configuration: refused when
/// one was never tested, has a status it does not know, is placed outside
/// its source, or is of a file outside where the tester ran.
pub fn each(value: serde_json::Value) -> Result<Vec<Each>> {
    let report: SchemaReport =
        serde_json::from_value(value).context("the mutation testing report is malformed")?;
    let major = report.schema_version.split('.').next().unwrap_or_default();
    if !matches!(major, "1" | "2") {
        bail!(
            "the mutation testing report is of schema version {}; flot reads versions 1 and 2",
            report.schema_version
        );
    }
    let mut found = Vec::new();
    for (path, file) in &report.files {
        if !is_contained(path) {
            bail!("the report names {path}, outside where the tester ran");
        }
        for mutant in &file.mutants {
            let tested = match mutant.status.as_str() {
                "Killed" => Tested::Caught,
                // No test ran the code: none caught it.
                "Survived" | "NoCoverage" => Tested::Missed,
                "Timeout" => Tested::Timeout,
                "CompileError" | "RuntimeError" => Tested::Unviable,
                "Ignored" => continue,
                "Pending" => bail!("mutant {} of {path} was never tested", mutant.id),
                other => bail!(
                    "mutant {} of {path} has the unknown status `{other}`",
                    mutant.id
                ),
            };
            let (start, end) = (&mutant.location.start, &mutant.location.end);
            let code = span(
                &file.source,
                (start.line, start.column),
                (end.line, end.column),
            )
            .with_context(|| {
                format!(
                    "mutant {} of {path} is placed outside its source",
                    mutant.id
                )
            })?;
            let replacement = mutant.replacement.clone().unwrap_or_default();
            let lines = |sign: char, text: &str| -> String {
                text.lines()
                    .map(|line| format!("{sign}    {line}\n"))
                    .collect()
            };
            found.push(Each {
                file: path.replace('\\', "/"),
                line: start.line,
                mutation: match &mutant.replacement {
                    Some(replacement) => format!("{}: {replacement}", mutant.mutator_name),
                    None => mutant.mutator_name.clone(),
                },
                code: digest::bytes(code.as_bytes()),
                diff: lines('-', &code) + &lines('+', &replacement),
                tested,
            });
        }
    }
    found.sort_by(|a, b| (&a.file, a.line, &a.mutation).cmp(&(&b.file, b.line, &b.mutation)));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{each, Tested};

    fn report(status: &str) -> serde_json::Value {
        let at = |line, column| json!({"line": line, "column": column});
        let mutant = |id: &str, name: &str, replacement: &str, status: &str| {
            json!({
                "id": id, "mutatorName": name, "replacement": replacement, "status": status,
                "location": {"start": at(2, 10), "end": at(2, 19)},
            })
        };
        json!({
            "schemaVersion": "1.0",
            "files": {"src/age.ts": {
                "source": "export function isAdult(age: number): boolean {\n  return age >= 18;\n}\n",
                "mutants": [
                    mutant("3", "EqualityOperator", "age < 18", "Killed"),
                    mutant("0", "ConditionalExpression", "true", status),
                    mutant("1", "ConditionalExpression", "false", "CompileError"),
                    mutant("2", "EqualityOperator", "age > 18", "Ignored"),
                ],
            }},
        })
    }

    #[test]
    fn each_mutant_of_a_report_but_those_ignored_is_judged() {
        let found = each(report("Survived")).unwrap();
        let said: Vec<(&str, u32, &str, Tested)> = found
            .iter()
            .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.tested))
            .collect();
        assert_eq!(
            said,
            [
                (
                    "src/age.ts",
                    2,
                    "ConditionalExpression: false",
                    Tested::Unviable
                ),
                (
                    "src/age.ts",
                    2,
                    "ConditionalExpression: true",
                    Tested::Missed
                ),
                (
                    "src/age.ts",
                    2,
                    "EqualityOperator: age < 18",
                    Tested::Caught
                ),
            ]
        );
        assert_eq!(found[1].diff, "-    age >= 18\n+    true\n");
        assert_eq!(found[1].code, crate::core::digest::bytes(b"age >= 18"));
        for (status, tested) in [
            ("NoCoverage", Tested::Missed),
            ("Timeout", Tested::Timeout),
            ("RuntimeError", Tested::Unviable),
        ] {
            assert_eq!(each(report(status)).unwrap()[1].tested, tested, "{status}");
        }
    }

    #[test]
    fn a_report_not_wholly_tested_or_not_of_the_tree_is_refused() {
        let refused = |value| each(value).unwrap_err().to_string();
        assert_eq!(
            refused(report("Pending")),
            "mutant 0 of src/age.ts was never tested"
        );
        assert_eq!(
            refused(report("Odd")),
            "mutant 0 of src/age.ts has the unknown status `Odd`"
        );
        let mut outside = report("Killed");
        let file = outside["files"]["src/age.ts"].take();
        outside["files"] = json!({"/etc/age.ts": file});
        assert_eq!(
            refused(outside),
            "the report names /etc/age.ts, outside where the tester ran"
        );
        let mut misplaced = report("Killed");
        misplaced["files"]["src/age.ts"]["source"] = json!("x");
        assert_eq!(
            refused(misplaced),
            "mutant 3 of src/age.ts is placed outside its source"
        );
        let mut newer = report("Killed");
        newer["schemaVersion"] = json!("3.0");
        assert!(refused(newer).contains("of schema version 3.0"));
    }
}
