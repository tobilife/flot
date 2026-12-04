//! Reading what StrykerJS had tested from its events, as they are written.

use serde_json::json;

use crate::core::mutants::{each_of_report, Tested};

use super::partial;

/// A mutant as StrykerJS's events name it, in `project`, on `line`.
fn mutant(project: &std::path::Path, id: &str, line: u32) -> serde_json::Value {
    json!({
        "id": id,
        "fileName": project.join("src/a.ts"),
        "mutatorName": "BooleanLiteral",
        "replacement": "false",
        "location": { "start": { "line": line, "column": 11 }, "end": { "line": line, "column": 15 } },
    })
}

#[test]
fn what_was_tested_is_a_report_and_what_was_planned_and_not_is_untested() {
    let dir = tempfile::tempdir().unwrap();
    let (events, project, sources) = (
        dir.path().join("events"),
        dir.path().join("project"),
        dir.path().join("sources"),
    );
    for path in [&events, &project, &sources.join("src")] {
        std::fs::create_dir_all(path).unwrap();
    }
    std::fs::write(
        sources.join("src/a.ts"),
        "const a = true;\nconst b = true;\n",
    )
    .unwrap();
    let mut ignored = mutant(&project, "2", 1);
    ignored["status"] = json!("Ignored");
    // Known before it runs, but reported only as it is: untested until.
    let mut uncovered = mutant(&project, "3", 0);
    uncovered["status"] = json!("NoCoverage");
    uncovered["replacement"] = json!("true");
    // A plan's lines count from 0.
    let plan = json!({ "mutantPlans": [
        { "plan": "Run", "mutant": mutant(&project, "0", 0) },
        { "plan": "Run", "mutant": mutant(&project, "1", 1) },
        { "plan": "EarlyResult", "mutant": ignored },
        { "plan": "EarlyResult", "mutant": uncovered },
    ]});
    let mut killed = mutant(&project, "0", 1);
    killed["status"] = json!("Killed");
    let write = |name: &str, value: &serde_json::Value| {
        std::fs::write(events.join(name), serde_json::to_vec(value).unwrap()).unwrap();
    };
    write("00000-onDryRunCompleted.json", &json!({}));
    write("00001-onMutationTestingPlanReady.json", &plan);
    write("00002-onMutantTested.json", &killed);
    // Cut short as StrykerJS was stopped: not tested.
    std::fs::write(
        events.join("00003-onMutantTested.json"),
        "{\"id\":\"1\",\"fi",
    )
    .unwrap();
    let partial = partial(&events, &project, &sources).unwrap().unwrap();
    assert_eq!(
        partial.untested,
        [
            (
                "src/a.ts".to_string(),
                2,
                "BooleanLiteral: false".to_string()
            ),
            (
                "src/a.ts".to_string(),
                1,
                "BooleanLiteral: true".to_string()
            )
        ]
    );
    let each = each_of_report(partial.report).unwrap();
    let said: Vec<(&str, u32, &str, Tested)> = each
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.tested))
        .collect();
    assert_eq!(
        said,
        [("src/a.ts", 1, "BooleanLiteral: false", Tested::Caught)]
    );
    assert_eq!(each[0].diff, "-    true\n+    false\n");
}

#[test]
fn no_plan_yet_is_nothing_to_judge_and_a_file_outside_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let events = dir.path().join("events");
    assert!(partial(&events, dir.path(), dir.path()).unwrap().is_none());
    std::fs::create_dir_all(&events).unwrap();
    std::fs::write(events.join("00000-onDryRunCompleted.json"), "{}").unwrap();
    assert!(partial(&events, dir.path(), dir.path()).unwrap().is_none());
    let elsewhere = tempfile::tempdir().unwrap();
    let plan =
        json!({ "mutantPlans": [{ "plan": "Run", "mutant": mutant(elsewhere.path(), "0", 0) }] });
    std::fs::write(
        events.join("00001-onMutationTestingPlanReady.json"),
        serde_json::to_vec(&plan).unwrap(),
    )
    .unwrap();
    let refused = partial(&events, &dir.path().join("project"), dir.path());
    assert!(format!("{:#}", refused.err().unwrap()).ends_with("outside the project it ran in"),);
}
