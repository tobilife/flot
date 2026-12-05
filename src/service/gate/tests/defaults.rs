//! The gate with nothing named but the work tree: the base git has, the
//! policy an empty file is, and a directory of its own under the user's
//! state directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::core::gate::Verdict;
use crate::service::gate::{gate, out, verify, Request};

use super::Fixture;

#[test]
fn unnamed_the_base_is_one_git_has_and_the_policy_is_an_empty_file() {
    let fixture = Fixture::new();
    fixture.commit("nothing");
    let out = fixture.outside("out");
    let gated = gate(&Request {
        root: fixture.root(),
        base: None,
        policy: None,
        out: Some(&out),
        key: None,
        cache: None,
        stop: &Default::default(),
        shard: None,
        progress: None,
    })
    .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.base.rev, "main");
    assert_eq!(receipt.base.commit, fixture.git(&["rev-parse", "main"]));
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    // No mutant listed: the schemata are not tried.
    assert!(!gated.path.with_file_name("schemata.log").exists());

    // An empty policy file is the same policy, and the same digest.
    let empty = fixture.outside("empty.toml");
    std::fs::write(&empty, "").unwrap();
    let named = fixture.gate(&empty, None).unwrap().envelope.receipt;
    assert_eq!(named.policy_digest, receipt.policy_digest);
    let check = |policy: Option<&Path>| {
        verify(fixture.root(), &gated.path, policy, None)
            .unwrap()
            .refusals
    };
    assert_eq!(check(None), Vec::<String>::new());
    assert_eq!(check(Some(&empty)), Vec::<String>::new());
    let other = fixture.outside("other.toml");
    std::fs::write(&other, "allow_timeouts = true\n").unwrap();
    let refused = check(Some(&other));
    assert!(refused[0].starts_with("the policy differs"), "{refused:?}");
}

#[test]
fn a_work_tree_with_no_cargo_toml_at_its_top_is_not_judged() {
    let fixture = Fixture::new();
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    let error = fixture.gate(&fixture.policy(""), None).err().unwrap();
    assert_eq!(
        format!("{error:#}"),
        "flot gate judges Rust, JavaScript or TypeScript, Python, Go, and Java: the work tree has no Cargo.toml, package.json, pyproject.toml, setup.py, setup.cfg, go.mod or pom.xml at its top, nor above a changed JavaScript, TypeScript, Python, Go or Java file"
    );
}

/// An absolute path on this system.
fn absolute(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

/// The variables `set` names, and no others.
fn env<'a>(set: &'a [(&'a str, &'a Path)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| {
        set.iter()
            .find(|(set, _)| *set == name)
            .map(|(_, value)| value.as_os_str().to_owned())
    }
}

#[test]
fn unnamed_the_output_is_a_new_directory_under_the_state_directory() {
    let top = absolute("top");
    let head = "0123456789abcdef0123";
    let (xdg, home, local) = (absolute("xdg"), absolute("home"), absolute("local"));
    let all = [
        ("XDG_STATE_HOME", xdg.as_path()),
        ("HOME", home.as_path()),
        ("LOCALAPPDATA", local.as_path()),
    ];
    let dir = |set: &[(&str, &Path)], windows| out::dir(env(set), windows, &top, head, 42);
    let repository = crate::core::digest::bytes(top.as_os_str().as_encoded_bytes());
    let under = |state: &Path| {
        state
            .join("flot")
            .join("gate")
            .join(&repository["sha256:".len()..][..12])
            .join("0123456789ab-42")
    };
    assert_eq!(dir(&all, false).unwrap(), under(&xdg));
    assert_eq!(dir(&all, true).unwrap(), under(&local));
    let state = home.join(".local").join("state");
    assert_eq!(dir(&all[1..], false).unwrap(), under(&state));
    // `$XDG_STATE_HOME` empty or relative is as if it were not set.
    let relative = Path::new("relative");
    let empty = Path::new("");
    for xdg in [relative, empty] {
        let set = [("XDG_STATE_HOME", xdg), all[1]];
        assert_eq!(dir(&set, false).unwrap(), under(&state));
    }
    // Another work tree, or another commit, is another directory.
    let other = out::dir(env(&all), false, &absolute("other"), head, 42).unwrap();
    assert_ne!(other.parent(), under(&xdg).parent());
    let short = out::dir(env(&all), false, &top, "abc", 42).unwrap();
    assert_eq!(short, under(&xdg).with_file_name("abc-42"));

    for (set, windows, name) in [
        (&all[..1], true, "LOCALAPPDATA"),
        (&[("HOME", empty), all[2]][..], false, "HOME"),
    ] {
        assert_eq!(
            dir(set, windows).unwrap_err().to_string(),
            format!(
                "{name} is not set, so the gate has no directory to write to; name one with --out"
            )
        );
    }
}

#[test]
fn a_state_directory_inside_the_work_tree_is_refused() {
    let top = tempfile::tempdir().unwrap();
    let inside = top.path().join("state");
    let set = [("XDG_STATE_HOME", inside.as_path())];
    let dir = out::dir(env(&set), false, top.path(), "0123456789abcdef", 1).unwrap();
    let error = out::outside(top.path(), &dir, "the output directory").unwrap_err();
    assert!(
        error.to_string().contains("is inside the work tree"),
        "{error}"
    );
}

#[test]
fn the_cache_is_one_directory_a_work_tree_under_the_cache_directory() {
    let top = absolute("top");
    let (xdg, home, local) = (absolute("xdg"), absolute("home"), absolute("local"));
    let all = [
        ("XDG_CACHE_HOME", xdg.as_path()),
        ("HOME", home.as_path()),
        ("LOCALAPPDATA", local.as_path()),
    ];
    let repository = crate::core::digest::bytes(top.as_os_str().as_encoded_bytes());
    let repository = &repository["sha256:".len()..][..12];
    let cache = |set: &[(&str, &Path)], windows| out::cache(env(set), windows, &top);
    let under = |dir: PathBuf| dir.join("gate").join(repository);
    assert_eq!(cache(&all, false).unwrap(), under(xdg.join("flot")));
    assert_eq!(
        cache(&all[1..], false).unwrap(),
        under(home.join(".cache").join("flot"))
    );
    assert_eq!(
        cache(&all, true).unwrap(),
        under(local.join("flot").join("cache"))
    );
    assert_eq!(
        cache(&all[..1], true).unwrap_err().to_string(),
        "LOCALAPPDATA is not set"
    );
    assert_ne!(
        out::cache(env(&all), false, &absolute("other")).unwrap(),
        cache(&all, false).unwrap()
    );
}
