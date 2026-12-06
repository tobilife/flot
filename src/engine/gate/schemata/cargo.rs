//! cargo as the schemata run it on the copy: in the gate's environment,
//! with the policy's features, building in the cache.

use std::collections::BTreeMap;
use std::path::Path;

use super::{command, Fast};

/// The environment cargo builds the copy in: the gate's, and lints capped
/// at warnings when the policy says so.
pub(super) fn env(fast: &Fast) -> BTreeMap<String, String> {
    let mut env = super::super::environment(|key| std::env::var_os(key).is_some());
    if fast.policy.rust.cap_lints {
        let flags = std::env::var("RUSTFLAGS").unwrap_or_default();
        env.insert(
            "RUSTFLAGS".into(),
            format!("{flags} --cap-lints=warn").trim().into(),
        );
    }
    env
}

/// cargo run as `sub`, its messages as JSON, with the policy's features,
/// building in the cache's target directory.
pub(super) fn script(fast: &Fast, sub: &[&str]) -> String {
    let mut args: Vec<String> = sub.iter().map(|arg| arg.to_string()).collect();
    args.push("--message-format=json".into());
    args.extend(features(fast));
    format!(
        "CARGO_TARGET_DIR={} {}",
        super::quoted(&fast.cache.join("target").to_string_lossy()),
        command(Path::new("cargo"), &args)
    )
}

/// The policy's features as cargo takes them.
fn features(fast: &Fast) -> Vec<String> {
    if fast.policy.rust.all_features {
        vec!["--all-features".into()]
    } else if fast.policy.rust.features.is_empty() {
        Vec::new()
    } else {
        vec!["--features".into(), fast.policy.rust.features.join(",")]
    }
}

#[cfg(test)]
mod tests;
