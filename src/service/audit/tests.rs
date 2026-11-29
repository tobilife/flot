use super::*;

fn anchor(holds: bool) -> Anchor {
    Anchor {
        baseline: "main (1a2b)".into(),
        drifted: Vec::new(),
        missing: if holds { Vec::new() } else { vec!["b".into()] },
        unread: Vec::new(),
        unverified: Vec::new(),
    }
}

#[test]
fn the_result_is_the_worst_that_holds() {
    let some = Some(Partial { selected: 1, of: 2 });
    let (holds, differs) = (anchor(true), anchor(false));
    let (holds, differs) = (Some(&holds), Some(&differs));
    for (intact, verdict, partial, anchor, stale, expected) in [
        (true, Verdict::Passed, None, None, false, Outcome::Passed),
        (true, Verdict::Passed, None, holds, false, Outcome::Passed),
        (true, Verdict::Passed, some, None, false, Outcome::Partial),
        (true, Verdict::Passed, some, holds, false, Outcome::Partial),
        (
            true,
            Verdict::Passed,
            None,
            differs,
            false,
            Outcome::Unverified,
        ),
        (
            true,
            Verdict::Passed,
            some,
            differs,
            false,
            Outcome::Unverified,
        ),
        (
            true,
            Verdict::Unverified,
            some,
            None,
            false,
            Outcome::Unverified,
        ),
        (true, Verdict::Failed, some, differs, false, Outcome::Failed),
        (false, Verdict::Passed, None, None, false, Outcome::Broken),
        (false, Verdict::Failed, some, None, false, Outcome::Broken),
        (true, Verdict::Passed, None, None, true, Outcome::Stale),
        (true, Verdict::Passed, None, holds, true, Outcome::Stale),
        (true, Verdict::Passed, some, holds, true, Outcome::Stale),
        (
            true,
            Verdict::Passed,
            None,
            differs,
            true,
            Outcome::Unverified,
        ),
        (
            true,
            Verdict::Unverified,
            None,
            None,
            true,
            Outcome::Unverified,
        ),
        (true, Verdict::Failed, None, None, true, Outcome::Failed),
        (false, Verdict::Passed, None, None, true, Outcome::Broken),
    ] {
        assert_eq!(
            result_of(intact, verdict, partial, anchor, stale),
            expected,
            "{intact} {verdict:?} {partial:?} {stale}"
        );
    }
    // A whole run exits as its verdict always did.
    for verdict in [Verdict::Passed, Verdict::Unverified, Verdict::Failed] {
        assert_eq!(
            i32::from(result_of(true, verdict, None, None, false).exit_code()),
            verdict.exit_code()
        );
    }
    assert_eq!(Outcome::Partial.exit_code(), 2);
    assert_eq!(Outcome::Stale.exit_code(), 2);
    assert_eq!(Outcome::Broken.exit_code(), 1);
}

#[test]
fn only_the_proofs_differ_when_nothing_else_keeps_the_run_from_passing() {
    let some = Some(Partial { selected: 1, of: 2 });
    let (holds, differs) = (anchor(true), anchor(false));
    // A step whose proof is as at the revision left a claim unverified.
    let elsewhere = Anchor {
        unverified: vec!["a".into()],
        ..anchor(false)
    };
    for (intact, verdict, partial, anchor, stale, only) in [
        (true, Verdict::Passed, None, &differs, false, true),
        (true, Verdict::Unverified, None, &differs, false, true),
        (true, Verdict::Passed, None, &holds, false, false),
        (true, Verdict::Unverified, None, &holds, false, false),
        (true, Verdict::Unverified, None, &elsewhere, false, false),
        (true, Verdict::Passed, some, &differs, false, false),
        (true, Verdict::Failed, None, &differs, false, false),
        (false, Verdict::Passed, None, &differs, false, false),
        // What changed since the run is not only the proofs.
        (true, Verdict::Passed, None, &differs, true, false),
    ] {
        assert_eq!(
            only_proofs_differ(intact, verdict, partial, anchor, stale),
            only,
            "{intact} {verdict:?} {partial:?} {:?}",
            anchor.unverified
        );
    }
}
