//! The tests run unmutated one binary at a time: each adds only what it
//! reached, and the policy's time for them is spent across the binaries.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use super::Reached;

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_binary_run_alone_adds_only_what_it_reached() {
    let mut reached = Reached::none(2);
    let one = Reached {
        by: BTreeMap::from([(7, BTreeMap::from([(0, Some(set(&["t::a"]))), (1, None)]))]),
        took: vec![Duration::from_secs(3), Duration::from_secs(9)],
        tests: vec![Arc::new(set(&["t::a", "t::b"])), Arc::new(set(&["u::c"]))],
    };
    reached.add(0, one);
    assert_eq!(
        reached.by,
        BTreeMap::from([(7, BTreeMap::from([(0, Some(set(&["t::a"])))]))])
    );
    assert_eq!(reached.took, [Duration::from_secs(3), Duration::ZERO]);
    assert_eq!(*reached.tests[0], set(&["t::a", "t::b"]));
    assert!(reached.tests[1].is_empty());
}

#[cfg(unix)]
mod unix {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use crate::core::gate::parse_policy;
    use crate::engine::exec::StopSignal;

    use super::super::super::{Binary, Fast};
    use super::super::baseline;

    /// A test binary that lists no test and passes.
    fn passing(dir: &Path) -> Binary {
        let path = dir.join("passes");
        std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Binary {
            package: "a".into(),
            dir: dir.to_path_buf(),
            root: "src/lib.rs".into(),
            path,
            env: Default::default(),
        }
    }

    #[test]
    fn the_policy_time_for_the_tests_unmutated_is_less_what_ran_before() {
        let dir = tempfile::tempdir().unwrap();
        let policy = parse_policy("[rust]\ntimeout_secs = 5").unwrap();
        let (cache, stop) = (dir.path().join("cache"), StopSignal::default());
        let fast = Fast {
            policy: &policy,
            cache: &cache,
            jobs: 1,
            memory: 1 << 30,
            deadline: Instant::now() + Duration::from_secs(60),
            stop: &stop,
            tell: &|_| {},
        };
        let binaries = [passing(dir.path())];
        let spent = |secs| (Some(0), Duration::from_secs(secs));
        assert!(baseline(&fast, &binaries, None, spent(1)).is_ok());
        // The policy's 5 s are spent already: the binary is not run.
        let error = baseline(&fast, &binaries, None, spent(5)).err().unwrap();
        assert!(
            format!("{error:#}").contains("`rust.timeout_secs`"),
            "{error:#}"
        );
    }
}
