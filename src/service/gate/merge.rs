//! `flot gate merge`: the receipts of every shard of one judgment, each as
//! written and by the policy given, merged into one receipt.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::core::attest;
use crate::core::gate::{self, Envelope};

use super::{keys, Gated};

/// What to merge, by what, and where to write it.
pub struct Merging<'a> {
    /// The receipt of each shard.
    pub receipts: &'a [PathBuf],
    /// The policy the shards were judged by; without it, the policy an
    /// empty file is.
    pub policy: Option<&'a Path>,
    /// A directory, empty or not there yet.
    pub out: &'a Path,
    /// The key that signs the merged receipt.
    pub key: Option<&'a Path>,
    /// The key each shard's receipt must be signed by, `ed25519:<hex>`.
    pub trust: Option<&'a str>,
}

/// The receipt of every shard `merging` names merged into one, judged
/// anew by the policy, and written to `receipt.json` in its directory.
/// Refused when a receipt is not as written, not signed by the key trusted,
/// judged by another policy, or not a shard of the same judgment.
pub fn merge(merging: &Merging) -> Result<Gated> {
    let (policy, policy_digest) = super::policy(merging.policy)?;
    let trusted = merging
        .trust
        .map(|key| attest::canonical_key(key).map_err(|error| anyhow!("--trust: {error}")))
        .transpose()?;
    let key = merging.key.map(keys::load).transpose()?;
    let mut receipts = Vec::new();
    let mut digests = Vec::new();
    for path in merging.receipts {
        let text = std::fs::read(path)
            .with_context(|| format!("cannot read the receipt {}", path.display()))?;
        let envelope = Envelope::parse(&text)
            .with_context(|| format!("{} is not a gate receipt", path.display()))?;
        let signer = envelope
            .signer()
            .map_err(|error| anyhow!("{}: {error}", path.display()))?;
        if let Some(trusted) = &trusted {
            if signer != Some(trusted.as_str()) {
                bail!(
                    "{} is not signed by the key trusted, {}",
                    path.display(),
                    attest::fingerprint(trusted)
                );
            }
        }
        if envelope.receipt.policy_digest != policy_digest {
            bail!(
                "{} was judged by another policy than the one given{}",
                path.display(),
                match merging.policy {
                    Some(_) => "",
                    None => ", the default policy; name the policy it was judged by with --policy",
                }
            );
        }
        digests.push(envelope.digest);
        receipts.push(envelope.receipt);
    }
    let merged = gate::merge(&receipts, &digests, &policy)?;
    std::fs::create_dir_all(merging.out)
        .with_context(|| format!("cannot create {}", merging.out.display()))?;
    if std::fs::read_dir(merging.out)?.next().is_some() {
        bail!(
            "{} is not empty; the merged receipt goes into a directory of its own",
            merging.out.display()
        );
    }
    let envelope = match &key {
        Some(key) => key.sign_gate(merged),
        None => merged.unsigned(),
    };
    let path = merging.out.join("receipt.json");
    let text = serde_json::to_string_pretty(&envelope)?;
    crate::store::write_atomic(&path, (text + "\n").as_bytes())?;
    Ok(Gated { envelope, path })
}
