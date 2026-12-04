//! `flot gate verify`: whether a receipt is what the gate wrote of the
//! repository as it is, by the policy given.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::core::attest;
use crate::core::digest;
use crate::core::gate::{self, Envelope, Verdict};
use crate::core::mutants::Tested;
use crate::engine::git::Git;

/// A receipt read, and each way it does not hold of the repository here.
pub struct Checked {
    pub envelope: Envelope,
    /// The key that signed it, `None` when it says it is unsigned.
    pub signer: Option<String>,
    /// Each way it does not hold; none when it does.
    pub refusals: Vec<String>,
}

/// A receipt checked, as a machine reads it.
#[derive(Serialize)]
pub struct Verified<'a> {
    /// Whether it holds.
    pub verified: bool,
    /// What it comes to: its verdict when it holds, `REFUSED` when not.
    pub verdict: Holds,
    /// The key that signed it, or `unsigned`.
    pub signer: &'a str,
    pub refusals: &'a [String],
}

/// What a receipt checked comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Holds {
    /// It holds: its verdict.
    Verdict(Verdict),
    /// It does not hold, whatever its verdict says.
    Refused(Refused),
}

/// A receipt that does not hold says so in place of its verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Refused {
    #[serde(rename = "REFUSED")]
    Refused,
}

impl Checked {
    pub fn verified(&self) -> Verified<'_> {
        let verified = self.refusals.is_empty();
        Verified {
            verified,
            verdict: match verified {
                true => Holds::Verdict(self.envelope.receipt.verdict),
                false => Holds::Refused(Refused::Refused),
            },
            signer: self.signer.as_deref().unwrap_or("unsigned"),
            refusals: &self.refusals,
        }
    }
}

/// Check the receipt at `path` against HEAD of the work tree at `root`
/// and the policy at `policy`, or the one an empty file is, and against
/// `trust`, a key it must be signed by, when given.
pub fn verify(
    root: &Path,
    path: &Path,
    policy: Option<&Path>,
    trust: Option<&str>,
) -> Result<Checked> {
    let text = std::fs::read(path)
        .with_context(|| format!("cannot read the receipt {}", path.display()))?;
    let envelope = Envelope::parse(&text)
        .with_context(|| format!("{} is not a gate receipt", path.display()))?;
    let receipt = &envelope.receipt;
    let mut refusals = Vec::new();
    let signer = match envelope.signer() {
        Ok(signer) => signer.map(str::to_string),
        Err(error) => {
            refusals.push(error);
            None
        }
    };
    if let Some(trusted) = trust {
        let trusted =
            attest::canonical_key(trusted).map_err(|error| anyhow::anyhow!("--trust: {error}"))?;
        match &signer {
            Some(key) if *key == trusted => {}
            Some(key) => refusals.push(format!(
                "it is signed by {}, not by the key trusted, {}",
                attest::fingerprint(key),
                attest::fingerprint(&trusted)
            )),
            None => refusals.push(format!(
                "it is not signed by the key trusted, {}",
                attest::fingerprint(&trusted)
            )),
        }
    }
    if let Some(shard) = &receipt.shard {
        refusals.push(format!(
            "it is shard {}/{} of the change's mutants, no verdict on the change; merge the shards with `flot gate merge`",
            shard.k, shard.n
        ));
    }
    let named = policy.is_some();
    let (policy, policy_digest) = super::policy(policy)?;
    let differs = |what: &str, judged: &str, here: &str| {
        (judged != here).then(|| {
            format!(
                "{what} differs: the receipt judged {}, here it is {}",
                digest::short(judged),
                digest::short(here)
            )
        })
    };
    refusals.extend(
        differs("the policy", &receipt.policy_digest, &policy_digest).map(|refusal| match named {
            true => refusal,
            false => format!(
                "{refusal}, the default policy's; name the policy it was judged by with --policy"
            ),
        }),
    );
    // What its own mutants come to, by the policy: a verdict they do not
    // bear out, as a PASS with no mutant caught, was not the gate's.
    for mutant in &receipt.mutants {
        let unproved = !matches!(mutant.result, Tested::Caught | Tested::Unviable);
        let allowed = unproved
            .then(|| policy.allowed(&mutant.file, &mutant.mutation, &mutant.code))
            .flatten();
        if mutant.allowed.as_deref() != allowed {
            refusals.push(format!(
                "its mutant {}:{}: {} {}",
                mutant.file,
                mutant.line,
                mutant.mutation,
                match mutant.allowed {
                    Some(_) => "says the policy allows it, which the policy does not",
                    None => "does not say the policy allows it, which the policy does",
                }
            ));
        }
    }
    if receipt.budget_secs != policy.budget_secs {
        refusals.push(format!(
            "its budget is {} s, but the policy's `budget_secs` is {}",
            receipt.budget_secs, policy.budget_secs
        ));
    }
    let (verdict, reasons) = gate::judge(
        &receipt.mutants,
        receipt.untested.len(),
        &receipt.scope,
        &policy,
    );
    if verdict != receipt.verdict {
        refusals.push(format!(
            "its verdict is {}, but its mutants and scope come to {}",
            format!("{:?}", receipt.verdict).to_uppercase(),
            format!("{verdict:?}").to_uppercase()
        ));
    } else if reasons != receipt.reasons {
        // As a gate of another version, that gave other reasons, wrote it.
        refusals.push(format!(
            "its reasons are not those its mutants and scope come to, {}; run the gate again",
            match reasons.is_empty() {
                true => "none".to_string(),
                false => reasons.join("; "),
            }
        ));
    }

    let git = Git::open(root)?;
    // Committed, it would be another HEAD than the one judged.
    if let Err(error) = git.only_head(
        "stash it with `git stash --include-untracked`, or remove it, or verify in a clean checkout of the receipt's HEAD",
    ) {
        refusals.push(format!("{error:#}"));
    }
    let head = git.commit_of("HEAD")?;
    refusals.extend(differs("HEAD", &receipt.head.commit, &head));
    refusals.extend(differs(
        "HEAD's tree",
        &receipt.head.tree,
        &git.tree_of(&head)?,
    ));
    match git
        .commit_of(&receipt.base.commit)
        .and_then(|base| git.merge_base(&base, &head))
    {
        Ok(merge_base) => {
            refusals.extend(differs(
                "where HEAD left the base",
                &receipt.base.merge_base,
                &merge_base,
            ));
            let raw = git.raw_between(&merge_base, &head)?;
            refusals.extend(differs(
                "the change",
                &receipt.diff_digest,
                &digest::bytes(&raw),
            ));
        }
        Err(error) => refusals.push(format!("its base: {error:#}")),
    }
    Ok(Checked {
        envelope,
        signer,
        refusals,
    })
}
