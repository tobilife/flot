//! What cargo-mutants' run comes to, cut short by the budget or not.

use std::collections::BTreeSet;

use crate::core::mutants::{Outcome, Tested};
use crate::engine::gate::{Listed, OutOfTime, Ran};

use super::after;

/// Three mutants listed, of lines 1 to 3 of `src/a.rs`.
fn listed() -> Vec<Listed> {
    (1..=3)
        .map(|line| {
            let at = serde_json::json!({"line": line, "column": 1});
            serde_json::from_value(serde_json::json!({
                "name": format!("src/a.rs:{line}:1: replace a with {line}"),
                "file": "src/a.rs",
                "span": {"start": at, "end": at},
                "diff": "",
            }))
            .unwrap()
        })
        .collect()
}

/// cargo-mutants caught the `index`th mutant listed.
fn caught(listed: &[Listed], index: usize) -> Outcome {
    Outcome {
        mutant: listed[index].mutant.clone(),
        tested: Tested::Caught,
        diff_path: None,
    }
}

/// The names of the `indexes`th mutants listed.
fn names(listed: &[Listed], indexes: &[usize]) -> Vec<String> {
    indexes
        .iter()
        .map(|&index| listed[index].mutant.name.clone())
        .collect()
}

fn cut() -> Option<OutOfTime> {
    Some(OutOfTime("the gate ran past its budget".into()))
}

#[test]
fn a_run_the_budget_cut_short_leaves_the_rest_untested_once_one_was_tested() {
    let listed = listed();
    let none = BTreeSet::new();
    // The schemata caught none; cargo-mutants tested the first.
    let ran = Ran {
        outcomes: vec![caught(&listed, 0)],
        cut: cut(),
    };
    let (again, untested) = after(&listed, &none, &names(&listed, &[0, 1, 2]), ran).unwrap();
    assert_eq!(again, [caught(&listed, 0)]);
    assert_eq!(untested, [1, 2]);
    // The schemata caught the second; cargo-mutants tested none of the rest.
    let schemata = BTreeSet::from([1]);
    let ran = Ran {
        outcomes: Vec::new(),
        cut: cut(),
    };
    let (again, untested) = after(&listed, &schemata, &names(&listed, &[0, 2]), ran).unwrap();
    assert!(again.is_empty());
    assert_eq!(untested, [0, 2]);
    // Nothing tested at all shows nothing.
    let ran = Ran {
        outcomes: Vec::new(),
        cut: cut(),
    };
    let error = after(&listed, &none, &names(&listed, &[0, 1, 2]), ran).unwrap_err();
    assert_eq!(error.to_string(), "the gate ran past its budget");
    // A mutant tested again, that the schemata caught, stays theirs.
    let ran = Ran {
        outcomes: vec![caught(&listed, 1)],
        cut: cut(),
    };
    let (again, untested) = after(&listed, &schemata, &names(&listed, &[0, 2]), ran).unwrap();
    assert!(again.is_empty());
    assert_eq!(untested, [0, 2]);
}

#[test]
fn a_run_not_cut_short_tests_every_mutant_it_was_given() {
    let listed = listed();
    let none = BTreeSet::new();
    let ran = Ran {
        outcomes: vec![caught(&listed, 0), caught(&listed, 2)],
        cut: None,
    };
    let (again, untested) = after(&listed, &none, &names(&listed, &[0, 2]), ran).unwrap();
    assert_eq!(again.len(), 2);
    assert!(untested.is_empty());
    let ran = Ran {
        outcomes: vec![caught(&listed, 0)],
        cut: None,
    };
    let error = after(&listed, &none, &names(&listed, &[0, 2]), ran).unwrap_err();
    assert_eq!(
        error.to_string(),
        "cargo-mutants did not test src/a.rs:3:1: replace a with 3"
    );
}
