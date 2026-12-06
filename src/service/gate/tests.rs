//! The gate end to end on a crate of its own, in a git repository of its
//! own, with cargo-mutants as it is installed: the verdicts, the receipt
//! and its check, and what of a change it judges.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;

use super::{gate, Gated, Request};

/// A weak test fails, the test that catches the mutants passes, and the
/// receipt holds until the repository or it changes.
mod verdicts;

/// What of a change the gate judges: nothing, only comments, deletions,
/// mutants that do not build, build files, renames, features.
mod scope;

/// The base, the policy and the output directory, unnamed.
mod defaults;

/// A mutant the policy allows, by the code it replaces.
mod allowed;

/// What QA found: a file under `b/`, a change with no mutant, an output
/// directory two gates take, the budget on the schemata, a forged verdict.
mod edges;

/// What the schemata catch, and what they leave to cargo-mutants.
#[cfg(unix)]
mod near;
#[cfg(unix)]
mod schemata;

/// A file `cargo test` does not build here: not tested, and unproven.
#[cfg(unix)]
mod unbuilt;
mod uncompiled;

/// The tests unmutated: code that does not build, a test that fails or
/// does not end, in the policy's time for them or in the budget.
mod unmutated;

/// A gate past its budget once it tested a mutant: what it tested stands.
mod budget;

/// A change to Go, judged by gremlins.
mod gos;
/// The gate's run of gremlins, and each way it fails.
mod gremlinsed;
/// A change to Java, judged by PIT, with a real Maven.
mod javas;
/// The gate's run of mutmut, and each way it fails.
mod mutmutted;
/// The gate's run of PIT, and each way it fails.
mod pitted;
/// A change to Python, judged by mutmut.
mod pythons;
/// A change to TypeScript, judged by StrykerJS.
mod scripts;
/// A change judged in shards, and their receipts merged.
mod sharded;
/// The gate's run of StrykerJS, and each way it fails.
mod stryked;

/// Each step a gate tells as it comes to it. Its gate runs the schemata,
/// which run only on Unix.
#[cfg(unix)]
mod progress;

/// A gate stopped while it runs ends then, with an error and no receipt.
/// Each run of the tests takes 3 s, so the gate is still running when it
/// is stopped, and one that does not stop still ends, failing this test
/// rather than holding it or leaving its processes behind.
#[test]
fn a_gate_stopped_ends_with_an_error_and_writes_no_receipt() {
    let fixture = Fixture::new();
    fixture.edit("a + b", "a + b + 0 * slow()");
    fixture.write(
        "src/slow.rs",
        "pub fn slow() -> u32 {\n    std::thread::sleep(std::time::Duration::from_secs(3));\n    0\n}\n",
    );
    fixture.edit("pub fn add", "mod slow;\nuse slow::slow;\n\npub fn add");
    fixture.commit("slow");
    let (policy, out) = (fixture.policy(""), fixture.outside("out"));
    let stop = crate::engine::exec::StopSignal::default();
    let gated = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(1));
            stop.stop();
        });
        gate(&Request {
            root: fixture.root(),
            base: Some("main"),
            policy: Some(&policy),
            out: Some(&out),
            key: None,
            cache: Some(&fixture.outside("cache")),
            stop: &stop,
            shard: None,
            progress: None,
        })
    });
    let error = format!("{:#}", gated.err().expect("a gate stopped judges nothing"));
    assert!(error.contains("the gate was stopped"), "{error}");
    assert!(!out.join("receipt.json").exists());
}

/// The budgets of the gates whose fake tester sleeps past them, the
/// shortest first: on a runner not that busy each such test waits out the
/// shortest, and every mutant of flot's own, whose tests these are among,
/// is tested that much sooner. A gate whose budget ran out before its fake
/// was reached, as on a busy runner, is run again by the next.
const SHORT: [u64; 3] = [2, 8, 60];

/// What `gate` comes to, and by which budget: the first of [`SHORT`] by
/// which `reached` says it reached what it is to be stopped in, or the
/// last.
pub(super) fn short<T>(gate: impl Fn(u64) -> T, reached: impl Fn(&T) -> bool) -> (u64, T) {
    let (last, shorter) = SHORT.split_last().unwrap();
    for &budget in shorter {
        let came = gate(budget);
        if reached(&came) {
            return (budget, came);
        }
    }
    (*last, gate(*last))
}

/// The crate before the change: one function and its test.
const BASE: &str = "pub fn add(a: u32, b: u32) -> u32 {
    a + b
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds() {
        assert_eq!(super::add(2, 3), 5);
    }
}
";

/// A crate in a repository whose `main` is [`BASE`], on a branch `work`,
/// and a directory outside it for the policy, the key and the output.
pub(super) struct Fixture {
    repo: tempfile::TempDir,
    outside: tempfile::TempDir,
    made: AtomicU32,
}

impl Fixture {
    /// The crate, its base also holding `files`.
    pub(super) fn with(files: &[(&str, &str)]) -> Fixture {
        let fixture = Fixture {
            repo: tempfile::tempdir().unwrap(),
            outside: tempfile::tempdir().unwrap(),
            made: AtomicU32::new(0),
        };
        fixture.write(
            "Cargo.toml",
            "[package]\nname = \"gated\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[features]\nextra = []\n",
        );
        fixture.write("src/lib.rs", BASE);
        fixture.write(".gitignore", "target\n");
        for (path, text) in files {
            fixture.write(path, text);
        }
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture.commit("base");
        fixture.git(&["checkout", "-q", "-b", "work"]);
        fixture
    }

    pub(super) fn new() -> Fixture {
        Fixture::with(&[])
    }

    pub(super) fn root(&self) -> &Path {
        self.repo.path()
    }

    pub(super) fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// `src/lib.rs` with `before` replaced by `after`.
    pub(super) fn edit(&self, before: &str, after: &str) {
        let path = self.root().join("src/lib.rs");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(before), "{before:?} is not in {text}");
        std::fs::write(path, text.replacen(before, after, 1)).unwrap();
    }

    /// Run git here, as a host with no git identity of its own.
    pub(super) fn git(&self, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(self.root())
            .env(
                "GIT_CONFIG_GLOBAL",
                self.outside.path().join("no-gitconfig"),
            )
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    pub(super) fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    /// A path outside the repository, made for this test once.
    pub(super) fn outside(&self, name: &str) -> PathBuf {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        self.outside.path().join(format!("{made}-{name}"))
    }

    /// A policy outside the repository, testing one mutant at a time.
    pub(super) fn policy(&self, text: &str) -> PathBuf {
        let path = self.outside("policy.toml");
        std::fs::write(&path, format!("jobs = 1\n{text}")).unwrap();
        path
    }

    /// The gate on HEAD since `main`, by `policy`, into a directory of its
    /// own, signed with `key` when given.
    pub(super) fn gate(&self, policy: &Path, key: Option<&Path>) -> Result<Gated> {
        let out = self.outside("out");
        gate(&Request {
            root: self.root(),
            base: Some("main"),
            policy: Some(policy),
            out: Some(&out),
            key,
            cache: Some(&self.outside.path().join("cache")),
            stop: &Default::default(),
            shard: None,
            progress: None,
        })
    }
}
