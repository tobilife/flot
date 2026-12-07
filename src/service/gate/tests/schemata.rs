//! The mutants found caught on the schemata, and those left to
//! cargo-mutants: a function the schemata cannot hold, and one only
//! threads no test is named for reach.

use crate::core::gate::Verdict;

use super::Fixture;

#[test]
fn a_function_the_schemata_cannot_hold_is_left_to_cargo_mutants() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub const fn double(x: u32) -> u32 {
    x * 2
}

pub fn triple(x: u32) -> u32 {
    x * 3
}

#[derive(Default)]
pub struct Opts {
    pub a: u32,
    pub b: u32,
}

pub fn options() -> Opts {
    Opts {
        a: 1,
        ..Opts::default()
    }
}

#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn doubles() {
        assert_eq!(super::double(3), 6);
    }

    #[test]
    fn reads_its_code_as_it_is() {
        // Run as cargo runs it, in its package with its variables.
        assert_eq!(std::env::var(\"CARGO_PKG_NAME\").unwrap(), \"gated\");
        let dir = std::env::var(\"CARGO_MANIFEST_DIR\").unwrap();
        assert_eq!(std::env::current_dir().unwrap(), std::path::Path::new(&dir));
        let path = format!(\"{dir}/src/lib.rs\");
        let built = [\"__flot\", \"_schemata(\"].concat();
        assert!(!std::fs::read_to_string(path).unwrap().contains(&built));
    }

    #[test]
    fn triples_in_another_thread_than_its_own() {
        assert_eq!(std::thread::Builder::new().name(\"helper\".into()).spawn(|| super::triple(4)).unwrap().join().unwrap(), 12);
    }

    #[test]
    fn triples_slowly_mutated() {
        if std::env::var(\"FLOT_SCHEMATA_MUTANT\").is_ok_and(|m| m != \"0\") {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        assert_eq!(super::triple(1), 3);
    }

    #[test]
    fn options_set_a() {
        assert_eq!(super::options().a, 1);
    }

    #[test]
    fn triples_in_a_thread() {
        assert_eq!(std::thread::spawn(|| super::triple(3)).join().unwrap(), 9);
    }",
    );
    fixture.commit("double and triple");
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert_eq!(receipt.engines[1..], ["flot schemata"]);
    let out = gated.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("schemata.log")).unwrap();
    assert!(
        log.contains("built in 2 tries, 4 mutants left out, 0 unviable, 1 test binary\n"),
        "{log}"
    );
    // Threads no test is named for reach triple: its 4 mutants are tried
    // on the whole binary, stopped at the first test that fails, not after
    // the one that sleeps a minute, and no test needs to run alone.
    assert!(
        log.contains(" unmutated, then 6 mutants they reached, 6 caught\n"),
        "{log}"
    );
    assert!(!log.contains("alone, unmutated"), "{log}");
    assert!(!log.contains("s  ran 6 mutants"), "{log}");
    let each: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("  mutant "))
        .collect();
    assert_eq!(each.len(), 6, "{log}");
    let whole = |line: &&&str| line.ends_with(", 1 of whole binaries");
    assert_eq!(each.iter().filter(whole).count(), 4, "{log}");
    for line in &each {
        assert!(line.contains(" caught in 1 runs, "), "{log}");
        let secs: f64 = line
            .trim_start()
            .split('s')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(secs < 30.0, "{log}");
    }
    // A const fn cannot ask which mutant runs: cargo-mutants tests it.
    let planned = std::fs::read_to_string(out.join("mutants.out/mutants.json")).unwrap();
    assert!(
        planned.contains(" in double") && !planned.contains(" in triple"),
        "{planned}"
    );
    let triples = receipt
        .mutants
        .iter()
        .filter(|m| m.mutation.contains("triple"));
    assert_eq!(triples.count(), 4, "{receipt:#?}");
    // cargo-mutants tests a field deleted whatever `--re` says; it is
    // counted once, as the schemata found it.
    assert!(planned.contains("delete field a"), "{planned}");
    let mut each: Vec<_> = receipt
        .mutants
        .iter()
        .map(|m| (m.line, &m.mutation))
        .collect();
    each.dedup();
    assert_eq!(
        (each.len(), receipt.mutants.len()),
        (10, 10),
        "{receipt:#?}"
    );
}

#[test]
fn tests_that_fail_unmutated_on_the_schemata_leave_every_mutant_to_cargo_mutants() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {
    x * 3
}

#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn triples_unless_traced() {
        assert!(std::env::var_os(\"FLOT_SCHEMATA_TRACE\").is_none());
        assert_eq!(super::triple(3), 9);
    }",
    );
    fixture.commit("triple");
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert_eq!(receipt.engines.len(), 1, "{:?}", receipt.engines);
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(log.contains("failed: the tests of "), "{log}");
    assert!(log.ends_with(" do not pass unmutated\n"), "{log}");
}

#[test]
fn a_policy_naming_the_test_threads_runs_the_mutants_with_them_and_an_arm_that_does_not_build_is_left_out(
) {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {\n    x * 3\n}\n\npub struct Plain(pub u32);\n\npub fn plain() -> Plain {\n    Plain(1)\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn triples() {\n        assert_eq!(super::triple(3), 9);\n        assert_eq!(super::plain().0, 1);\n    }",
    );
    // A program, built for the integration tests, that takes no arguments
    // is not a test binary.
    fixture.write("tests/it.rs", "#[test]\nfn runs() {}\n");
    fixture.write(
        "src/main.rs",
        "fn main() {\n    assert_eq!(std::env::args().count(), 1);\n}\n",
    );
    fixture.commit("triple, plain and a program");
    let policy = fixture.policy("[rust]\ntest_args = [\"--\", \"--test-threads=1\"]");
    let gated = fixture.gate(&policy, None).unwrap();
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(
        log.contains("built in 2 tries, 1 mutant left out, 1 unviable, 3 test binaries\n"),
        "{log}"
    );
    // The library's tests catch the 4 mutants they reach; the fifth, which
    // no test reaches, is not run again.
    assert!(
        log.contains(" unmutated, then 4 mutants they reached, 4 caught\n"),
        "{log}"
    );
    assert!(!log.contains("s  ran 1 mutant"), "{log}");
    // `Default::default()` of a type with none builds no more alone than
    // in the schemata: it is unviable there, and cargo-mutants, left the
    // one mutant no test caught, does not build it again.
    let out = gated.path.parent().unwrap();
    let planned = std::fs::read_to_string(out.join("mutants.out/mutants.json")).unwrap();
    assert!(!planned.contains(" in plain"), "{planned}");
    let receipt = &gated.envelope.receipt;
    let unviable: Vec<_> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == crate::core::mutants::Tested::Unviable)
        .map(|m| m.mutation.as_str())
        .collect();
    assert_eq!(unviable, ["replace plain -> Plain with Default::default()"]);
    assert_eq!(receipt.engines[1..], ["flot schemata"]);
    // The next run's copy keeps no file the work tree no longer has.
    std::fs::remove_file(fixture.root().join("src/main.rs")).unwrap();
    fixture.edit("        assert_eq!(super::plain().0, 1);\n", "        assert_eq!(super::plain().0, 1);\n        let main = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/main.rs\");\n        assert!(!std::path::Path::new(main).exists());\n");
    fixture.commit("no program");
    let gated = fixture.gate(&policy, None).unwrap();
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(
        log.contains(" unmutated, then 4 mutants they reached, 4 caught\n"),
        "{log}"
    );
}

#[test]
fn mutants_a_try_does_not_catch_in_its_time_run_on_the_tests_that_reached_them_alone() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {
    x * 3
}

#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn triples_in_a_thread_slowly_mutated() {
        if std::env::var(\"FLOT_SCHEMATA_MUTANT\").is_ok_and(|m| m != \"0\") {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        assert_eq!(std::thread::spawn(|| super::triple(3)).join().unwrap(), 9);
    }",
    );
    fixture.commit("triple");
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    // The test that reaches triple sleeps past the 2 s the try has: its
    // tests run alone, and each mutant then runs the one that reached it,
    // not the whole binary.
    assert!(
        log.contains(" unmutated, then 4 mutants they reached, 0 caught\n"),
        "{log}"
    );
    assert!(log.contains("s  ran 2 tests alone, unmutated\n"), "{log}");
    assert!(log.contains("s  ran 4 mutants, 4 caught\n"), "{log}");
    let each: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("  mutant "))
        .collect();
    assert_eq!(each.len(), 4, "{log}");
    assert!(
        each.iter()
            .all(|line| line.ends_with(" caught in 1 runs, 0 of whole binaries")),
        "{log}"
    );
}
