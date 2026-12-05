//! The gate's policy, what it makes of a change, its verdict, and its
//! receipt.

use super::*;

/// The policy an empty file is, allowing timeouts or not.
fn timeouts(allowed: bool) -> Policy {
    let text = if allowed { "allow_timeouts = true" } else { "" };
    parse_policy(text).unwrap()
}

/// The policy's `[go]` table.
mod go;
/// The policy's `[java]` table.
mod java;
/// What a change judges.
mod judging;
/// Code in each language, judged or named.
mod languages;
/// The receipt, signed or not.
mod receipt;
/// Which mutants a shard tests, and shards merged.
mod shard;
/// A change none of whose code the policy judges.
mod unjudged;
/// Mutants the budget left untested.
mod untested;

#[test]
fn a_policy_left_empty_judges_rust_with_every_feature_and_reviews_build_files() {
    let policy = parse_policy("").unwrap();
    assert_eq!(policy.rust.code, ["**/*.rs"]);
    assert!(Policy::matches(&policy.review, "build.rs"));
    assert!(Policy::matches(&policy.review, "crates/a/build.rs"));
    assert!(Policy::matches(&policy.review, ".cargo/mutants.toml"));
    assert!(Policy::matches(&policy.review, "rust-toolchain.toml"));
    assert!(!Policy::matches(&policy.review, "src/build.rs.txt"));
    assert!(Policy::matches(&policy.rust.code, "lib.rs"));
    assert!(Policy::matches(&policy.rust.code, "src/a/b.rs"));
    // A `*` stays within one directory.
    assert!(!Policy::matches(&["src/*.rs".into()], "src/a/b.rs"));
    assert_eq!(policy.budget_secs, BUDGET_SECS);
    assert!(policy.rust.schemata && !policy.rust.nextest);
    assert_eq!(
        policy.args(),
        ["--no-config", "--all-features", "--cap-lints=true"]
    );
    // A `[rust]` table that names some keys keeps the rest as they are.
    let some = parse_policy("[rust]\ntimeout_secs = 9").unwrap();
    assert_eq!(some.rust.code, ["**/*.rs"]);
    assert!(some.rust.all_features && some.rust.cap_lints && some.rust.schemata);
    // JavaScript's build files are for review too, and its code is each
    // of its extensions.
    for file in [
        "package.json",
        "web/package.json",
        "package-lock.json",
        "tsconfig.build.json",
        "stryker.config.mjs",
        "vitest.config.ts",
    ] {
        assert!(Policy::matches(&policy.review, file), "{file}");
    }
    assert!(Policy::matches(&policy.js.code, "web/a.tsx"));
    assert!(Policy::matches(&policy.js.code, "a.mjs"));
    assert_eq!(
        (
            policy.js.install.as_str(),
            &policy.js.runner,
            policy.js.timeout_ms
        ),
        ("npm ci", &None, None)
    );
    let js = parse_policy(
        "[js]
install = \"pnpm i --frozen-lockfile\"\nrunner = \"jest\"\ntimeout_ms = 900",
    )
    .unwrap();
    assert_eq!(
        (
            js.js.install.as_str(),
            js.js.runner.as_deref(),
            js.js.timeout_ms
        ),
        ("pnpm i --frozen-lockfile", Some("jest"), Some(900))
    );
}

#[test]
fn a_policy_left_empty_judges_python_with_uv_and_its_mutmut_and_reviews_its_build_files() {
    let policy = parse_policy("").unwrap();
    for file in [
        "pyproject.toml",
        "api/pyproject.toml",
        "setup.py",
        "setup.cfg",
        "requirements-dev.txt",
        "conftest.py",
        "tests/conftest.py",
        "uv.lock",
        "poetry.lock",
        ".python-version",
    ] {
        assert!(Policy::matches(&policy.review, file), "{file}");
    }
    assert!(!Policy::matches(&policy.review, "src/setup_db.py"));
    assert!(Policy::matches(&policy.python.code, "src/a/b.py"));
    assert!(Policy::matches(&policy.python.code, "a.py"));
    assert_eq!(
        (
            policy.python.install.as_str(),
            policy.python.mutmut.as_str()
        ),
        ("uv sync", "uv run --no-sync mutmut")
    );
    let pip =
        parse_policy("[python]\ninstall = \"pip install -e .\"\nmutmut = \".venv/bin/mutmut\"")
            .unwrap();
    assert_eq!(pip.python.mutmut, ".venv/bin/mutmut");
}

#[test]
fn a_policy_says_how_the_gate_and_cargo_mutants_run() {
    let policy = parse_policy(
        r#"
exclude = ["src/gen/**"]
jobs = 2
memory_mb = 1024
allow_timeouts = true
budget_secs = 600

[rust]
code = ["src/**/*.rs"]
exclude_re = ["tests::"]
all_features = false
features = ["a", "b"]
cap_lints = false
timeout_secs = 60
build_timeout_secs = 120
test_args = ["--", "--test-threads=4"]
schemata = false
nextest = true
"#,
    )
    .unwrap();
    assert_eq!(
        policy.args(),
        [
            "--no-config",
            "--exclude",
            "src/gen/**",
            "--exclude-re",
            "tests::",
            "--features",
            "a,b",
            "--timeout",
            "60",
            "--build-timeout",
            "120",
            "--test-tool=nextest",
        ]
    );
    assert!(!Policy::matches(&policy.rust.code, "build.rs"));
    assert!(policy.allow_timeouts);
    assert_eq!((policy.jobs, policy.memory_mb), (Some(2), Some(1024)));
    assert_eq!(policy.budget_secs, 600);
    assert_eq!(policy.rust.test_args, ["--", "--test-threads=4"]);
    assert!(!policy.rust.schemata);
}

#[test]
fn a_policy_that_cannot_be_held_is_refused() {
    for (text, said) in [
        ("skip = true", "not a gate policy"),
        // Rust's keys are in its table, not at the top.
        (
            "schemata = false",
            "`schemata` is Rust's: move it under `[rust]`",
        ),
        (
            "exclude_re = []",
            "`exclude_re` is Rust's: move it under `[rust]`",
        ),
        ("[rust]\nskip = true", "not a gate policy"),
        ("[rust]\ncode = []", "`rust.code` is empty"),
        ("[rust]\ncode = [\"[\"]", "`[` is not a glob"),
        ("review = [\"[\"]", "`[` is not a glob"),
        ("exclude = [\"[\"]", "`[` is not a glob"),
        (
            "[rust]\nfeatures = [\"a\"]",
            "`rust.features` and `rust.all_features`",
        ),
        ("jobs = 0", "more than 0"),
        ("memory_mb = 0", "more than 0"),
        ("budget_secs = 0", "more than 0"),
        ("[js]\ninstall = \" \"", "`js.install` is empty"),
        ("[js]\ntimeout_ms = 0", "`js.timeout_ms` is more than 0"),
        ("[js]\ncode = [\"[\"]", "`[` is not a glob"),
        ("[js]\nskip = true", "not a gate policy"),
        (
            "[python]\ninstall = \" \"",
            "`python.install` and `python.mutmut` are each a command",
        ),
        (
            "[python]\nmutmut = \"\"",
            "`python.install` and `python.mutmut` are each a command",
        ),
        ("[python]\ncode = [\"[\"]", "`[` is not a glob"),
    ] {
        let error = format!("{:#}", parse_policy(text).unwrap_err());
        assert!(error.contains(said), "{text}: {error}");
    }
}

#[test]
fn a_policy_allows_a_mutant_by_its_file_mutation_and_code_not_its_line() {
    let policy = parse_policy(
        r#"
[[allow]]
file = "src/lib.rs"
mutation = "replace > with >= in larger"
code = "sha256:gt"
reason = "a == b returns the same value either way"
"#,
    )
    .unwrap();
    let (file, mutation) = ("src/lib.rs", "replace > with >= in larger");
    assert_eq!(
        policy.allowed(file, mutation, "sha256:gt"),
        Some("a == b returns the same value either way")
    );
    // The code it replaces changed, or it is another mutant.
    assert_eq!(policy.allowed(file, mutation, "sha256:other"), None);
    assert_eq!(policy.allowed("src/a.rs", mutation, "sha256:gt"), None);
    assert_eq!(policy.allowed(file, "replace > with <", "sha256:gt"), None);
    for (text, said) in [
        (
            "[[allow]]\nfile = \"a\"\nmutation = \"m\"\ncode = \"c\"\nreason = \" \"",
            "gives no reason",
        ),
        (
            "[[allow]]\nfile = \"a\"\nmutation = \"m\"\nreason = \"r\"",
            "not a gate policy",
        ),
    ] {
        let error = format!("{:#}", parse_policy(text).unwrap_err());
        assert!(error.contains(said), "{text}: {error}");
    }
}

#[test]
fn a_file_s_language_is_told_by_its_extension() {
    use language::Language;
    for (path, language) in [
        ("src/a.rs", Some(Language::Rust)),
        ("web/a.d.ts", Some(Language::JavaScript)),
        ("a.mjs", Some(Language::JavaScript)),
        ("build.gradle.kts", Some(Language::Kotlin)),
        ("x/y.hpp", Some(Language::Cpp)),
        ("lib/a.ex", Some(Language::Elixir)),
        ("a.rs.txt", None),
        ("x.rs/README", None),
        ("dir/.py", None),
        ("Makefile", None),
    ] {
        assert_eq!(Language::of(path), language, "{path}");
    }
    assert_eq!(Language::CSharp.name(), "C#");
}

#[test]
fn each_verdict_has_an_exit_code_of_its_own() {
    let codes: Vec<u8> = [
        Verdict::Pass,
        Verdict::Fail,
        Verdict::Unproven,
        Verdict::Error,
    ]
    .map(Verdict::exit_code)
    .to_vec();
    assert_eq!(codes, [0, 1, 2, 3]);
    assert_eq!(
        serde_json::to_string(&Verdict::Unproven).unwrap(),
        "\"UNPROVEN\""
    );
}
