//! The README ships in English, Korean, Chinese and Japanese, and every
//! release updates all four, and the Claude Code plugin with them. A version
//! bump that leaves one behind fails here, before a tag is pushed.

const READMES: [&str; 4] = [
    "README.md",
    "docs/readme/README_ko.md",
    "docs/readme/README_zh.md",
    "docs/readme/README_ja.md",
];

fn read(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|error| panic!("cannot read {path}: {error}"))
}

#[test]
fn every_readme_names_the_release_being_built() {
    let version = env!("CARGO_PKG_VERSION");
    for readme in READMES {
        assert!(
            read(readme).contains(&format!("**{version}**")),
            "{readme} does not name release {version}; update all four READMEs"
        );
    }
}

#[test]
fn every_readme_links_the_other_three() {
    let links = [
        (
            "README.md",
            [
                "docs/readme/README_ko.md",
                "docs/readme/README_zh.md",
                "docs/readme/README_ja.md",
            ],
        ),
        (
            "docs/readme/README_ko.md",
            ["../../README.md", "README_zh.md", "README_ja.md"],
        ),
        (
            "docs/readme/README_zh.md",
            ["../../README.md", "README_ko.md", "README_ja.md"],
        ),
        (
            "docs/readme/README_ja.md",
            ["../../README.md", "README_ko.md", "README_zh.md"],
        ),
    ];
    for (readme, others) in links {
        let text = read(readme);
        for other in others {
            assert!(
                text.contains(&format!("]({other})")),
                "{readme} does not link {other}"
            );
        }
    }
}

#[test]
fn the_claude_code_plugin_names_the_release_being_built() {
    let manifest: serde_json::Value =
        serde_json::from_str(&read("plugins/claude-code/.claude-plugin/plugin.json"))
            .expect("plugin.json is JSON");
    assert_eq!(
        manifest["version"],
        env!("CARGO_PKG_VERSION"),
        "plugins/claude-code/.claude-plugin/plugin.json names another version"
    );
    let marketplace: serde_json::Value =
        serde_json::from_str(&read(".claude-plugin/marketplace.json"))
            .expect("marketplace.json is JSON");
    let entry = &marketplace["plugins"][0];
    assert_eq!(entry["name"], manifest["name"]);
    assert_eq!(entry["source"], "./plugins/claude-code");
}

#[test]
fn the_github_actions_install_the_release_being_built() {
    let wanted = format!(
        "  version:\n    description: flot release to install, 0.2.4 or later, which carry a build provenance attestation; `path` uses the flot already on PATH.\n    default: \"{v}\"\n",
        v = env!("CARGO_PKG_VERSION")
    );
    for action in ["action.yml", "gate/action.yml"] {
        assert!(
            read(action).contains(&wanted),
            "{action} installs another version by default"
        );
    }
    for uses in ["tobilife/flot", "tobilife/flot/gate"] {
        let uses = format!("uses: {uses}@v{}", env!("CARGO_PKG_VERSION"));
        assert!(
            read("docs/ci.md").contains(&uses),
            "docs/ci.md does not have `{uses}`"
        );
    }
}

/// CI and the release build with the toolchain rust-toolchain.toml pins, so
/// a run signed here is reused there; the MSRV check builds with
/// `rust-version`.
#[test]
fn the_workflows_build_with_the_pinned_toolchain() {
    let msrv = read("Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = "))
        .expect("Cargo.toml names rust-version")
        .trim_matches('"')
        .to_string();
    assert!(
        read("rust-toolchain.toml").contains("\nchannel = \""),
        "rust-toolchain.toml pins a channel"
    );
    for workflow in [".github/workflows/ci.yml", ".github/workflows/release.yml"] {
        let lines: Vec<String> = read(workflow).lines().map(str::to_string).collect();
        for (at, line) in lines.iter().enumerate() {
            let Some(version) = line.trim().strip_prefix("- uses: dtolnay/rust-toolchain@") else {
                continue;
            };
            if version == msrv {
                assert!(
                    lines
                        .iter()
                        .any(|l| l.trim() == format!("RUSTUP_TOOLCHAIN: \"{msrv}\"")),
                    "{workflow}:{}: the MSRV job sets RUSTUP_TOOLCHAIN over rust-toolchain.toml",
                    at + 1
                );
                continue;
            }
            assert_eq!(version, "master", "{workflow}:{}", at + 1);
            assert!(
                lines[at + 1..]
                    .iter()
                    .take(3)
                    .any(|l| l.trim() == "toolchain: ${{ steps.rust.outputs.toolchain }}"),
                "{workflow}:{}: installs the toolchain rust-toolchain.toml pins",
                at + 1
            );
        }
    }
}

/// A plain YAML value that ends in `:` or holds `: `, as a test filter
/// `tests::scripts::` does, is a key, and GitHub runs no job of a workflow
/// that does not parse: such a value is quoted.
#[test]
fn the_workflows_quote_a_value_yaml_would_read_as_a_key() {
    for workflow in [".github/workflows/ci.yml", ".github/workflows/release.yml"] {
        // The indent of the key of the block scalar the line may be in.
        let mut block: Option<usize> = None;
        for (at, line) in read(workflow).lines().enumerate() {
            let indent = line.len() - line.trim_start().len();
            match block {
                Some(key) if indent > key || line.trim().is_empty() => continue,
                _ => block = None,
            }
            let entry = line.trim_start().trim_start_matches("- ");
            if entry.starts_with('#') {
                continue;
            }
            let Some((_, value)) = entry.split_once(": ") else {
                continue;
            };
            if value.starts_with(['|', '>']) {
                block = Some(indent);
            }
            let plain = !value.starts_with(['"', '\'', '|', '>', '{', '[']);
            assert!(
                !(plain && (value.ends_with(':') || value.contains(": "))),
                "{workflow}:{}: quote `{value}`",
                at + 1
            );
        }
    }
}

/// flot.toml proves each claim with its own `cargo test` selection, so a test
/// target that no step selects would never be run by the self-check.
#[test]
fn every_test_target_is_run_by_a_step_of_the_self_check() {
    let flow: toml::Value = toml::from_str(&read("flot.toml")).expect("flot.toml is TOML");
    let proofs: Vec<Vec<&str>> = flow["step"]
        .as_array()
        .expect("flot.toml has steps")
        .iter()
        .filter_map(|step| step.get("verify")?.as_str())
        .map(|verify| verify.split_whitespace().collect())
        .collect();
    for (flag, what) in [("--lib", "the unit tests"), ("--doc", "the doc tests")] {
        assert!(
            proofs.iter().flatten().any(|word| *word == flag),
            "no step of flot.toml proves {what} (`{flag}`)"
        );
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(dir).expect("tests/ is readable") {
        let path = entry.expect("tests/ lists").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let target = path.file_stem().unwrap().to_string_lossy().into_owned();
            assert!(
                proofs.iter().any(|words| words
                    .windows(2)
                    .any(|pair| pair == ["--test", target.as_str()])),
                "no step of flot.toml proves tests/{target}.rs (`--test {target}`)"
            );
        }
    }
}

/// The tools a workflow's `check` job installs, as `taiki-e/install-action`
/// is told them.
fn check_tools(workflow: &str) -> Vec<String> {
    let text = read(workflow);
    let job: Vec<&str> = text
        .lines()
        .skip_while(|line| *line != "  check:")
        .skip(1)
        .take_while(|line| !(line.starts_with("  ") && !line.starts_with("   ")))
        .collect();
    let mut tools: Vec<String> = job
        .iter()
        .filter_map(|line| line.trim().strip_prefix("tool: "))
        .flat_map(|tools| tools.split(','))
        .map(str::to_string)
        .collect();
    tools.sort();
    tools
}

/// 0.5.0's release ran the tests without cargo-nextest, which CI's had, and
/// failed before it built anything: the release's tests run with the tools
/// CI's do.
#[test]
fn the_release_tests_with_the_tools_ci_tests_with() {
    let ci = check_tools(".github/workflows/ci.yml");
    assert!(ci.contains(&"cargo-nextest".to_string()), "{ci:?}");
    assert_eq!(check_tools(".github/workflows/release.yml"), ci);
}

#[path = "readme/structure.rs"]
mod structure;
