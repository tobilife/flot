//! Which links to a secret are followed to it: those that go by the name
//! of one.

use super::*;
use crate::service::guard::paths::spellings;

/// Why the signing key, or a copy of it, is a secret.
const KEY: &str = "it is the signing key, or a copy flot keeps of one, and an agent that reads it can sign runs as the user";

/// Why the host secret is one.
const HOST: &str = "it is the host secret beside the signing key, which seals this host's trust list, and an agent that reads it can make a key of its own trusted and sign runs as the user";

/// Why the directory that holds the signing key is one.
const DIR: &str = "it holds the signing key, and an agent that reads it can sign runs as the user";

/// A link named the key's name, a copy's, the host secret's or the key
/// directory's leads to the secret it names. A link of another name to
/// the key itself is not followed: the command that makes it names the
/// key.
#[test]
fn a_link_is_followed_to_a_secret_only_when_it_goes_by_the_name_of_one() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap().join("home");
    let keys = home.join(".config/flot");
    let key = keys.join("signing.key");
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::write(&key, "0".repeat(64)).unwrap();
    std::fs::write(keys.join("host.secret"), "1".repeat(64)).unwrap();
    let backup = home.join("backup");
    std::fs::create_dir_all(&backup).unwrap();
    let guard = Guard {
        flows: Vec::new(),
        looked: std::collections::HashSet::new(),
        home: spellings(&home),
        exe: None,
        key: spellings(&key),
        gated: Vec::new(),
    };
    let link = |name: &str, to: &Path| {
        std::os::unix::fs::symlink(to, backup.join(name)).unwrap();
        guard
            .secret(&backup.join(name))
            .map(|found| (found.path, found.reason))
    };
    let said = |name: &str, reason: &str| Some((format!("~/backup/{name}"), reason.to_string()));
    assert_eq!(link("signing.key.old", &key), said("signing.key.old", KEY));
    assert_eq!(
        link(".signing.key.swp", &key),
        said(".signing.key.swp", KEY)
    );
    assert_eq!(
        link("host.secret", &keys.join("host.secret")),
        said("host.secret", HOST)
    );
    assert_eq!(link("flot", &keys), said("flot", DIR));
    assert_eq!(link("innocent", &key), None);
}
