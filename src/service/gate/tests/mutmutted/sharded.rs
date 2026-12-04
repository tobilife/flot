//! Python judged in shards, each of every `n`th mutant mutmut lists of the
//! changed lines, across the projects in turn.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::{fixture, policy};

#[test]
fn python_is_judged_in_shards_of_the_mutants_mutmut_lists() {
    let fixture = fixture(&["api", "web"]);
    let policy = fixture.policy(&policy("report", 60));
    let (whole, shards, merged) = super::super::sharded::whole_shards_merged(&fixture, &policy, 3);
    assert_eq!(whole.verdict, Verdict::Fail, "{whole:#?}");
    // Every third of the four, across the projects: `None` and the
    // negation of each project's `is_adult`, in turn.
    let said: Vec<Vec<(&str, Tested)>> = shards
        .iter()
        .map(|shard| {
            shard
                .mutants
                .iter()
                .map(|m| (m.file.as_str(), m.result))
                .collect()
        })
        .collect();
    assert_eq!(
        said,
        [
            vec![
                ("api/src/age.py", Tested::Caught),
                ("web/src/age.py", Tested::Missed)
            ],
            vec![("api/src/age.py", Tested::Missed)],
            vec![("web/src/age.py", Tested::Caught)]
        ]
    );
    assert_eq!(shards[0].shard.as_ref().unwrap().planned, 4);
    assert_eq!(
        (
            &merged.verdict,
            &merged.mutants,
            &merged.untested,
            &merged.scope
        ),
        (
            &whole.verdict,
            &whole.mutants,
            &whole.untested,
            &whole.scope
        )
    );
}
