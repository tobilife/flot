//! A change judged in shards, each tested on its own and their receipts
//! merged, comes to what one gate of it all comes to.

use std::path::{Path, PathBuf};

use crate::core::gate::{Receipt, Shard};

use super::super::{gate, merge, verify, Merging, Request};
use super::Fixture;

/// The receipt the gate on HEAD since `main` writes of `shard`, and where.
fn sharded(
    fixture: &Fixture,
    policy: &Path,
    shard: Option<Shard>,
    key: Option<&Path>,
) -> (Receipt, PathBuf) {
    let out = fixture.outside("out");
    let gated = gate(&Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(policy),
        out: Some(&out),
        key,
        cache: Some(&fixture.outside("cache")),
        shard,
        stop: &Default::default(),
        progress: None,
    })
    .unwrap();
    (gated.envelope.receipt, gated.path)
}

/// The receipt of one gate of the change by `policy`, the receipt of each
/// of `n` shards of it, and the one `flot gate merge` makes of them.
#[cfg(unix)]
pub(super) fn whole_shards_merged(
    fixture: &Fixture,
    policy: &Path,
    n: usize,
) -> (Receipt, Vec<Receipt>, Receipt) {
    let (whole, _) = sharded(fixture, policy, None, None);
    let (shards, paths): (Vec<Receipt>, Vec<PathBuf>) = (0..n)
        .map(|k| sharded(fixture, policy, Some(Shard { k, n }), None))
        .unzip();
    let merged = merge(&Merging {
        receipts: &paths,
        policy: Some(policy),
        out: &fixture.outside("merged"),
        key: None,
        trust: None,
    })
    .unwrap();
    (whole, shards, merged.envelope.receipt)
}

#[test]
fn a_change_judged_in_shards_and_merged_comes_to_what_one_gate_comes_to() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn is_one(x: u32) -> bool {\n    x == 1\n}\n\npub fn half(x: u32) -> u32 {\n    x / 2\n}\n\n#[cfg(test)]",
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
    fn halves() {
        assert!(super::half(0) < 5);
    }",
    );
    fixture.commit("is_one, and half, weakly tested");
    let policy = fixture.policy("");
    let (whole, _) = sharded(&fixture, &policy, None, None);
    assert!(whole.mutants.len() >= 4, "{whole:#?}");
    let key = fixture.outside("gate.key");
    let public = super::super::new_key(&key).unwrap();
    let (zero, zero_path) = sharded(&fixture, &policy, Some(Shard { k: 0, n: 2 }), Some(&key));
    let (one, one_path) = sharded(&fixture, &policy, Some(Shard { k: 1, n: 2 }), None);
    // Each tests its own, every other one, and together all of them.
    assert_eq!(zero.mutants.len() + one.mutants.len(), whole.mutants.len());
    assert!(!zero.mutants.is_empty() && !one.mutants.is_empty());
    let shard = zero.shard.clone().unwrap();
    assert_eq!(
        (shard.k, shard.n, shard.planned),
        (0, 2, whole.mutants.len())
    );

    // A shard is no verdict on the change.
    let checked = verify(fixture.root(), &zero_path, Some(&policy), None).unwrap();
    assert_eq!(
        checked.refusals,
        ["it is shard 0/2 of the change's mutants, no verdict on the change; merge the shards with `flot gate merge`"]
    );

    // Each signed by the key trusted, or none merged.
    let trusted = |receipts: &[PathBuf]| {
        merge(&Merging {
            receipts,
            policy: Some(&policy),
            out: &fixture.outside("trusted"),
            key: None,
            trust: Some(&public),
        })
        .map(|_| ())
        .map_err(|error| format!("{error:#}"))
    };
    let said = trusted(&[zero_path.clone(), one_path.clone()]).unwrap_err();
    assert!(
        said.contains(" is not signed by the key trusted, "),
        "{said}"
    );
    assert!(said.starts_with(&one_path.display().to_string()), "{said}");
    let (_, signed_one) = sharded(&fixture, &policy, Some(Shard { k: 1, n: 2 }), Some(&key));
    assert_eq!(trusted(&[zero_path.clone(), signed_one]), Ok(()));

    let out = fixture.outside("merged");
    let receipts = [one_path, zero_path];
    let merged = merge(&Merging {
        receipts: &receipts,
        policy: Some(&policy),
        out: &out,
        key: None,
        trust: None,
    })
    .unwrap();
    let receipt = &merged.envelope.receipt;
    assert_eq!(merged.path, out.join("receipt.json"));
    assert_eq!(
        (&receipt.verdict, &receipt.reasons, &receipt.mutants),
        (&whole.verdict, &whole.reasons, &whole.mutants)
    );
    assert_eq!(
        (
            &receipt.timed_out,
            &receipt.unviable,
            &receipt.untested,
            &receipt.scope
        ),
        (
            &whole.timed_out,
            &whole.unviable,
            &whole.untested,
            &whole.scope
        )
    );
    assert_eq!(receipt.merged_from.len(), 2);
    let checked = verify(fixture.root(), &merged.path, Some(&policy), None).unwrap();
    assert!(checked.refusals.is_empty(), "{:?}", checked.refusals);

    // Not by another policy, nor into a directory that holds anything.
    let other = fixture.policy("allow_timeouts = true");
    let refused = |policy: &Path, out: &Path| {
        let error = merge(&Merging {
            receipts: &receipts,
            policy: Some(policy),
            out,
            key: None,
            trust: None,
        })
        .err()
        .unwrap();
        format!("{error:#}")
    };
    let said = refused(&other, &fixture.outside("other"));
    assert!(
        said.ends_with("was judged by another policy than the one given"),
        "{said}"
    );
    let said = refused(&policy, &out);
    assert!(
        said.ends_with("is not empty; the merged receipt goes into a directory of its own"),
        "{said}"
    );
}
