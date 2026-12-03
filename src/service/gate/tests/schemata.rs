//! The mutants found caught on the schemata, and those left to
//! cargo-mutants: a function the schemata cannot hold, and one only a
//! thread no test is named for reaches.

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
        let path = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/lib.rs\");
        let built = [\"__flot\", \"_schemata(\"].concat();
        assert!(!std::fs::read_to_string(path).unwrap().contains(&built));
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
    assert!(
        receipt.engine.ends_with(", flot schemata"),
        "{}",
        receipt.engine
    );
    let out = gated.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("schemata.log")).unwrap();
    assert!(
        log.contains("built in 2 tries, 4 mutants left out, 1 test binaries\n"),
        "{log}"
    );
    assert!(log.contains("s  ran 6 mutants, 6 caught\n"), "{log}");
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
