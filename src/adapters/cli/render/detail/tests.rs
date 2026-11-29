use super::*;
use crate::core::mutants::Survivor;

fn mutated(caught: u32, untested: u32, counts: [usize; 4]) -> Mutated {
    let named = |count: usize| {
        (0..count)
            .map(|line| Survivor {
                file: "src/a.rs".into(),
                mutation: "replace a with ()".into(),
                code: "sha256:a".into(),
                line: line as u32,
            })
            .collect()
    };
    Mutated {
        command: "cargo mutants".into(),
        commit: None,
        exit_code: Some(0),
        output_digest: "sha256:out".into(),
        report_digest: None,
        caught,
        untested,
        survived: named(counts[0]),
        allowed: named(counts[1]),
        timed_out: named(counts[2]),
        out_of_memory: named(counts[3]),
        unchanged: false,
    }
}

#[test]
fn the_tally_counts_each_outcome_there_was_one_of() {
    assert_eq!(tally(&mutated(3, 0, [0; 4])), "3 caught, 0 survived");
    assert_eq!(
        tally(&mutated(5, 2, [1, 1, 2, 1])),
        "5 caught, 1 survived, 1 allowed, 2 timed out, 1 out of memory, 2 untested"
    );
    assert_eq!(
        tally(&mutated(0, 1, [0, 0, 0, 3])),
        "0 caught, 0 survived, 3 out of memory, 1 untested"
    );
}

#[test]
fn a_tally_of_no_change_says_there_is_nothing_to_judge() {
    let unchanged = Mutated {
        unchanged: true,
        ..mutated(0, 0, [0; 4])
    };
    assert_eq!(
        tally(&unchanged),
        "nothing to judge: no file the step reads changed since the revision"
    );
}
