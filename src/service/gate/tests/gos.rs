//! A change to Go, judged by gremlins in a checkout of HEAD outside the
//! work tree.
//!
//! It needs Go and gremlins, so it is ignored unless run by name; CI's
//! `gate-go` job runs it.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

const AGE: &str =
    "package age\n\nconst Adult = 18\n\nfunc IsAdult(age int) bool {\n\treturn age >= Adult\n}\n";

const TESTS: &str = "package age\n\nimport \"testing\"\n\nfunc TestAnAdultIsOne(t *testing.T) {\n\tif !IsAdult(30) {\n\t\tt.Fatal(\"30 is an adult\")\n\t}\n}\n";

#[test]
#[ignore = "needs Go and gremlins; CI's gate-go job runs it"]
fn a_change_to_go_fails_on_a_weak_test_and_passes_on_a_strong_one() {
    let fixture = Fixture::with(&[
        ("go.mod", "module example.com/age\n\ngo 1.22\n"),
        (".gitignore", "target\n"),
        (
            "age/doc.go",
            "// Package age tells ages apart.\npackage age\n",
        ),
    ]);
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    fixture.git(&["branch", "-f", "main"]);
    fixture.write("age/age.go", AGE);
    fixture.write("age/age_test.go", TESTS);
    fixture.commit("IsAdult, with a weak test");
    let policy = fixture.policy("");

    let weak = fixture.gate(&policy, None).unwrap();
    let receipt = &weak.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["age/age.go"]);
    assert_eq!(receipt.scope.left_out, ["age/age_test.go"]);
    assert!(
        receipt.engines.iter().any(|e| e.starts_with("gremlins ")),
        "{:?}",
        receipt.engines
    );
    let missed: Vec<String> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == Tested::Missed)
        .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
        .collect();
    assert_eq!(missed, ["age/age.go:6: replace >= with > in IsAdult"]);
    // Nothing of it is left in the work tree.
    assert_eq!(fixture.git(&["status", "--porcelain", "--ignored"]), "");

    let strong = TESTS.replace(
        "!IsAdult(30)",
        "!IsAdult(30) || !IsAdult(18) || IsAdult(17)",
    );
    fixture.write("age/age_test.go", &strong);
    fixture.commit("test IsAdult at 17 and 18");
    let strong = fixture.gate(&policy, None).unwrap();
    let receipt = &strong.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert_eq!(receipt.mutants.len(), 2, "{receipt:#?}");
}
