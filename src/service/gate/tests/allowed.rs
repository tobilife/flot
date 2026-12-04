//! A mutant no test can tell apart fails the gate until the policy allows
//! it: then the change passes, the receipt saying why, and other code that
//! no test tells apart fails it again.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

const LARGER: &str = "/// The larger of `a` and `b`.
pub fn larger(a: u32, b: u32) -> u32 {
    if a > b {
        a
    } else {
        b
    }
}

#[cfg(test)]";

const TESTED: &str = "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn the_larger_is_returned() {
        assert_eq!(super::larger(3, 2), 3);
        assert_eq!(super::larger(2, 3), 3);
    }";

#[test]
fn a_mutant_the_policy_allows_by_its_code_lets_the_change_pass() {
    let fixture = Fixture::new();
    fixture.edit("#[cfg(test)]", LARGER);
    fixture.edit("        assert_eq!(super::add(2, 3), 5);\n    }", TESTED);
    fixture.commit("larger, with a test");
    let failed = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = failed.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    let missed: Vec<_> = receipt
        .mutants
        .iter()
        .filter(|mutant| mutant.result == Tested::Missed)
        .collect();
    let [missed] = &missed[..] else {
        panic!("{receipt:#?}");
    };
    // `>=` for `>`: when `a == b`, either returns the same value.
    assert_eq!(missed.mutation, "replace > with >= in larger");
    assert_eq!(missed.code, crate::core::digest::bytes(b">"));
    assert_eq!(missed.allowed, None);

    let reason = "a == b returns the same value either way";
    let policy = fixture.policy(&format!(
        "[[allow]]\nfile = \"src/lib.rs\"\nmutation = \"{}\"\ncode = \"{}\"\nreason = \"{reason}\"\n",
        missed.mutation, missed.code
    ));
    let passed = fixture.gate(&policy, None).unwrap();
    let (passed, passed_path) = (passed.envelope.receipt, passed.path);
    assert_eq!(
        (passed.verdict, &passed.reasons[..]),
        (Verdict::Pass, &[][..]),
        "{passed:#?}"
    );
    let allowed: Vec<_> = passed
        .mutants
        .iter()
        .filter_map(|mutant| Some((mutant.mutation.as_str(), mutant.allowed.as_deref()?)))
        .collect();
    assert_eq!(allowed, [("replace > with >= in larger", reason)]);
    let checked = |policy: &std::path::Path| {
        let checked = super::super::verify(fixture.root(), &passed_path, Some(policy), None);
        checked.unwrap().refusals
    };
    assert_eq!(checked(&policy), Vec::<String>::new());
    // By a policy without the entry, the mark is not the policy's.
    let plain = fixture.outside("plain.toml");
    std::fs::write(&plain, "jobs = 1\n").unwrap();
    let refused = checked(&plain);
    let not_allowed =
        "replace > with >= in larger says the policy allows it, which the policy does not";
    assert!(
        refused.iter().any(|refusal| refusal.ends_with(not_allowed)),
        "{refused:?}"
    );

    // The comparison written the other way round: its mutant is another,
    // which the policy does not allow.
    fixture.edit("if a > b", "if b < a");
    fixture.commit("larger, compared the other way");
    let failed = fixture.gate(&policy, None).unwrap().envelope.receipt;
    assert_eq!(failed.verdict, Verdict::Fail, "{failed:#?}");
    assert!(failed.mutants.iter().all(|mutant| mutant.allowed.is_none()));
}
