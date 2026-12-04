//! Shards: which mutants each tests, and their receipts merged.

use std::collections::BTreeMap;

use crate::core::mutants::Tested;

use super::judging::mutant;
use super::receipt::receipt;
use super::*;

#[test]
fn a_shard_is_k_of_n_counted_from_0() {
    assert_eq!("0/4".parse::<Shard>().unwrap(), Shard { k: 0, n: 4 });
    assert_eq!("3/4".parse::<Shard>().unwrap().to_string(), "3/4");
    for wrong in ["4/4", "1/0", "1", "a/4", "-1/4", "1/4/2", ""] {
        let error = wrong.parse::<Shard>().unwrap_err().to_string();
        assert_eq!(
            error,
            format!("a shard is k/n, k counted from 0 and below n, as 0/4: not {wrong}")
        );
    }
}

#[test]
fn the_shards_of_a_judgment_test_each_mutant_once() {
    for n in 1..6 {
        for index in 0..20 {
            let takers = (0..n).filter(|&k| Shard { k, n }.takes(index)).count();
            assert_eq!(takers, 1, "mutant {index} of {n} shards");
        }
    }
    // Every nth, not runs of neighbours.
    let first: Vec<usize> = (0..7).filter(|&i| Shard { k: 0, n: 3 }.takes(i)).collect();
    assert_eq!(first, [0, 3, 6]);
}

/// A mutant of line `line` that came to `result`.
fn at(line: u32, result: Tested) -> Mutant {
    Mutant {
        line,
        ..mutant(result)
    }
}

/// The `k`th of `n` shards of a change of `planned` mutants, holding
/// `mutants` and `untested`.
fn shard(k: usize, n: usize, planned: usize, mutants: Vec<Mutant>, untested: &[&str]) -> Receipt {
    Receipt {
        mutants,
        untested: untested.iter().map(|m| m.to_string()).collect(),
        shard: Some(Sharded {
            k,
            n,
            planned,
            planned_digest: planned_digest(&["a", "b"]),
        }),
        jobs: 2,
        duration_ms: 10 * (k as u64 + 1),
        ..receipt()
    }
}

fn digests(n: usize) -> Vec<String> {
    (0..n).map(|k| format!("sha256:{k}")).collect()
}

#[test]
fn merged_shards_come_to_the_verdict_one_run_of_them_all_would() {
    let policy = parse_policy("").unwrap();
    let all = [
        at(1, Tested::Caught),
        at(2, Tested::Missed),
        at(3, Tested::Caught),
    ];
    let one = shard(1, 2, 3, vec![all[1].clone()], &[]);
    let zero = shard(0, 2, 3, vec![all[0].clone(), all[2].clone()], &[]);
    // In any order given.
    let merged = merge(&[one, zero], &digests(2), &policy).unwrap();
    let whole = judge(&all, 0, &Scope::default(), &policy);
    assert_eq!((merged.verdict, merged.reasons.clone()), whole);
    assert_eq!(merged.mutants, all);
    assert_eq!(merged.shard, None);
    assert_eq!(merged.merged_from, ["sha256:1", "sha256:0"]);
    assert_eq!((merged.jobs, merged.duration_ms), (4, 20));
    // What the budget left untested in a shard is untested merged.
    let zero = shard(0, 2, 3, vec![at(1, Tested::Caught)], &["src/a.rs:3: m"]);
    let one = shard(1, 2, 3, vec![at(2, Tested::Caught)], &[]);
    let merged = merge(&[zero, one], &digests(2), &policy).unwrap();
    assert_eq!(merged.verdict, Verdict::Unproven);
    assert_eq!(merged.untested, ["src/a.rs:3: m"]);
    assert_eq!(merged.merged_from, ["sha256:0", "sha256:1"]);
}

#[test]
fn shards_not_of_one_judgment_or_not_all_of_it_are_not_merged() {
    let policy = parse_policy("").unwrap();
    let refused = |receipts: Vec<Receipt>| {
        let digests = digests(receipts.len());
        merge(&receipts, &digests, &policy).unwrap_err().to_string()
    };
    let zero = || shard(0, 2, 2, vec![at(1, Tested::Caught)], &[]);
    let one = || shard(1, 2, 2, vec![at(2, Tested::Caught)], &[]);
    assert_eq!(
        refused(vec![zero()]),
        "shard 1/2 is missing: merge every shard of the judgment"
    );
    assert_eq!(refused(vec![zero(), zero()]), "shard 0/2 is given twice");
    assert_eq!(
        refused(vec![receipt()]),
        "receipt 1 of the 1 is not a shard"
    );
    assert_eq!(refused(Vec::new()), "no receipt to merge");
    let mut other = one();
    other.head.commit = "e".repeat(40);
    assert_eq!(
        refused(vec![zero(), other]),
        "shard 0/2 and shard 1/2 judged another HEAD: they are not shards of one judgment"
    );
    let mut other = one();
    other.policy_digest = "sha256:other".into();
    assert!(refused(vec![zero(), other])
        .ends_with("judged another policy: they are not shards of one judgment"));
    let mut other = one();
    other.shard.as_mut().unwrap().planned_digest = planned_digest(&["a", "c"]);
    assert!(refused(vec![zero(), other]).contains("another mutants of the change"));
    let three = shard(1, 3, 2, vec![at(2, Tested::Caught)], &[]);
    assert!(refused(vec![zero(), three]).contains("another number of shards"));
    // A shard that lost a mutant of its own.
    let short = shard(1, 2, 2, Vec::new(), &[]);
    assert_eq!(
        refused(vec![zero(), short]),
        "the shards hold 1 mutants of Rust and Python, tested or not, but the change has 2"
    );
}

#[test]
fn javascript_is_sharded_by_runs_of_changed_lines_and_its_mutants_are_not_counted() {
    let file = |name: &str, runs: Vec<(u32, u32)>| BTreeMap::from([(name.to_string(), runs)]);
    let runs: Runs = BTreeMap::from([
        (String::new(), file("a.ts", vec![(1, 2), (5, 5)])),
        ("web".to_string(), file("b.ts", vec![(3, 4)])),
    ]);
    let (zero, sharded) = runs_of(runs.clone(), Shard { k: 0, n: 2 });
    let wanted = BTreeMap::from([
        (String::new(), file("a.ts", vec![(1, 2)])),
        ("web".to_string(), file("b.ts", vec![(3, 4)])),
    ]);
    assert_eq!(zero, wanted);
    let (one, other) = runs_of(runs.clone(), Shard { k: 1, n: 2 });
    assert_eq!(
        one,
        BTreeMap::from([(String::new(), file("a.ts", vec![(5, 5)]))])
    );
    let names = ["a.ts:1-2", "a.ts:5-5", "web/b.ts:3-4"];
    assert_eq!(sharded.planned_digest, planned_digest(&names));
    assert_eq!(
        (sharded.planned, &other.planned_digest),
        (0, &sharded.planned_digest)
    );
    assert!(runs_of(runs, Shard { k: 3, n: 4 }).0.is_empty());

    // Of one tester, its shard as it said; of more, summed and digested.
    let rust = Sharded {
        k: 0,
        n: 2,
        planned: 3,
        planned_digest: "sha256:r".into(),
    };
    assert_eq!(combined(Vec::new()), None);
    assert_eq!(combined(vec![rust.clone()]), Some(rust.clone()));
    let both = combined(vec![sharded.clone(), rust]).unwrap();
    assert_eq!((both.k, both.n, both.planned), (0, 2, 3));
    let digests_of = [sharded.planned_digest.as_str(), "sha256:r"];
    assert_eq!(both.planned_digest, planned_digest(&digests_of));

    // What a shard tested of JavaScript is not counted against what the
    // change listed.
    let policy = parse_policy("").unwrap();
    let js = Mutant {
        file: "web/b.ts".into(),
        language: Language::JavaScript,
        ..at(3, Tested::Caught)
    };
    let zero = shard(0, 2, 2, vec![at(1, Tested::Caught), js], &["web/b.ts:4: m"]);
    let one = shard(1, 2, 2, vec![at(2, Tested::Caught)], &["src/b.rs:9: m"]);
    let said = merge(&[zero.clone(), one], &digests(2), &policy).unwrap_err();
    assert_eq!(
        said.to_string(),
        "the shards hold 3 mutants of Rust and Python, tested or not, but the change has 2"
    );
    let one = shard(1, 2, 2, vec![at(2, Tested::Caught)], &[]);
    let merged = merge(&[zero, one], &digests(2), &policy).unwrap();
    assert_eq!(merged.mutants.len(), 3);
    assert_eq!(merged.untested, ["web/b.ts:4: m"]);
}
