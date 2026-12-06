//! The environment and the command cargo runs on the copy with, on Unix,
//! where the schemata run.
#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, Instant};

use crate::core::gate::parse_policy;
use crate::engine::exec::StopSignal;

use super::super::Fast;
use super::{env, script};

#[test]
fn lints_are_capped_at_warnings_unless_the_policy_says_not_and_features_are_passed() {
    let stop = StopSignal::default();
    let ran = |policy: &str| {
        let policy = parse_policy(policy).unwrap();
        let fast = Fast {
            policy: &policy,
            cache: Path::new("/cache"),
            jobs: 1,
            memory: 1 << 30,
            deadline: Instant::now() + Duration::from_secs(60),
            stop: &stop,
            tell: &|_| {},
        };
        (env(&fast), script(&fast, &["check"]))
    };
    let (capped, all) = ran("");
    let flags = capped.get("RUSTFLAGS").map(String::as_str);
    assert!(
        flags.is_some_and(|flags| flags.ends_with("--cap-lints=warn")),
        "{capped:?}"
    );
    assert_eq!(
        all,
        "CARGO_TARGET_DIR='/cache/target' 'cargo' 'check' '--message-format=json' '--all-features'"
    );
    let (uncapped, some) =
        ran("[rust]\ncap_lints = false\nall_features = false\nfeatures = [\"a\", \"b\"]");
    let flags = uncapped.get("RUSTFLAGS").map(String::as_str);
    assert!(
        !flags.unwrap_or_default().contains("--cap-lints"),
        "{uncapped:?}"
    );
    assert!(
        some.ends_with("'check' '--message-format=json' '--features' 'a,b'"),
        "{some}"
    );
    let (_, none) = ran("[rust]\nall_features = false");
    assert!(none.ends_with("'check' '--message-format=json'"), "{none}");
}
