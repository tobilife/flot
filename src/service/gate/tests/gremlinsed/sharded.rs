//! Go judged in shards, each of every `n`th run of changed lines, across
//! the modules in turn.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::{fixture, policy};

#[test]
fn go_is_judged_in_shards_of_its_runs_of_changed_lines() {
    let fixture = fixture(&["api", "web"]);
    let policy = fixture.policy(&policy("report", 60));
    let (whole, shards, merged) = super::super::sharded::whole_shards_merged(&fixture, &policy, 3);
    assert_eq!(whole.verdict, Verdict::Fail, "{whole:#?}");
    // One run in each module: the third shard has none, and nothing ran.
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
                ("api/age/age.go", Tested::Caught),
                ("api/age/age.go", Tested::Missed)
            ],
            vec![
                ("web/age/age.go", Tested::Caught),
                ("web/age/age.go", Tested::Missed)
            ],
            vec![]
        ]
    );
    assert!(shards[2].engines.is_empty(), "{:?}", shards[2].engines);
    assert_eq!(shards[0].shard.as_ref().unwrap().planned, 0);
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
