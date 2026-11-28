//! Redirections: the stream a word before `<` or `>` names, what a `>`
//! writes, and here-documents, their delimiters and their bodies.

use super::super::paths::is_name;
use super::nested::substitutions;
use super::{Token, Word};

/// A here-document whose body starts at the next newline.
pub(super) struct Heredoc {
    delimiter: String,
    strip_tabs: bool,
    /// A quoted delimiter keeps the body literal: no `$(..)` runs in it.
    literal: bool,
    /// Where in the tokens its command reads it.
    position: usize,
}

/// Whether `word`, written just before `<` or `>`, names the stream the
/// redirection takes: a number, as `2>`, or bash's `{NAME}`, as
/// `exec {fd}> log`, which opens a new one.
pub(super) fn names_stream(word: &Word, quoted: bool) -> bool {
    !quoted
        && word.printed.is_empty()
        && (word.text.chars().all(|c| c.is_ascii_digit())
            || word
                .text
                .strip_prefix('{')
                .and_then(|name| name.strip_suffix('}'))
                .is_some_and(is_name))
}

/// Reads the bodies of `heredocs` that follow `at` into `out`; the cursor ends where the last ends.
pub(super) fn heredoc_bodies(
    chars: &[char],
    mut at: usize,
    heredocs: &mut Vec<Heredoc>,
    out: &mut Vec<Token>,
) -> usize {
    let mut bodies = Vec::new();
    let mut nested = Vec::new();
    for heredoc in std::mem::take(heredocs) {
        let mut lines: Vec<String> = Vec::new();
        loop {
            let start = at + 1;
            if start >= chars.len() {
                at = chars.len();
                break;
            }
            let stop = chars[start..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(chars.len(), |offset| start + offset);
            let line: String = chars[start..stop].iter().collect();
            at = stop;
            let line = if heredoc.strip_tabs {
                line.trim_start_matches('\t')
            } else {
                &line
            };
            if line.trim_end_matches('\r') == heredoc.delimiter {
                break;
            }
            lines.push(line.to_string());
        }
        let body = lines.join("\n");
        if !heredoc.literal {
            nested.extend(substitutions(&body.chars().collect::<Vec<_>>(), 0));
        }
        bodies.push((heredoc.position, body));
    }
    for (position, body) in bodies.into_iter().rev() {
        out.insert(position, Token::Input(body));
    }
    out.extend(nested.into_iter().map(Token::Nested));
    at
}

/// Reads the `>` at `at` into `out`, unless it duplicates a stream; the cursor ends on its end.
pub(super) fn written_to(chars: &[char], mut at: usize, out: &mut Vec<Token>) -> usize {
    if matches!(chars.get(at + 1), Some('>') | Some('|')) {
        at += 1;
    }
    if chars.get(at + 1) == Some(&'&') {
        // `>&2` and `>&-` duplicate or close a stream; `>& file`
        // writes the file.
        let mut start = at + 2;
        while matches!(chars.get(start), Some(' ' | '\t')) {
            start += 1;
        }
        let mut end = start;
        while chars
            .get(end)
            .is_some_and(|c| c.is_ascii_digit() || *c == '-')
        {
            end += 1;
        }
        let stream = end > start && chars.get(end).is_none_or(|c| " \t\n;|&<>()".contains(*c));
        if stream {
            at = end - 1;
        } else {
            at += 1;
            out.push(Token::WriteTo);
        }
    } else {
        out.push(Token::WriteTo);
    }
    at
}

/// Reads the `<<` at `at` and its delimiter into `heredocs`; the cursor ends past the delimiter.
pub(super) fn heredoc_delimiter(
    chars: &[char],
    mut at: usize,
    heredocs: &mut Vec<Heredoc>,
    out: &[Token],
) -> usize {
    at += 2;
    let strip_tabs = chars.get(at) == Some(&'-');
    if strip_tabs {
        at += 1;
    }
    while matches!(chars.get(at), Some(' ' | '\t')) {
        at += 1;
    }
    // The delimiter is a word; quoting any of it keeps
    // the body literal.
    let mut delimiter = String::new();
    let mut literal = false;
    while at < chars.len() && !" \t\n;|&<>()".contains(chars[at]) {
        match chars[at] {
            quote @ ('\'' | '"') => {
                literal = true;
                at += 1;
                while at < chars.len() && chars[at] != quote {
                    delimiter.push(chars[at]);
                    at += 1;
                }
            }
            '\\' => {
                literal = true;
                at += 1;
                delimiter.extend(chars.get(at));
            }
            other => delimiter.push(other),
        }
        at += 1;
    }
    heredocs.push(Heredoc {
        delimiter,
        strip_tabs,
        literal,
        position: out.len(),
    });
    at
}
