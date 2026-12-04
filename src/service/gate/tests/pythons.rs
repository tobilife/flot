//! A change to Python, judged by mutmut in a checkout of HEAD outside the
//! work tree, the project installed there by uv.
//!
//! It needs uv, and the packages it installs, from its cache or the
//! network, so it is ignored unless run by name; CI's `gate-py` job runs it.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

const PROJECT: &str = r#"[project]
name = "agepkg"
version = "0.1.0"
requires-python = ">=3.10"

[dependency-groups]
dev = ["pytest>=8", "mutmut>=3.10"]

[build-system]
requires = ["hatchling"]
build-backend = "hatchling.build"

[tool.mutmut]
source_paths = ["src/agepkg"]
"#;

const TESTS: &str =
    "from agepkg import is_adult\n\n\ndef test_an_adult_is_one():\n    assert is_adult(30)\n";

#[test]
#[ignore = "needs uv and what it installs; CI's gate-py job runs it"]
fn a_change_to_python_fails_on_a_weak_test_and_passes_on_a_strong_one() {
    let fixture = Fixture::with(&[
        ("pyproject.toml", PROJECT),
        (".gitignore", "target\n.venv\nmutants\n__pycache__\n"),
        ("src/agepkg/__init__.py", "ADULT = 18\n"),
    ]);
    fixture.write(
        "src/agepkg/__init__.py",
        "ADULT = 18\n\n\ndef is_adult(age):\n    return age >= ADULT\n",
    );
    fixture.write("tests/test_age.py", TESTS);
    fixture.commit("is_adult, with a weak test");
    let policy = fixture.policy("");

    let weak = fixture.gate(&policy, None).unwrap();
    let receipt = &weak.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["src/agepkg/__init__.py"]);
    assert_eq!(receipt.scope.left_out, ["tests/test_age.py"]);
    assert!(
        receipt.engines.iter().any(|e| e.starts_with("mutmut 3.")),
        "{:?}",
        receipt.engines
    );
    let missed: Vec<String> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == Tested::Missed)
        .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
        .collect();
    assert_eq!(
        missed,
        ["src/agepkg/__init__.py:5: replace return age >= ADULT with return age > ADULT in is_adult"]
    );
    // Nothing of it is left in the work tree.
    assert_eq!(fixture.git(&["status", "--porcelain", "--ignored"]), "");

    fixture.write(
        "tests/test_age.py",
        &format!(
            "{TESTS}\n\ndef test_18_is_the_edge():\n    assert is_adult(18) and not is_adult(17)\n"
        ),
    );
    fixture.commit("test is_adult at 17 and 18");
    let strong = fixture.gate(&policy, None).unwrap();
    let receipt = &strong.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert!(!receipt.mutants.is_empty(), "{receipt:#?}");
}
