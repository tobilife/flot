//! The gate's receipt: what it judged, bound to the commits, tree, diff
//! and policy it judged them by, and signed by a key outside the work, or
//! saying it is not.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::core::attest;
use crate::core::digest;
use crate::core::mutants::Tested;

use super::{Language, Scope, Sharded, Verdict};

/// The receipt's format.
pub const SCHEMA: &str = "flot-gate-receipt-v3";

/// Separates a gate receipt's signature from every other use of the key.
const DOMAIN: &str = "flot-gate-receipt-v3";

/// One mutant tested, and what that came to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mutant {
    pub file: String,
    pub line: u32,
    /// What it does, as its engine describes it.
    pub mutation: String,
    pub language: Language,
    /// Digest of the code it replaces, which stays as other code moves.
    pub code: String,
    pub result: Tested,
    /// The mutation as a diff, for a mutant no test caught.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// Why the policy lets it stand, for a mutant no test caught that a
    /// person accepts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<String>,
}

/// The revision the change is judged since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    /// As the orchestrator named it, such as `origin/main`.
    pub rev: String,
    pub commit: String,
    /// Where the change left it: the change is what HEAD did since.
    pub merge_base: String,
}

/// The commit judged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    pub commit: String,
    pub tree: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub schema: String,
    /// The flot that judged it, as `flot 0.2.14`.
    pub tool: String,
    /// The mutation testers that ran, as `cargo-mutants 27.1.0`, sorted.
    pub engines: Vec<String>,
    pub base: Base,
    pub head: Head,
    /// Digest of the change, as `git diff --raw` lists it.
    pub diff_digest: String,
    /// Digest of the policy file's bytes.
    pub policy_digest: String,
    pub verdict: Verdict,
    /// Why it is not a pass.
    pub reasons: Vec<String>,
    pub mutants: Vec<Mutant>,
    /// The mutants whose tests timed out or ran out of memory, as
    /// `file:line: mutation`.
    pub timed_out: Vec<String>,
    /// The mutants that did not build, as `file:line: mutation`.
    pub unviable: Vec<String>,
    /// The mutants made of the change that the budget left untested, as
    /// `file:line: mutation`; none of them is in `mutants`.
    pub untested: Vec<String>,
    /// The seconds the policy gave the gate.
    pub budget_secs: u64,
    pub scope: Scope,
    /// How many mutants were tested at once, by every shard merged.
    pub jobs: usize,
    /// How long it took, the longest shard's when merged.
    pub duration_ms: u64,
    /// The shard it judged, when it judged one: not a verdict on the
    /// change until merged with the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shard: Option<Sharded>,
    /// The digests of the shards' receipts it merges, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merged_from: Vec<String>,
}

/// A signature over a receipt's digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    /// The public key, as `ed25519:<hex>`.
    pub key: String,
    pub signature: String,
}

/// A receipt not signed says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unsigned {
    #[serde(rename = "unsigned")]
    Unsigned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Signature {
    Signed(Signed),
    Unsigned(Unsigned),
}

/// A receipt, its digest, and its signature, as the gate writes it.
/// Unsigned, the digest only shows an edit that did not write it anew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub receipt: Receipt,
    pub digest: String,
    pub signature: Signature,
}

impl Mutant {
    /// Whether no test caught it, though it built: what the gate names, and
    /// what a person may allow. Not every engine gives such a one a diff.
    pub fn unproved(&self) -> bool {
        !matches!(self.result, Tested::Caught | Tested::Unviable)
    }
}

impl Receipt {
    /// The digest a signature covers.
    pub fn digest(&self) -> String {
        digest::canonical(self)
    }

    /// The receipt signed with `secret`.
    pub fn sign(self, secret: &[u8; 32]) -> Envelope {
        let digest = self.digest();
        let (key, signature) = attest::sign_digest(secret, DOMAIN, &digest);
        Envelope {
            receipt: self,
            digest,
            signature: Signature::Signed(Signed { key, signature }),
        }
    }

    /// The receipt, saying it is not signed.
    pub fn unsigned(self) -> Envelope {
        Envelope {
            digest: self.digest(),
            receipt: self,
            signature: Signature::Unsigned(Unsigned::Unsigned),
        }
    }
}

impl Envelope {
    /// The receipt `text` holds, refused when it is not one or is of a
    /// format this flot does not read.
    pub fn parse(text: &[u8]) -> Result<Envelope> {
        #[derive(Deserialize)]
        struct Outer {
            receipt: Inner,
        }
        #[derive(Deserialize)]
        struct Inner {
            schema: String,
        }
        let outer: Outer = serde_json::from_slice(text)?;
        if outer.receipt.schema != SCHEMA {
            bail!(
                "its schema {} is not read by this flot, which reads {SCHEMA}; run the gate again",
                outer.receipt.schema
            );
        }
        Ok(serde_json::from_slice(text)?)
    }

    /// The key that signed the receipt as it is, `None` when it says it is
    /// not signed; why not when it is not as written, or the signature
    /// does not cover it.
    pub fn signer(&self) -> Result<Option<&str>, String> {
        let actual = self.receipt.digest();
        if self.digest != actual {
            return Err(format!(
                "the receipt changed since it was written: written {}, now {}",
                digest::short(&self.digest),
                digest::short(&actual)
            ));
        }
        let Signature::Signed(signed) = &self.signature else {
            return Ok(None);
        };
        attest::check_digest(&signed.key, DOMAIN, &actual, &signed.signature)
            .map_err(|error| format!("its signature: {error}"))?;
        Ok(Some(&signed.key))
    }
}
