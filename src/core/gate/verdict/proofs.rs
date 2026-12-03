//! Kani proof: for every three tested mutants and either policy, a pass
//! needs one caught and none missed, and a timeout or a run out of memory
//! fails unless the policy allows it.

use super::{judge, Verdict};
use crate::core::gate::{Mutant, Scope};
use crate::core::mutants::Tested;

fn tested() -> Tested {
    match kani::any_where(|at: &u8| *at < 5) {
        0 => Tested::Caught,
        1 => Tested::Missed,
        2 => Tested::Timeout,
        3 => Tested::OutOfMemory,
        _ => Tested::Unviable,
    }
}

#[kani::proof]
#[kani::unwind(4)]
#[kani::solver(cadical)]
fn only_a_caught_mutant_counts_for_the_tests() {
    let count: usize = kani::any_where(|count| *count <= 3);
    let mutants: Vec<Mutant> = (0..count)
        .map(|_| Mutant {
            file: String::new(),
            line: 0,
            mutation: String::new(),
            result: tested(),
            diff: None,
        })
        .collect();
    let allow: bool = kani::any();
    let (verdict, _) = judge(&mutants, &Scope::default(), allow);
    let has = |result| mutants.iter().any(|m: &Mutant| m.result == result);
    let unfinished = has(Tested::Timeout) || has(Tested::OutOfMemory);
    if has(Tested::Missed) || (unfinished && !allow) {
        assert!(verdict == Verdict::Fail);
    } else if has(Tested::Caught) {
        assert!(verdict == Verdict::Pass);
    } else {
        assert!(verdict == Verdict::Unproven);
    }
}
