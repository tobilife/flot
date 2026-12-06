//! What of a change the gate judges, and what it makes of a change nothing
//! shows the tests catch: none, one only to comments, one that only
//! deletes, one whose mutants do not build, build files, code hidden from
//! the mutants, code in a language with no tester, a rename, code behind a
//! feature, and a tree or a place outside the commit.

use crate::core::gate::Verdict;

use super::Fixture;

/// The verdict on HEAD by `policy`, and its reasons.
fn judged(fixture: &Fixture, policy: &str) -> (Verdict, Vec<String>, crate::core::gate::Scope) {
    let gated = fixture.gate(&fixture.policy(policy), None).unwrap();
    let receipt = gated.envelope.receipt;
    (receipt.verdict, receipt.reasons, receipt.scope)
}

#[test]
fn a_change_with_nothing_to_mutate_is_unproven_and_says_why() {
    let fixture = Fixture::new();
    let (verdict, reasons, _) = judged(&fixture, "");
    assert_eq!(
        (verdict, reasons),
        (
            Verdict::Unproven,
            vec!["no code changed since the base".into()]
        )
    );

    // A comment, and a file that is not code.
    fixture.edit("pub fn add", "/// The sum.\npub fn add");
    fixture.write("README.md", "gated\n");
    fixture.commit("docs");
    let (verdict, reasons, scope) = judged(&fixture, "");
    assert_eq!(verdict, Verdict::Unproven);
    assert!(
        reasons[0].starts_with("the change only moves code, or changes comments"),
        "{reasons:?}"
    );
    assert_eq!(
        (scope.left_out, scope.other),
        (vec!["src/lib.rs".into()], vec!["README.md".into()])
    );

    // A deletion.
    fixture.edit(
        "/// The sum.\npub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n",
        "",
    );
    fixture.edit(
        "    #[test]\n    fn adds() {\n        assert_eq!(super::add(2, 3), 5);\n    }\n",
        "",
    );
    fixture.commit("no add");
    let (verdict, reasons, scope) = judged(&fixture, "");
    assert_eq!(verdict, Verdict::Unproven);
    assert!(
        reasons[0].starts_with("the change only deletes code"),
        "{reasons:?}"
    );
    assert_eq!(scope.deleted, ["src/lib.rs"]);
}

#[test]
fn a_change_none_of_whose_mutants_build_is_unproven() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub struct Thing(pub Box<u8>);\n\npub fn make() -> Thing {\n    Thing(Box::new(5))\n}\n\n#[cfg(test)]",
    );
    fixture.commit("make");
    let (verdict, reasons, _) = judged(&fixture, "");
    assert_eq!(
        (verdict, reasons),
        (
            Verdict::Unproven,
            vec!["the one mutant made of the change did not build, so it was not tested".into()]
        )
    );
}

#[test]
fn a_build_file_code_hidden_from_the_mutants_or_with_no_tester_is_unproven_and_named() {
    let fixture = Fixture::new();
    fixture.write("build.rs", "fn main() {\n    let _ = 1 + 2;\n}\n");
    fixture.write("tools/gen.rb", "puts 1\n");
    fixture.edit(
        "#[cfg(test)]",
        "#[mutants::skip]\npub fn hidden(a: u32) -> u32 {\n    a * 2\n}\n\n#[cfg(test)]",
    );
    fixture.commit("a build script, code it skips, and Ruby");
    let (verdict, reasons, scope) = judged(&fixture, "");
    assert_eq!(verdict, Verdict::Unproven, "{reasons:?}");
    let named: Vec<(&str, &str)> = scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), &u.reason[..20]))
        .collect();
    assert_eq!(
        named,
        [
            ("build.rs", "the policy names it "),
            ("src/lib.rs", "it has `#[mutants::s"),
            ("tools/gen.rb", "flot gate has no mut"),
        ]
    );
    assert_eq!(
        reasons[0],
        "3 changed files no mutant can prove: build.rs, src/lib.rs, tools/gen.rb"
    );
}

#[test]
fn a_renamed_file_is_judged_at_its_new_path_and_code_behind_a_feature_is_built() {
    let fixture = Fixture::with(&[("src/old.rs", "pub fn three() -> u32 {\n    3\n}\n\n#[test]\nfn is_three() {\n    assert_eq!(three(), 3);\n}\n")]);
    std::fs::remove_file(fixture.root().join("src/old.rs")).unwrap();
    fixture.write(
        "src/new.rs",
        "pub fn three() -> u32 {\n    3\n}\n\n#[test]\nfn is_three() {\n    assert_eq!(three(), 3);\n}\n\n#[cfg(feature = \"extra\")]\npub fn twice(a: u32) -> u32 {\n    a * 2\n}\n\n#[cfg(all(test, feature = \"extra\"))]\n#[test]\nfn doubles() {\n    assert_eq!(twice(3), 6);\n}\n",
    );
    fixture.edit("pub fn add", "pub mod new;\n\npub fn add");
    fixture.commit("old.rs as new.rs, with twice");
    // Each process held to 3 GiB, which builds and tests it.
    let gated = fixture
        .gate(&fixture.policy("memory_mb = 3072"), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    let (verdict, reasons, scope) = (receipt.verdict, &receipt.reasons, &receipt.scope);
    assert_eq!(verdict, Verdict::Pass, "{reasons:?}");
    // The schemata are built with the feature too.
    #[cfg(unix)]
    {
        let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
        // The tests of `new` catch them all: the rest never run.
        let near = "s  ran the 2 tests near the change, which caught 4 mutants\n";
        assert!(log.contains(near), "{log}");
        assert!(!log.contains("ran the tests unmutated"), "{log}");
        assert!(!log.contains("checked the cfgs"), "{log}");
    }
    assert_eq!(scope.judged, ["src/lib.rs", "src/new.rs"]);
    // Held to 1 MiB, cargo cannot.
    #[cfg(target_os = "linux")]
    {
        let policy = fixture.policy("memory_mb = 1");
        let error = format!("{:#}", fixture.gate(&policy, None).err().unwrap());
        assert!(
            error.starts_with("cargo-mutants wrote no outcomes"),
            "{error}"
        );
    }
    assert_eq!(scope.deleted, ["src/old.rs"]);
    // Without the feature, nothing builds `twice`: on the schemata, which
    // tell code the build leaves out, its file proves nothing; cargo-mutants
    // alone calls its mutants missed.
    let (verdict, reasons, _) = judged(&fixture, "[rust]\nall_features = false");
    #[cfg(unix)]
    assert_eq!(
        (verdict, reasons[0].as_str()),
        (
            Verdict::Unproven,
            "1 changed file no mutant can prove: src/new.rs"
        ),
        "{reasons:?}"
    );
    #[cfg(not(unix))]
    assert_eq!(verdict, Verdict::Fail, "{reasons:?}");
}

#[test]
fn the_gate_keeps_what_it_reads_and_writes_outside_the_work() {
    let fixture = Fixture::new();
    let inside = fixture.root().join("policy.toml");
    std::fs::write(&inside, "").unwrap();
    let out = fixture.outside("out");
    let error = |policy: &std::path::Path, out: &std::path::Path| {
        let request = super::Request {
            root: fixture.root(),
            base: Some("main"),
            policy: Some(policy),
            out: Some(out),
            key: None,
            cache: None,
            stop: &Default::default(),
            shard: None,
            progress: None,
        };
        format!("{:#}", super::gate(&request).err().unwrap())
    };
    let said = error(&inside, &out);
    assert!(
        said.starts_with("the policy ") && said.contains("is inside the work tree"),
        "{said}"
    );
    let policy = fixture.policy("");
    let said = error(&policy, &fixture.root().join("target/gate"));
    assert!(said.starts_with("the output directory "), "{said}");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("x"), "").unwrap();
    std::fs::remove_file(&inside).unwrap();
    let said = error(&policy, &out);
    assert!(
        said.ends_with("is not empty; the gate writes into a directory of its own"),
        "{said}"
    );
    let key = fixture.root().join("gate.key");
    let request = super::Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(&policy),
        out: Some(&fixture.outside("fresh")),
        key: Some(&key),
        cache: None,
        stop: &Default::default(),
        shard: None,
        progress: None,
    };
    let said = format!("{:#}", super::gate(&request).err().unwrap());
    assert!(said.starts_with("the signing key "), "{said}");
    let gated = fixture.gate(&policy, None).unwrap();
    assert_eq!(gated.envelope.receipt.verdict, Verdict::Unproven);
}

#[test]
fn the_gate_runs_from_the_top_of_the_work_and_sees_through_links_into_it() {
    let fixture = Fixture::new();
    let policy = fixture.policy("");
    let error = |root: &std::path::Path, out: &std::path::Path| {
        let request = super::Request {
            root,
            base: Some("main"),
            policy: Some(&policy),
            out: Some(out),
            key: None,
            cache: None,
            stop: &Default::default(),
            shard: None,
            progress: None,
        };
        format!("{:#}", super::gate(&request).err().unwrap())
    };
    let said = error(&fixture.root().join("src"), &fixture.outside("out"));
    assert!(
        said.starts_with("the gate runs from the top of the work tree, "),
        "{said}"
    );
    #[cfg(unix)]
    {
        let link = fixture.outside("link");
        std::os::unix::fs::symlink(fixture.root(), &link).unwrap();
        let said = error(fixture.root(), &link.join("gate"));
        assert!(
            said.starts_with("the output directory ") && said.contains("is inside the work tree"),
            "{said}"
        );
    }
}

#[test]
fn rust_the_policy_does_not_judge_is_named_not_said_unchanged() {
    let fixture = Fixture::new();
    fixture.edit(
        "pub fn add",
        "pub fn mul(a: u32, b: u32) -> u32 {\n    a * b\n}\n\npub fn add",
    );
    fixture.commit("mul");
    for (policy, why) in [
        ("[rust]\ncode = [\"nothing/**\"]", "outside rust.code"),
        ("exclude = [\"**\"]", "excluded"),
    ] {
        let (verdict, reasons, _) = judged(&fixture, policy);
        assert_eq!(
            (verdict, reasons),
            (
                Verdict::Unproven,
                vec![format!(
                    "no changed file is code the policy judges: src/lib.rs is {why}"
                )]
            )
        );
    }
}
