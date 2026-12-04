//! What a gate tells as it goes: what it judges and where it writes, its
//! mutants, and each step and count of the schemata and of cargo-mutants.

use std::sync::Mutex;

use super::super::{gate, Request, Step};
use super::Fixture;

#[test]
fn a_gate_tells_each_step_as_it_comes_to_it() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn is_adult(age: u32) -> bool {\n    age >= 18\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn an_adult_is_one() {\n        assert!(super::is_adult(30));\n    }",
    );
    fixture.commit("is_adult, with a weak test");
    let heard = Mutex::new(Vec::new());
    let listen = |step: &Step| heard.lock().unwrap().push(step.clone());
    let out = fixture.outside("out");
    let gated = gate(&Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(&fixture.policy("")),
        out: Some(&out),
        key: None,
        cache: Some(&fixture.outside("cache")),
        stop: &Default::default(),
        shard: None,
        progress: Some(&listen),
    })
    .unwrap();
    // A slow host may hear that a step still runs, too.
    let heard: Vec<Step> = heard
        .into_inner()
        .unwrap()
        .into_iter()
        .filter(|step| !matches!(step, Step::Still { .. }))
        .collect();
    let started = Step::Started {
        head: fixture.git(&["rev-parse", "HEAD"]),
        rev: "main".into(),
        merge_base: fixture.git(&["rev-parse", "main"]),
        budget_secs: crate::core::gate::BUDGET_SECS,
        out,
    };
    assert_eq!(
        heard[..2],
        [
            started,
            Step::Listed {
                mutants: 3,
                files: 1
            }
        ],
        "{heard:#?}"
    );
    // The schemata catch two, and leave the third to cargo-mutants.
    let left = [
        Step::CargoMutants { done: 0, of: 1 },
        Step::CargoMutants { done: 1, of: 1 },
    ];
    assert_eq!(heard[heard.len() - 2..], left, "{heard:#?}");
    assert_eq!(
        heard[2..4],
        [Step::Building { mutants: 3 }, Step::Unmutated],
        "{heard:#?}"
    );
    let counts = &heard[4..heard.len() - 2];
    assert!(
        matches!(counts.first(), Some(Step::Schemata { done: 1, of: 3, .. })),
        "{heard:#?}"
    );
    let last = Step::Schemata {
        done: 3,
        of: 3,
        caught: 2,
    };
    assert_eq!(counts.last(), Some(&last), "{heard:#?}");
    assert_eq!(gated.envelope.receipt.mutants.len(), 3);
}
