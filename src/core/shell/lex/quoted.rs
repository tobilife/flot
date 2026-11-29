//! Quoted text: what double quotes and `$'..'` hold, and what `$0` and
//! `$BASH_SOURCE` stand for in code read from a script.

use super::super::Origin;
use super::nested::{arithmetic, backquoted, braced, closing, substituted};
use super::{Token, Word};

/// Adds to `word` what the C escape at the start of `chars`, past its
/// backslash, stands for in `$'..'`; how many characters it takes.
pub(super) fn escape(chars: &[char], word: &mut String) -> usize {
    let Some(&c) = chars.first() else {
        return 0;
    };
    let digits = |radix: u32, most: usize, from: usize| {
        chars[from..]
            .iter()
            .take(most)
            .take_while(|c| c.is_digit(radix))
            .count()
    };
    let code = |from: usize, count: usize, radix: u32| {
        let digits: String = chars[from..from + count].iter().collect();
        u32::from_str_radix(&digits, radix)
            .ok()
            .and_then(char::from_u32)
    };
    match c {
        'n' => word.push('\n'),
        't' => word.push('\t'),
        'r' => word.push('\r'),
        'a' => word.push('\u{7}'),
        'b' => word.push('\u{8}'),
        'e' | 'E' => word.push('\u{1b}'),
        'f' => word.push('\u{c}'),
        'v' => word.push('\u{b}'),
        '\\' | '\'' | '"' | '?' => word.push(c),
        'x' | 'u' | 'U' => {
            let most = match c {
                'x' => 2,
                'u' => 4,
                _ => 8,
            };
            let count = digits(16, most, 1);
            if count == 0 {
                word.push('\\');
                word.push(c);
                return 1;
            }
            word.extend(code(1, count, 16));
            return 1 + count;
        }
        '0'..='7' => {
            let count = digits(8, 3, 0);
            word.extend(code(0, count, 8));
            return count;
        }
        'c' if chars.len() > 1 => {
            word.extend(char::from_u32(chars[1] as u32 & 0x1f));
            return 2;
        }
        _ => {
            word.push('\\');
            word.push(c);
        }
    }
    1
}

/// What `$0`, `${0}`, `$BASH_SOURCE`, `${BASH_SOURCE}` or
/// `${BASH_SOURCE[0]}` at `at` in `chars` stands for in code read where
/// `origin` says, and where it ends; `None` for any other `$`, or one
/// `origin` does not know.
pub(super) fn script_name<'a>(
    chars: &[char],
    at: usize,
    origin: &'a Origin,
) -> Option<(&'a str, usize)> {
    if chars.get(at) != Some(&'$') {
        return None;
    }
    let rest = &chars[at + 1..chars.len().min(at + 18)];
    let forms: [(&str, &Option<String>); 5] = [
        ("{0}", &origin.zero),
        ("{BASH_SOURCE}", &origin.source),
        ("{BASH_SOURCE[0]}", &origin.source),
        ("0", &origin.zero),
        ("BASH_SOURCE", &origin.source),
    ];
    for (form, value) in forms {
        let length = form.len();
        let matches = rest.len() >= length && rest[..length].iter().copied().eq(form.chars());
        let longer = rest
            .get(length)
            .is_some_and(|c| form == "BASH_SOURCE" && (c.is_ascii_alphanumeric() || *c == '_'));
        if matches && !longer {
            return value.as_deref().map(|value| (value, at + length));
        }
    }
    None
}

/// Reads the double quotes opened at `at` into `word`; the cursor ends on the closing `"`.
pub(super) fn double_quoted(
    chars: &[char],
    mut at: usize,
    origin: &Origin,
    word: &mut Word,
    out: &mut Vec<Token>,
) -> usize {
    at += 1;
    while at < chars.len() && chars[at] != '"' {
        if let Some((value, end)) = script_name(chars, at, origin) {
            word.text.push_str(value);
            at = end + 1;
            continue;
        }
        match chars[at] {
            // In double quotes a backslash quotes only `$`, a
            // backquote, `"`, a backslash and a newline;
            // before anything else it is itself, as in a
            // Windows path `"C:\Users\me"`.
            '\\' if matches!(chars.get(at + 1), Some('$' | '`' | '"' | '\\')) => {
                at += 1;
                word.text.push(chars[at]);
            }
            '\\' if chars.get(at + 1) == Some(&'\n') => at += 1,
            // A command substituted in double quotes still runs.
            '$' if chars.get(at + 1) == Some(&'(') => {
                let close = closing(chars, at + 2, 1, usize::MAX);
                let inner = &chars[at + 2..close];
                out.extend(substituted(inner, 0).into_iter().map(Token::Nested));
                if arithmetic(inner) {
                    word.text.extend(&chars[at..chars.len().min(close + 1)]);
                } else {
                    word.print(inner);
                }
                at = close;
            }
            '$' if chars.get(at + 1) == Some(&'{') => match braced(chars, at + 2) {
                Some(close) => {
                    word.expansion(&chars[at..=close], out);
                    at = close;
                }
                None => word.text.push('$'),
            },
            '`' => {
                let close = backquoted(chars, at + 1);
                out.push(Token::Nested(chars[at + 1..close].iter().collect()));
                word.print(&chars[at + 1..close]);
                at = close;
            }
            other => word.text.push(other),
        }
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests;
