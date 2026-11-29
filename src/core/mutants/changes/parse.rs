//! Reading a unified diff into its files' hunks.

use anyhow::{bail, Context, Result};

/// One file's part of a diff: its header, and its hunks.
pub(super) struct Patch<'a> {
    pub(super) header: Vec<&'a str>,
    pub(super) hunks: Vec<Hunk<'a>>,
}

impl Patch<'_> {
    /// The file's path, as its new side names it or, deleted, its old; of
    /// one with no lines, as a binary or empty file, as its `diff --git`
    /// line does, both sides the same where renames are not followed.
    pub(super) fn path(&self) -> Option<&str> {
        let side = |marker: &str, prefix: &str| {
            self.header.iter().find_map(|line| {
                let name = line.strip_prefix(marker)?.trim_end_matches(['\n', '\r']);
                name.strip_prefix(prefix)
            })
        };
        side("+++ ", "b/")
            .or_else(|| side("--- ", "a/"))
            .or_else(|| {
                let sides = self.header.first()?.strip_prefix("diff --git a/")?;
                let sides = sides.trim_end_matches(['\n', '\r']);
                let half = sides.len().checked_sub(3)? / 2;
                let (old, new) = (sides.get(..half)?, sides.get(half..)?);
                (new.strip_prefix(" b/")? == old).then_some(old)
            })
    }
}

pub(super) struct Hunk<'a> {
    pub(super) header: &'a str,
    pub(super) old_start: usize,
    pub(super) old_len: usize,
    pub(super) new_start: usize,
    /// What follows the second `@@`, its line end included.
    pub(super) section: &'a str,
    pub(super) lines: Vec<&'a str>,
    /// Whether each line is left out: an added one kept as context, a
    /// deleted one dropped.
    pub(super) left: Vec<bool>,
}

/// The files of `diff` and their hunks, no line left out yet.
pub(super) fn parse(diff: &str) -> Result<Vec<Patch<'_>>> {
    let mut patches: Vec<Patch> = Vec::new();
    let mut lines = diff.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("diff ") {
            patches.push(Patch {
                header: vec![line],
                hunks: Vec::new(),
            });
            continue;
        }
        let Some(patch) = patches.last_mut() else {
            bail!("a diff starts with `diff `, not {line:?}");
        };
        if !line.starts_with("@@ ") {
            patch.header.push(line);
            continue;
        }
        let (old_start, old_len, new_start, new_len, section) =
            hunk_header(line).with_context(|| format!("cannot read the hunk header {line:?}"))?;
        let mut hunk = Hunk {
            header: line,
            old_start,
            old_len,
            new_start,
            section,
            lines: Vec::new(),
            left: Vec::new(),
        };
        let (mut old, mut new) = (old_len, new_len);
        while old + new > 0 || lines.peek().is_some_and(|next| next.starts_with('\\')) {
            let Some(next) = lines.next() else {
                bail!("the hunk {line:?} ends early");
            };
            match next.as_bytes().first() {
                Some(b' ') if old > 0 && new > 0 => (old, new) = (old - 1, new - 1),
                Some(b'-') if old > 0 => old -= 1,
                Some(b'+') if new > 0 => new -= 1,
                Some(b'\\') => {}
                _ => bail!("the hunk {line:?} does not hold {next:?}"),
            }
            hunk.lines.push(next);
            hunk.left.push(false);
        }
        patch.hunks.push(hunk);
    }
    Ok(patches)
}

/// `@@ -a,b +c,d @@ section`, a count of one left out as git leaves it.
fn hunk_header(line: &str) -> Option<(usize, usize, usize, usize, &str)> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, section) = rest.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let range = |text: &str| -> Option<(usize, usize)> {
        match text.split_once(',') {
            Some((start, len)) => Some((start.parse().ok()?, len.parse().ok()?)),
            None => Some((text.parse().ok()?, 1)),
        }
    };
    let (old_start, old_len) = range(old)?;
    let (new_start, new_len) = range(new)?;
    Some((old_start, old_len, new_start, new_len, section))
}
