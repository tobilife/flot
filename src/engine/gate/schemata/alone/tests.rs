//! Tests run alone: which functions they name, which binaries are worth
//! it, what a test that fails alone, or a budget spent, leaves, and how
//! many binaries a mutant then runs whole.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::core::gate::{parse_policy, Policy};
use crate::core::mutants::CargoMutant;
use crate::engine::exec::StopSignal;

#[cfg(unix)]
use super::super::trace::run_mutants;
use super::super::trace::Reached;
use super::super::{Binary, Fast};
use super::{name, run, whole};

fn set(names: &[&str]) -> Option<BTreeSet<String>> {
    Some(names.iter().map(|name| name.to_string()).collect())
}

#[test]
fn a_function_no_named_test_reached_is_named_to_the_tests_that_reached_it_alone() {
    let mut by = BTreeMap::from([
        (1, BTreeMap::from([(0, None), (1, None)])),
        (2, BTreeMap::from([(0, set(&["t::a"]))])),
        (3, BTreeMap::from([(0, None)])),
    ]);
    let alone = [
        ("t::a".to_string(), Some(BTreeSet::from([1, 2]))),
        ("t::b".to_string(), Some(BTreeSet::from([1]))),
    ];
    // Not every test of it has run alone: nothing is named.
    let before = by.clone();
    name(&mut by, 0, &alone, 3);
    assert_eq!(by, before);
    name(&mut by, 0, &alone, 2);
    assert_eq!(by[&1][&0], set(&["t::a", "t::b"]));
    // Another binary's is left as it was.
    assert_eq!(by[&1][&1], None);
    assert_eq!(by[&2][&0], set(&["t::a"]));
    // None reached it alone: the whole binary still runs.
    assert_eq!(by[&3][&0], None);
}

#[test]
fn a_test_that_fails_alone_leaves_every_function_to_the_whole_binary() {
    let mut by = BTreeMap::from([(1, BTreeMap::from([(0, None)]))]);
    let alone = [
        ("t::a".to_string(), Some(BTreeSet::from([1]))),
        ("t::b".to_string(), None),
    ];
    name(&mut by, 0, &alone, 2);
    assert_eq!(by[&1][&0], None);
}

fn binary(package: &str, path: PathBuf) -> Binary {
    Binary {
        package: package.into(),
        dir: path.parent().unwrap().to_path_buf(),
        root: "src/lib.rs".into(),
        path,
        env: Default::default(),
    }
}

fn mutant(package: Option<&str>) -> CargoMutant {
    let span =
        serde_json::json!({"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 2}});
    serde_json::from_value(serde_json::json!({
        "name": "src/lib.rs:1:1: m",
        "file": "src/lib.rs",
        "package": package,
        "span": span,
        "function": {"span": span},
        "replacement": "0",
    }))
    .unwrap()
}

fn reached(by: BTreeMap<u32, BTreeMap<usize, super::Tests>>, tests: &[&str]) -> Reached {
    let tests: BTreeSet<String> = tests.iter().map(|test| test.to_string()).collect();
    Reached {
        by,
        took: vec![Duration::from_secs(1); 2],
        tests: vec![Arc::new(tests.clone()), Arc::new(tests)],
    }
}

#[test]
fn a_binary_is_counted_for_each_mutant_of_its_package_no_named_test_reached() {
    let binaries = [
        binary("a", PathBuf::from("/t/a")),
        binary("b", PathBuf::from("/t/b")),
    ];
    let reached = reached(
        BTreeMap::from([
            (1, BTreeMap::from([(0, None), (1, None)])),
            (2, BTreeMap::from([(0, set(&["t::a"]))])),
        ]),
        &[],
    );
    let mutants = [mutant(Some("a")), mutant(None), mutant(Some("a"))];
    // Mutants 1 and 2 in function 1, 3 in function 2.
    let functions = BTreeMap::from([(1, 1), (2, 1), (3, 2)]);
    let counted = whole(&reached, &binaries, &mutants, &functions);
    // Mutant 1 is of package a alone; mutant 3's function has tests named.
    assert_eq!(counted, BTreeMap::from([(0, 2), (1, 1)]));
}

/// A test binary that traces function 1 as reached, then exits as
/// `code`.
#[cfg(unix)]
fn script(dir: &Path, code: i32) -> PathBuf {
    let path = dir.join(format!("bin-{code}"));
    std::fs::write(
        &path,
        format!("#!/bin/sh\necho '1 main' >> \"$FLOT_SCHEMATA_TRACE/1\"\nexit {code}\n"),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn fast<'a>(policy: &'a Policy, cache: &'a Path, left: Duration, stop: &'a StopSignal) -> Fast<'a> {
    Fast {
        policy,
        cache,
        jobs: 1,
        memory: 1 << 30,
        deadline: Instant::now() + left,
        stop,
        tell: &|_| {},
    }
}

#[cfg(unix)]
#[test]
fn a_test_run_alone_names_what_it_reached_only_when_it_passes() {
    let dir = tempfile::tempdir().unwrap();
    let policy = parse_policy("").unwrap();
    let (cache, stop) = (dir.path().join("cache"), StopSignal::default());
    let fast = fast(&policy, &cache, Duration::from_secs(30), &stop);
    let reached = reached(BTreeMap::new(), &["t::a"]);
    let tests = ["t::a".to_string()];
    let passing = binary("a", script(dir.path(), 0));
    let alone = run(&fast, (0, &passing), &reached, &tests).unwrap();
    assert_eq!(alone, [("t::a".to_string(), Some(BTreeSet::from([1])))]);
    let failing = binary("a", script(dir.path(), 1));
    let alone = run(&fast, (0, &failing), &reached, &tests).unwrap();
    assert_eq!(alone, [("t::a".to_string(), None)]);
}

#[test]
fn nothing_runs_alone_past_the_budget_or_once_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let policy = parse_policy("").unwrap();
    let cache = dir.path().join("cache");
    let reached = reached(BTreeMap::new(), &["t::a"]);
    let tests = ["t::a".to_string()];
    let none = binary("a", dir.path().join("none"));
    let running = StopSignal::default();
    let spent = fast(&policy, &cache, Duration::ZERO, &running);
    assert!(run(&spent, (0, &none), &reached, &tests)
        .unwrap()
        .is_empty());
    let stopped = StopSignal::default();
    stopped.stop();
    let stopped = fast(&policy, &cache, Duration::from_secs(30), &stopped);
    assert!(run(&stopped, (0, &none), &reached, &tests)
        .unwrap()
        .is_empty());
}

/// A test binary that says, as libtest does, that a test failed, or
/// passes.
#[cfg(unix)]
fn libtest(dir: &Path, fails: bool) -> PathBuf {
    let path = dir.join(format!("libtest-{fails}"));
    let body = if fails {
        "printf '\\ntest result: FAILED.\\n'\nexit 101"
    } else {
        "exit 0"
    };
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn a_mutant_counts_the_binaries_it_ran_whole_until_one_caught_it() {
    let dir = tempfile::tempdir().unwrap();
    let policy = parse_policy("").unwrap();
    let (cache, stop) = (dir.path().join("cache"), StopSignal::default());
    let fast = fast(&policy, &cache, Duration::from_secs(30), &stop);
    let binaries = [
        binary("a", libtest(dir.path(), false)),
        binary("a", libtest(dir.path(), true)),
    ];
    // Function 1 runs both binaries whole; function 2 names the first's
    // test, and runs the second whole.
    let reached = reached(
        BTreeMap::from([
            (1, BTreeMap::from([(0, None), (1, None)])),
            (2, BTreeMap::from([(0, set(&["t::a"])), (1, None)])),
        ]),
        &["t::a"],
    );
    let mutants = [mutant(Some("a")), mutant(Some("a"))];
    let functions = BTreeMap::from([(1, 1), (2, 2)]);
    let (caught, notes, _) = run_mutants(&fast, &binaries, &reached, &mutants, (&functions, None));
    assert_eq!(caught, BTreeSet::from([0, 1]));
    assert!(
        notes[0].ends_with("mutant 1 caught in 2 runs, 2 of whole binaries"),
        "{notes:?}"
    );
    assert!(
        notes[1].ends_with("mutant 2 caught in 2 runs, 1 of whole binaries"),
        "{notes:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_mutant_tried_until_a_time_is_not_run_past_it_and_told_only_when_caught() {
    let dir = tempfile::tempdir().unwrap();
    let policy = parse_policy("").unwrap();
    let (cache, stop) = (dir.path().join("cache"), StopSignal::default());
    let fast = fast(&policy, &cache, Duration::from_secs(30), &stop);
    let by = BTreeMap::from([(1, BTreeMap::from([(0, None)]))]);
    let (mutants, functions) = ([mutant(Some("a"))], BTreeMap::from([(1, 1)]));
    // Its time past, the binary that would catch it does not run.
    let failing = [binary("a", libtest(dir.path(), true))];
    let tried = (&functions, Some(Instant::now()));
    let (caught, notes, _) =
        run_mutants(&fast, &failing, &reached(by.clone(), &[]), &mutants, tried);
    assert!(caught.is_empty() && notes.is_empty(), "{notes:?}");
    // In time, one no test caught is left to test again, untold.
    let passing = [binary("a", libtest(dir.path(), false))];
    let until = Some(Instant::now() + Duration::from_secs(30));
    let (caught, notes, _) = run_mutants(
        &fast,
        &passing,
        &reached(by, &[]),
        &mutants,
        (&functions, until),
    );
    assert!(caught.is_empty() && notes.is_empty(), "{notes:?}");
}

#[cfg(unix)]
#[test]
fn a_try_tells_the_mutants_every_binary_ran_to_the_end_apart_from_those_cut_short() {
    let dir = tempfile::tempdir().unwrap();
    let policy = parse_policy("").unwrap();
    let (cache, stop) = (dir.path().join("cache"), StopSignal::default());
    let fast = fast(&policy, &cache, Duration::from_secs(30), &stop);
    let reached = reached(BTreeMap::from([(1, BTreeMap::from([(0, None)]))]), &[]);
    let (mutants, functions) = ([mutant(Some("a"))], BTreeMap::from([(1, 1)]));
    let at = |secs| Some(Instant::now() + Duration::from_millis(secs));
    // Its binary passes to the end: not caught, and nothing more to run.
    let passing = [binary("a", libtest(dir.path(), false))];
    let (caught, _, settled) = run_mutants(
        &fast,
        &passing,
        &reached,
        &mutants,
        (&functions, at(30_000)),
    );
    assert!(caught.is_empty());
    assert_eq!(settled, BTreeSet::from([1]));
    // Its binary still runs at the try's time: cut short, left open.
    let slow = dir.path().join("slow");
    std::fs::write(&slow, "#!/bin/sh\nsleep 5\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    let slow = [binary("a", slow)];
    let (caught, _, settled) = run_mutants(&fast, &slow, &reached, &mutants, (&functions, at(300)));
    assert!(caught.is_empty() && settled.is_empty(), "{settled:?}");
}
