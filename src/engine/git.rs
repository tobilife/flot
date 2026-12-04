//! Running `git` for the features that build on a repository: sharing runs
//! through a remote, and checking proofs against a committed revision. flot
//! has no network code of its own; a remote is reached by git, with the URL,
//! credentials and transport git already uses for it.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

use crate::core::fault;

mod commits;

/// `git diff` as flot reads it: by one algorithm in one form whatever git
/// is configured to show, a rename as a deletion and an addition, paths
/// relative to the root.
const DIFF: [&str; 9] = [
    "diff",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--histogram",
    "--relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

pub struct Git<'a> {
    root: &'a Path,
}

impl<'a> Git<'a> {
    pub fn open(root: &'a Path) -> Result<Self> {
        let git = Git { root };
        match git.run(&["rev-parse", "--git-dir"], None) {
            Ok(_) => Ok(git),
            // git did not run, which says nothing of the directory.
            Err(error) if error.is::<fault::Fault>() => Err(error),
            Err(error) => Err(fault::environment(format!(
                "{} is not in a git repository: {error:#}",
                root.display()
            ))),
        }
    }

    /// Run git here and return its trimmed stdout, or its stderr as the error.
    pub fn run(&self, args: &[&str], input: Option<&[u8]>) -> Result<String> {
        let bytes = self.output(args, input, false)?;
        Ok(String::from_utf8_lossy(&bytes).trim().to_string())
    }

    /// A git command that may reach a remote. It must never wait for a
    /// password nobody can type: ask git to fail instead.
    pub fn network(&self, args: &[&str]) -> Result<String> {
        let bytes = self.output(args, None, true)?;
        Ok(String::from_utf8_lossy(&bytes).trim().to_string())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command.arg("-C").arg(self.root).args(args);
        command
    }

    pub fn output(&self, args: &[&str], input: Option<&[u8]>, network: bool) -> Result<Vec<u8>> {
        self.finish(self.command(args), args, input, network)
    }

    fn finish(
        &self,
        mut command: Command,
        args: &[&str],
        input: Option<&[u8]>,
        network: bool,
    ) -> Result<Vec<u8>> {
        command
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if network {
            command.env("GIT_TERMINAL_PROMPT", "0");
        }
        let mut child = command.spawn().map_err(unstarted)?;
        if let Some(input) = input {
            child
                .stdin
                .take()
                .expect("stdin is piped")
                .write_all(input)
                .context("cannot write to git")?;
        }
        let output = child.wait_with_output().context("cannot run git")?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let error = format!("`git {}` failed: {said}", args.join(" "));
            return Err(if network {
                fault::environment(error)
            } else {
                anyhow::anyhow!(error)
            });
        }
        Ok(output.stdout)
    }

    /// `git commit-tree` as whoever git says commits here; a host with no
    /// git identity, such as a CI runner, commits as `flot`.
    pub fn commit_tree(&self, args: &[&str]) -> Result<String> {
        let mut command = self.command(args);
        if self.run(&["var", "GIT_COMMITTER_IDENT"], None).is_err() {
            for (key, value) in [
                ("GIT_AUTHOR_NAME", "flot"),
                ("GIT_AUTHOR_EMAIL", "flot@localhost"),
                ("GIT_COMMITTER_NAME", "flot"),
                ("GIT_COMMITTER_EMAIL", "flot@localhost"),
            ] {
                command.env(key, value);
            }
        }
        let bytes = self.finish(command, args, None, false)?;
        Ok(String::from_utf8_lossy(&bytes).trim().to_string())
    }

    /// Every file under a commit: path to blob id.
    pub fn tree(&self, commit: &str) -> Result<BTreeMap<String, String>> {
        let listed = self.output(&["ls-tree", "-r", "-z", commit], None, false)?;
        let mut files = BTreeMap::new();
        for entry in listed
            .split(|&byte| byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let entry = String::from_utf8_lossy(entry);
            let Some((meta, path)) = entry.split_once('\t') else {
                bail!("unexpected `git ls-tree` line: {entry}");
            };
            let mut meta = meta.split(' ');
            if let (Some(_mode), Some("blob"), Some(id)) = (meta.next(), meta.next(), meta.next()) {
                files.insert(path.to_string(), id.to_string());
            }
        }
        Ok(files)
    }

    /// A tree of nested directories holding `files`.
    pub fn make_tree(&self, files: &BTreeMap<String, String>) -> Result<String> {
        let mut here: BTreeMap<String, String> = BTreeMap::new();
        let mut below: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for (path, blob) in files {
            match path.split_once('/') {
                Some((dir, rest)) => {
                    below
                        .entry(dir.to_string())
                        .or_default()
                        .insert(rest.to_string(), blob.clone());
                }
                None => {
                    here.insert(path.clone(), format!("100644 blob {blob}"));
                }
            }
        }
        for (dir, files) in below {
            let tree = self.make_tree(&files)?;
            here.insert(dir, format!("040000 tree {tree}"));
        }
        let mut listing = Vec::new();
        for (name, entry) in here {
            listing.extend_from_slice(format!("{entry}\t{name}").as_bytes());
            listing.push(0);
        }
        self.run(&["mktree", "-z"], Some(&listing))
    }

    /// One blob's bytes, refused when larger than `limit`.
    pub fn blob(&self, id: &str, limit: u64) -> Result<Vec<u8>> {
        let size: u64 = self
            .run(&["cat-file", "-s", id], None)?
            .parse()
            .context("git reported a size that is not a number")?;
        if size > limit {
            bail!("the object is {size} bytes; flot reads up to {limit} bytes");
        }
        self.output(&["cat-file", "blob", id], None, false)
    }

    /// What the working tree changed since `commit` in the files git tracks
    /// and in those it does not track nor ignore, as a diff of paths
    /// relative to the root: a rename as a deletion and an addition, and by
    /// one algorithm in one form whatever git is configured to show. An
    /// untracked file is in it as added; git sees it so in a copy of the
    /// index at `index`, a path of the caller's own, the index itself left
    /// as it is.
    pub fn diff_since(&self, commit: &str, index: &Path) -> Result<String> {
        let index = std::path::absolute(index)
            .with_context(|| format!("cannot resolve {}", index.display()))?;
        self.index_with_untracked(&index)?;
        let mut args = DIFF.to_vec();
        args.extend([commit, "--"]);
        let bytes = self.indexed(&index, &args, None)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Writes to `copy` the index, and marks in it each file git does not
    /// track nor ignore here as one to add, its content not yet.
    fn index_with_untracked(&self, copy: &Path) -> Result<()> {
        let real = self
            .root
            .join(self.run(&["rev-parse", "--git-path", "index"], None)?);
        // A repository with no index yet tracks nothing, and neither does
        // the copy with no file there.
        if real.exists() {
            std::fs::copy(&real, copy).context("cannot copy the git index")?;
            // git reads a file changed in the second its index was written
            // as maybe changed only while the index keeps that time.
            let written = std::fs::metadata(&real)?.modified()?;
            std::fs::File::options()
                .write(true)
                .open(copy)
                .and_then(|file| file.set_modified(written))
                .context("cannot keep the time of the git index")?;
        }
        let listed = self.indexed(
            copy,
            &["ls-files", "-z", "--others", "--exclude-standard"],
            None,
        )?;
        // A directory listed is a repository of its own, no file of this one.
        let paths: Vec<&[u8]> = listed
            .split(|&byte| byte == 0)
            .filter(|path| !path.is_empty() && !path.ends_with(b"/"))
            .collect();
        if paths.is_empty() {
            return Ok(());
        }
        // Outside a sparse checkout's cone, git would refuse to add.
        let args = [
            "-c",
            "core.sparseCheckout=false",
            "add",
            "--intent-to-add",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ];
        self.indexed(copy, &args, Some(&paths.join(&0)))?;
        Ok(())
    }

    /// [`Git::output`] with `index` for the index, and pathspecs read as
    /// paths.
    fn indexed(&self, index: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
        let mut command = self.command(args);
        command
            .env("GIT_INDEX_FILE", index)
            .env("GIT_LITERAL_PATHSPECS", "1");
        self.finish(command, args, input, false)
    }
}

/// Why git did not start: most often, it is not installed.
fn unstarted(error: std::io::Error) -> anyhow::Error {
    fault::environment(match error.kind() {
        std::io::ErrorKind::NotFound => {
            "git was not found on PATH; install git, or put it on PATH".to_string()
        }
        _ => format!("cannot run git: {error}"),
    })
}

#[cfg(test)]
mod tests;
