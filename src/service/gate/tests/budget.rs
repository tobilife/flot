//! A gate whose budget runs out once it has tested a mutant judges what it
//! tested: the rest is untested, and keeps the change from a pass.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

/// A crate whose change adds `is_one`, which its test catches each mutant
/// of at once, and, after it in the source, `seven`, whose test waits for
/// it to be 7: any mutant of it keeps the test from ending.
fn waiting() -> Fixture {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn is_one(x: u32) -> bool {\n    x == 1\n}\n\npub fn seven() -> u32 {\n    7\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn is_one() {
        assert!(super::is_one(1) && !super::is_one(2));
    }

    #[test]
    fn seven() {
        while super::seven() != 7 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }",
    );
    fixture.commit("is_one, and seven, whose test waits");
    fixture
}

/// Before 0.4.0 the gate judged nothing past its budget: an ERROR, though
/// it had seen the tests catch mutants. On the schemata and in
/// cargo-mutants alike, what it tested stands, the rest is listed
/// untested, and the verdict is UNPROVEN.
#[test]
fn a_gate_past_its_budget_judges_what_it_tested_and_lists_the_rest() {
    let fixture = waiting();
    // The schemata run only on Unix.
    let ways: &[&str] = if cfg!(unix) {
        &["", "schemata = false\n"]
    } else {
        &["schemata = false\n"]
    };
    for way in ways {
        let policy = format!("budget_secs = 40\n[rust]\ntimeout_secs = 600\n{way}");
        let gated = fixture.gate(&fixture.policy(&policy), None);
        let receipt = match gated {
            Ok(gated) => gated.envelope.receipt,
            Err(error) => panic!("{policy}: {error:#}"),
        };
        assert_eq!(receipt.verdict, Verdict::Unproven, "{policy}: {receipt:#?}");
        let caught: Vec<String> = receipt
            .mutants
            .iter()
            .filter(|m| m.result == Tested::Caught)
            .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
            .collect();
        assert_eq!(caught.len(), 3, "{policy}: {receipt:#?}");
        assert!(caught
            .iter()
            .all(|m| m.contains("is_one") || m.contains("==")));
        assert_eq!(
            receipt.untested,
            [
                "src/lib.rs:10: replace seven -> u32 with 0",
                "src/lib.rs:10: replace seven -> u32 with 1",
            ],
            "{policy}"
        );
        assert_eq!(receipt.budget_secs, 40);
        assert_eq!(
            receipt.reasons,
            ["tested 3 of 5 mutants within the budget of 40 s, the policy's `budget_secs`; 2 untested"],
            "{policy}"
        );
    }
}

/// Past the budget with the tests passed unmutated but no mutant tested,
/// nothing shows anything: the gate could not judge, and says where it
/// ran out.
#[test]
fn a_gate_past_its_budget_before_any_mutant_is_tested_is_an_error() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn seven() -> u32 {\n    7\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn seven() {
        while super::seven() != 7 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }",
    );
    fixture.commit("seven, whose test waits");
    let policy = "budget_secs = 30\n[rust]\ntimeout_secs = 600\nschemata = false\n";
    let error = match fixture.gate(&fixture.policy(policy), None) {
        Ok(gated) => panic!("{:#?}", gated.envelope.receipt),
        Err(error) => format!("{error:#}"),
    };
    let said = "the gate ran past its budget of 30 s, the policy's `budget_secs`, while cargo-mutants tested the mutants, 0 of 2 tested; cargo-mutants' log is ";
    assert!(error.starts_with(said), "{error}");
}
