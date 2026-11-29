//! Where a parenthesis, a backquote or a `${` opened in text closes, and
//! the commands substituted in it.

use crate::core::reading::DEPTH;

/// Where the parenthesis closes that leaves none of `depth` open, from
/// `at` on, past quotes and escapes and at most `limit` characters ahead;
/// the end of `chars` when none does.
pub(super) fn closing(chars: &[char], mut at: usize, mut depth: usize, limit: usize) -> usize {
    let stop = chars.len().min(at.saturating_add(limit));
    while at < stop {
        match chars[at] {
            '\\' => at += 1,
            quote @ ('\'' | '"') => {
                at += 1;
                while at < stop && chars[at] != quote {
                    if quote == '"' && chars[at] == '\\' {
                        at += 1;
                    }
                    at += 1;
                }
            }
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
        at += 1;
    }
    chars.len()
}

/// Where the backquote is that closes one opened before `at`.
pub(super) fn backquoted(chars: &[char], mut at: usize) -> usize {
    while at < chars.len() && chars[at] != '`' {
        if chars[at] == '\\' {
            at += 1;
        }
        at += 1;
    }
    at.min(chars.len())
}

/// Whether `$(inner)` or `(inner)` is arithmetic, `$((..))` or `((..))`.
pub(super) fn arithmetic(inner: &[char]) -> bool {
    inner.first() == Some(&'(') && inner.last() == Some(&')')
}

/// The commands substituted in `text` by `$(..)` or backquotes, where
/// quotes are only text: a here-document body or arithmetic. Past `DEPTH`
/// nested arithmetic, `text` itself is taken for one.
pub(super) fn substitutions(text: &[char], level: usize) -> Vec<String> {
    if level > DEPTH {
        return vec![text.iter().collect()];
    }
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            '\\' => at += 1,
            '$' if text.get(at + 1) == Some(&'(') => {
                let close = closing(text, at + 2, 1, usize::MAX);
                found.extend(substituted(&text[at + 2..close], level + 1));
                at = close;
            }
            '`' => {
                let close = backquoted(text, at + 1);
                found.push(text[at + 1..close].iter().collect());
                at = close;
            }
            _ => {}
        }
        at += 1;
    }
    found
}

/// The commands `$(inner)` runs: itself, or those substituted in it when
/// it is arithmetic.
pub(super) fn substituted(inner: &[char], level: usize) -> Vec<String> {
    if arithmetic(inner) {
        substitutions(inner, level)
    } else {
        vec![inner.iter().collect()]
    }
}

/// Where the `}` is that closes a `${` opened before `at`, past quotes,
/// escapes and commands substituted in it: a `{` alone opens nothing, as
/// in bash. `None` when none does.
pub(super) fn braced(chars: &[char], mut at: usize) -> Option<usize> {
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 1,
            // In bash a quote quotes in it, in double quotes too.
            quote @ ('\'' | '"') => {
                at += 1;
                while at < chars.len() && chars[at] != quote {
                    if quote == '"' && chars[at] == '\\' {
                        at += 1;
                    }
                    at += 1;
                }
            }
            '$' if chars.get(at + 1) == Some(&'(') => at = closing(chars, at + 2, 1, usize::MAX),
            '$' if chars.get(at + 1) == Some(&'{') => at = braced(chars, at + 2)?,
            '`' => at = backquoted(chars, at + 1),
            '}' => return Some(at),
            _ => {}
        }
        at += 1;
    }
    None
}

#[cfg(test)]
mod tests;
