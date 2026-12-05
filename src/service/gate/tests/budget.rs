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

/// The budgets these gates run out of, the shortest first: each test waits
/// one out, mostly asleep. A gate whose budget ran out before it tested
/// what `is_one` changed, as on a busy runner, is run again on the next;
/// the last is long enough for the tests unmutated on any runner but
/// macOS's. On a runner not that busy, each test waits out the shortest,
/// and every mutant of flot's own, whose tests these are among, is tested
/// that much sooner.
const BUDGETS: [u64; 3] = [8, 15, 60];

/// The gate on [`waiting`] by a policy of one of [`BUDGETS`] with
/// `way` in its `[rust]`, past its budget once it tested what `is_one`
/// changed: what it tested stands, the rest is listed untested, and the
/// verdict is UNPROVEN.
fn judged_past_the_budget(way: &str) {
    for (i, &budget) in BUDGETS.iter().enumerate() {
        let last = i + 1 == BUDGETS.len();
        let fixture = waiting();
        let policy = format!("budget_secs = {budget}\n[rust]\ntimeout_secs = 600\n{way}");
        let receipt = match fixture.gate(&fixture.policy(&policy), None) {
            Ok(gated) => gated.envelope.receipt,
            Err(error) if !last && soon(&format!("{error:#}")) => continue,
            Err(error) => panic!("{policy}: {error:#}"),
        };
        let caught: Vec<String> = receipt
            .mutants
            .iter()
            .filter(|m| m.result == Tested::Caught)
            .map(|m| m.mutation.clone())
            .collect();
        if !last && caught.len() < 3 {
            continue;
        }
        assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
        assert_eq!(caught.len(), 3, "{receipt:#?}");
        assert!(caught.iter().all(|m| m.contains("is_one")), "{caught:?}");
        assert_eq!(
            receipt.untested,
            [
                "src/lib.rs:10: replace seven -> u32 with 0",
                "src/lib.rs:10: replace seven -> u32 with 1",
            ]
        );
        assert_eq!(receipt.budget_secs, budget);
        assert_eq!(
            receipt.reasons,
            [format!("tested 3 of 5 mutants within the budget of {budget} s, the policy's `budget_secs`; 2 untested")]
        );
        return;
    }
}

/// Whether the gate's `error` is its budget running out before a mutant
/// was tested: while the schemata were built or the tests ran unmutated.
fn soon(error: &str) -> bool {
    error.starts_with("the gate ran past its budget")
        && (error.contains("unmutated") || error.contains("the schemata were built"))
}

/// Before 0.4.0 the gate judged nothing past its budget: an ERROR, though
/// it had seen the tests catch mutants.
#[cfg(unix)]
#[test]
fn a_gate_past_its_budget_on_the_schemata_judges_what_it_tested() {
    judged_past_the_budget("");
}

/// Not on macOS: there cargo-mutants' run of the tests unmutated, on a
/// busy runner, took past 90 s, past any budget a test can wait out. What a
/// run cut short comes to is also tested without one, in `tested/tests.rs`.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_gate_past_its_budget_in_cargo_mutants_judges_what_it_tested() {
    judged_past_the_budget("schemata = false\n");
}
