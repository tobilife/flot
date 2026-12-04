//! Mutants the policy's budget left untested.

use crate::core::mutants::Tested;

use super::judging::mutant;
use super::*;

/// The scope of a change to `src/a.rs`, with `unproven` a changed file no
/// mutant can prove, when given.
fn scope(unproven: bool) -> Scope {
    let mut scope = Scope {
        judged: vec!["src/a.rs".into()],
        ..Scope::default()
    };
    if unproven {
        scope.unproven.push(Unproven {
            path: "web/a.ts".into(),
            reason: "no tester".into(),
        });
    }
    scope
}

#[test]
fn mutants_the_budget_left_untested_keep_a_change_from_a_pass_but_not_from_a_fail() {
    let policy = parse_policy("budget_secs = 60").unwrap();
    let said =
        "tested 2 of 5 mutants within the budget of 60 s, the policy's `budget_secs`; 3 untested";
    let caught = [mutant(Tested::Caught), mutant(Tested::Caught)];
    assert_eq!(
        judge(&caught, 3, &scope(false), &policy),
        (Verdict::Unproven, vec![said.to_string()])
    );
    // Not as though none was caught, when what was tested did not build.
    let unviable = [mutant(Tested::Unviable), mutant(Tested::Unviable)];
    assert_eq!(
        judge(&unviable, 3, &scope(false), &policy),
        (Verdict::Unproven, vec![said.to_string()])
    );
    // A file no mutant can prove is said first, as it always is.
    let (verdict, reasons) = judge(&caught, 3, &scope(true), &policy);
    assert_eq!(verdict, Verdict::Unproven);
    assert_eq!(
        reasons,
        ["1 changed files no mutant can prove: web/a.ts", said]
    );
    // A mutant the tests miss fails it, however many are untested.
    let missed = [mutant(Tested::Caught), mutant(Tested::Missed)];
    assert_eq!(
        judge(&missed, 3, &scope(false), &policy),
        (
            Verdict::Fail,
            vec![
                "1 of 2 mutants no test catches".to_string(),
                said.to_string()
            ]
        )
    );
    assert_eq!(
        judge(&caught, 0, &scope(false), &policy),
        (Verdict::Pass, vec![])
    );
}
