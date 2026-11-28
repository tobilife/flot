//! What a line writes and names as a whole: past `DEPTH` every word of
//! it, and once it is read, the download it pipes into an interpreter
//! and each path once.

use std::collections::HashSet;

use crate::core::reading::{overflowed, Reading, DEPTH};

use super::super::lex::Token;
use super::super::substitution::resolved;
use super::super::tables::{runs_code, FETCHERS};
use super::super::vars::Variables;
use super::super::Origin;

/// What a line read past `DEPTH` writes: every word of every simple command in `tokens`.
pub(super) fn past_depth(tokens: Vec<Token>, vars: &Variables, origin: &Origin) -> Reading {
    // The words of each simple command, split at every operator.
    let mut simple: Vec<Vec<String>> = vec![Vec::new()];
    for token in tokens {
        match token {
            Token::Word(word) => simple
                .last_mut()
                .expect("one at least")
                .push(resolved(word, DEPTH, vars, origin)),
            _ => simple.push(Vec::new()),
        }
    }
    let mut reading = Reading {
        writes: simple.concat(),
        ..Reading::default()
    };
    overflowed(&mut reading, &simple);
    reading
}

/// Names the download the line pipes into an interpreter, and keeps each path in `reading` once.
pub(super) fn finish(
    reading: &mut Reading,
    commands: &[(Option<String>, Option<Token>)],
    nested_remote: Option<String>,
) {
    let remote = commands.windows(2).find_map(|pair| {
        let [(Some(first), end), (Some(second), _)] = pair else {
            return None;
        };
        match end {
            Some(Token::Pipe) if FETCHERS.contains(&first.as_str()) && runs_code(second) => {
                Some(format!("{first} | {second}"))
            }
            Some(Token::Feeds) if runs_code(first) && FETCHERS.contains(&second.as_str()) => {
                Some(format!("{first} <({second})"))
            }
            _ => None,
        }
    });
    reading.remote_code = remote.or(nested_remote);
    let mut seen = HashSet::new();
    reading.writes.retain(|path| {
        !path.is_empty() && path != "/dev/null" && path != "-" && seen.insert(path.clone())
    });
    let mut seen = HashSet::new();
    reading
        .named
        .retain(|path| !path.is_empty() && seen.insert(path.clone()));
}
