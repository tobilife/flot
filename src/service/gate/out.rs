//! Where the gate's files are: outside the work tree it judges, and, when no
//! directory is named for what it writes, a new one under the user's state
//! directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::core::digest;

/// `path` resolved through each link of the part of it that is there.
fn resolved(path: &Path) -> Result<PathBuf> {
    let absolute =
        std::path::absolute(path).with_context(|| format!("cannot resolve {}", path.display()))?;
    let mut there = absolute.as_path();
    let mut rest = Vec::new();
    while !there.exists() {
        let (Some(parent), Some(name)) = (there.parent(), there.file_name()) else {
            break;
        };
        rest.push(name.to_owned());
        there = parent;
    }
    let mut resolved = std::fs::canonicalize(there).unwrap_or_else(|_| there.to_path_buf());
    resolved.extend(rest.iter().rev());
    Ok(resolved)
}

/// Refused when `path` is inside `root`, where the work it judges could
/// change it.
pub(super) fn outside(root: &Path, path: &Path, what: &str) -> Result<()> {
    if resolved(path)?.starts_with(resolved(root)?) {
        bail!(
            "{what} {} is inside the work tree; the gate keeps it outside, where the work it judges cannot change it",
            path.display()
        );
    }
    Ok(())
}

/// The user's directory for `kind` of files, as the variables `env` reads
/// name it: `$<xdg>`, else `$HOME/<home>`; `%LOCALAPPDATA%` on `windows`.
fn user(
    env: &impl Fn(&str) -> Option<OsString>,
    windows: bool,
    xdg: &str,
    home: &[&str],
) -> Result<PathBuf> {
    let set = |name: &str| {
        env(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let unset = |name: &str| anyhow!("{name} is not set");
    if windows {
        return set("LOCALAPPDATA").ok_or_else(|| unset("LOCALAPPDATA"));
    }
    if let Some(dir) = set(xdg).filter(|path| path.is_absolute()) {
        return Ok(dir);
    }
    let mut dir = set("HOME").ok_or_else(|| unset("HOME"))?;
    dir.extend(home);
    Ok(dir)
}

/// The first 12 of the digest of the work tree's top, `top`.
fn repository(top: &Path) -> String {
    let digest = digest::bytes(top.as_os_str().as_encoded_bytes());
    digest.trim_start_matches("sha256:")[..12].to_string()
}

/// A new directory for the gate on commit `head` of the work tree at `top`
/// at `now_ms`, under the state directory the variables `env` read name:
/// `$XDG_STATE_HOME`, else `$HOME/.local/state`; `%LOCALAPPDATA%` on
/// `windows`. It is `flot/gate/<top's digest, 12>/<head, 12>-<now_ms>`.
pub(super) fn dir(
    env: impl Fn(&str) -> Option<OsString>,
    windows: bool,
    top: &Path,
    head: &str,
    now_ms: u128,
) -> Result<PathBuf> {
    let state = user(&env, windows, "XDG_STATE_HOME", &[".local", "state"]).map_err(|error| {
        anyhow!("{error}, so the gate has no directory to write to; name one with --out")
    })?;
    Ok(state
        .join("flot")
        .join("gate")
        .join(repository(top))
        .join(format!("{}-{now_ms}", &head[..head.len().min(12)])))
}

/// The gate's cache for the work tree at `top`, kept between runs, under
/// the cache directory the variables `env` read name: `$XDG_CACHE_HOME`,
/// else `$HOME/.cache`, `flot/gate/<top's digest, 12>`; on `windows`,
/// `%LOCALAPPDATA%\flot\cache\gate\<top's digest, 12>`.
pub(super) fn cache(
    env: impl Fn(&str) -> Option<OsString>,
    windows: bool,
    top: &Path,
) -> Result<PathBuf> {
    let mut dir = user(&env, windows, "XDG_CACHE_HOME", &[".cache"])?.join("flot");
    if windows {
        dir.push("cache");
    }
    Ok(dir.join("gate").join(repository(top)))
}
