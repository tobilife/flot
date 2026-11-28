//! What the words a command is given may name: the directory code runs
//! in, the guarded places a word built when the command runs may spell,
//! and the secret a word names.

use std::path::{Path, PathBuf};

use crate::core::shell;

use super::super::expand::{alternatives, anchored, expand, variables, wildcard_match};
use super::super::rules::Guard;
use super::super::Guarded;
use super::Shell;

/// The directory `dir`, as the reader locates where code runs, names from
/// `base`; `base` for an empty one.
pub(super) fn located_dir(base: &Path, dir: &str, language: Shell) -> PathBuf {
    if dir.is_empty() {
        return base.to_path_buf();
    }
    expand(base, dir, language)
        .into_iter()
        .next()
        .unwrap_or_else(|| base.to_path_buf())
}

/// The wildcard patterns a written `word` that holds what a command prints
/// when it runs may match, that part as `*`, from `dir`: a word that
/// starts with it may be any path. What another program prints is a value
/// flot cannot know, as a variable it does not know is: a word that is
/// nothing else, or that with only separators and wildcards, names
/// nothing; one with a part around it is matched by that part, as
/// `$(..)/check.sh`. What a program that makes text prints is such a part:
/// it may spell any name.
pub(super) fn built_patterns(dir: &Path, word: &str, language: Shell) -> Vec<String> {
    alternatives(word, language)
        .into_iter()
        .filter(|word| spells_a_part(word))
        .map(|word| {
            let (literal, pattern) = variables(&word, dir, language);
            let pattern = pattern.replace([shell::BUILT, shell::SPELLED], "*");
            if literal.starts_with([shell::BUILT, shell::SPELLED])
                || Path::new(&literal).is_absolute()
            {
                pattern
            } else {
                anchored(dir, &pattern)
            }
        })
        .collect()
}

/// Whether `word`, past what programs that do not make text print in it,
/// spells a part of a name: anything but separators, `.`, `..` and
/// wildcards.
fn spells_a_part(word: &str) -> bool {
    word.split(['/', '\\', shell::BUILT]).any(|part| {
        !matches!(part, "" | "." | "..") && !part.chars().all(|c| matches!(c, '*' | '?'))
    })
}

/// The secret a `word` a command is given in `dir` may name: the path it
/// names, or, with a wildcard, any secret it matches.
pub(super) fn secret_named(
    guard: &Guard,
    dir: &Path,
    word: &str,
    language: Shell,
) -> Option<Guarded> {
    for word in alternatives(word, language) {
        let (literal, pattern) = variables(&word, dir, language);
        if literal.contains(['*', '?', '[']) {
            let pattern = if Path::new(&literal).is_absolute() {
                pattern
            } else {
                anchored(dir, &pattern)
            };
            let Ok(pattern) = glob::Pattern::new(&pattern) else {
                continue;
            };
            let found = guard
                .secrets()
                .into_iter()
                .filter(|secret| pattern.matches_path_with(secret, wildcard_match()))
                .find_map(|secret| guard.secret(&secret));
            if found.is_some() {
                return found;
            }
        } else if let Some(found) = guard.secret(&dir.join(literal)) {
            return Some(found);
        }
    }
    None
}
