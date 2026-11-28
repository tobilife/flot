//! The tokens of a command line, read character by character.

use super::super::paths::is_name;
use super::super::Origin;
use super::nested::{arithmetic, backquoted, braced, closing, substitutions};
use super::quoted::{double_quoted, escape, script_name};
use super::redirect::{heredoc_bodies, heredoc_delimiter, names_stream, written_to, Heredoc};
use super::{starts_command, Token, Word};

/// How far `((` looks for the `))` that makes it arithmetic.
const ARITHMETIC: usize = 1024;

/// The tokens of `command`, read where `origin` says: what it knows of
/// `$0` and `$BASH_SOURCE` is put in where the shell expands them, not in
/// single quotes.
pub(in crate::core::shell) fn tokens(command: &str, origin: &Origin) -> Vec<Token> {
    let chars: Vec<char> = command.chars().collect();
    let mut out = Vec::new();
    let mut word = Word::default();
    let mut quoted = false;
    let mut heredocs: Vec<Heredoc> = Vec::new();
    // In bash's `[[ .. ]]`, `<`, `>`, `&&`, `||` and parentheses belong to
    // the test: it redirects and separates nothing. It ends at `]]`, or,
    // to see at worst a redirection that is none, at the end of the line.
    let mut testing = false;
    let mut at = 0;
    let end_word =
        |word: &mut Word, quoted: &mut bool, testing: &mut bool, out: &mut Vec<Token>| {
            if !word.text.is_empty() || !word.printed.is_empty() || *quoted {
                let ended = std::mem::take(word);
                if !*quoted && ended.printed.is_empty() {
                    if *testing {
                        *testing = ended.text != "]]";
                    } else {
                        *testing = ended.text == "[[" && starts_command(out);
                    }
                }
                out.push(Token::Word(ended));
            }
            *quoted = false;
        };
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        let name = if c == '$' {
            script_name(&chars, at, origin)
        } else {
            None
        };
        match c {
            '\'' => {
                quoted = true;
                at += 1;
                while at < chars.len() && chars[at] != '\'' {
                    word.text.push(chars[at]);
                    at += 1;
                }
            }
            '$' if name.is_some() => {
                if let Some((value, end)) = name {
                    word.text.push_str(value);
                    at = end;
                }
            }
            '"' => {
                quoted = true;
                at = double_quoted(&chars, at, origin, &mut word, &mut out);
            }
            '$' if next == Some('\'') => {
                // `$'..'` quotes with C escapes.
                quoted = true;
                at += 2;
                while at < chars.len() && chars[at] != '\'' {
                    if chars[at] == '\\' && at + 1 < chars.len() {
                        at += escape(&chars[at + 1..], &mut word.text);
                    } else {
                        word.text.push(chars[at]);
                    }
                    at += 1;
                }
            }
            // `$".."` is a double-quoted string.
            '$' if next == Some('"') => {}
            // `${..}` is one expansion, whatever it holds: in `${x//>/<}`
            // nothing is redirected.
            '$' if next == Some('{') => match braced(&chars, at + 2) {
                Some(close) => {
                    word.expansion(&chars[at..=close], &mut out);
                    at = close;
                }
                None => word.text.push('$'),
            },
            '$' if next == Some('(') => {
                let close = if chars.get(at + 2) == Some(&'(') {
                    closing(&chars, at + 2, 1, ARITHMETIC)
                } else {
                    chars.len()
                };
                if close < chars.len() && arithmetic(&chars[at + 2..close]) {
                    // `$((..))` is arithmetic: a word, and no `<<` in it
                    // starts a here-document.
                    out.extend(
                        substitutions(&chars[at + 2..close], 0)
                            .into_iter()
                            .map(Token::Nested),
                    );
                    word.text.extend(&chars[at..=close]);
                    at = close;
                } else {
                    // What the command substituted prints is part of the
                    // word, which goes on after it.
                    let close = closing(&chars, at + 2, 1, usize::MAX);
                    out.push(Token::Nested(chars[at + 2..close].iter().collect()));
                    word.print(&chars[at + 2..close.min(chars.len())]);
                    at = close;
                }
            }
            '`' => {
                let close = backquoted(&chars, at + 1);
                out.push(Token::Nested(chars[at + 1..close].iter().collect()));
                word.print(&chars[at + 1..close]);
                at = close;
            }
            '\\' => {
                at += 1;
                if at < chars.len() && chars[at] != '\n' {
                    word.text.push(chars[at]);
                }
            }
            // A comment runs to the end of the line.
            '#' if word.text.is_empty() && word.printed.is_empty() && !quoted => {
                while at + 1 < chars.len() && chars[at + 1] != '\n' {
                    at += 1;
                }
            }
            // bash's extended patterns, `!(keep)` or `@(a|b).sh`, match
            // what `*` may: a name that is all of them may be any.
            '!' | '@' | '*' | '+' | '?' if next == Some('(') && !testing => {
                let close = closing(&chars, at + 2, 1, usize::MAX);
                if close < chars.len() {
                    word.text.push('*');
                    at = close;
                } else {
                    word.text.push(c);
                }
            }
            ' ' | '\t' => end_word(&mut word, &mut quoted, &mut testing, &mut out),
            '\n' => {
                end_word(&mut word, &mut quoted, &mut testing, &mut out);
                testing = false;
                out.push(Token::Break);
                // A here-document's body is its command's input, not
                // commands; unless its delimiter is quoted, what `$(..)`
                // substitutes in it runs.
                at = heredoc_bodies(&chars, at, &mut heredocs, &mut out);
            }
            '|' | '&' | ';' | '(' | ')' | '<' | '>' if testing => word.text.push(c),
            // `NAME=(a b)` sets an array: its words are no command.
            '(' if !quoted
                && word.printed.is_empty()
                && word
                    .text
                    .strip_suffix('=')
                    .is_some_and(|name| is_name(name.strip_suffix('+').unwrap_or(name))) =>
            {
                let close = closing(&chars, at + 1, 1, usize::MAX);
                out.extend(
                    substitutions(&chars[at + 1..close], 0)
                        .into_iter()
                        .map(Token::Nested),
                );
                word.text.extend(&chars[at..chars.len().min(close + 1)]);
                at = close;
            }
            '|' | '&' | ';' | '(' | ')' => {
                if c == '&' && next == Some('>') {
                    end_word(&mut word, &mut quoted, &mut testing, &mut out);
                    at += 1;
                    continue;
                }
                if c == '(' && next == Some('(') && word.text.is_empty() && !quoted {
                    let close = closing(&chars, at + 1, 1, ARITHMETIC);
                    if close < chars.len() && arithmetic(&chars[at + 1..close]) {
                        // `((..))` is arithmetic, not two subshells.
                        out.extend(
                            substitutions(&chars[at + 1..close], 0)
                                .into_iter()
                                .map(Token::Nested),
                        );
                        out.push(Token::Break);
                        at = close + 1;
                        continue;
                    }
                }
                end_word(&mut word, &mut quoted, &mut testing, &mut out);
                // `;;`, `;&` and `;;&` end a branch of a `case`.
                if c == ';' && matches!(next, Some(';' | '&')) {
                    at += 1;
                    if next == Some(';') && chars.get(at + 1) == Some(&'&') {
                        at += 1;
                    }
                    out.push(Token::CaseEnd);
                    at += 1;
                    continue;
                }
                let doubled = next == Some(c) && (c == '|' || c == '&');
                out.push(match (c, doubled) {
                    ('|', false) => Token::Pipe,
                    ('&', true) => Token::And,
                    ('(', _) => Token::Open,
                    (')', _) => Token::Close,
                    _ => Token::Break,
                });
                // `|&` pipes both streams.
                if doubled || (c == '|' && next == Some('&')) {
                    at += 1;
                }
            }
            '>' => {
                // `2>` and `&>` name a stream, not a word.
                if names_stream(&word, quoted) {
                    word = Word::default();
                } else {
                    end_word(&mut word, &mut quoted, &mut testing, &mut out);
                }
                at = written_to(&chars, at, &mut out);
            }
            '<' => {
                if names_stream(&word, quoted) {
                    word = Word::default();
                } else {
                    end_word(&mut word, &mut quoted, &mut testing, &mut out);
                }
                match next {
                    Some('<') if chars.get(at + 2) == Some(&'<') => {
                        at += 2;
                        out.push(Token::HereString);
                    }
                    Some('<') => {
                        at = heredoc_delimiter(&chars, at, &mut heredocs, &out);
                        continue;
                    }
                    Some('(') => {
                        at += 1;
                        out.push(Token::Feeds);
                    }
                    // `<>` opens the file to read and write.
                    Some('>') => {
                        at += 1;
                        out.push(Token::WriteTo);
                    }
                    // `<&3` duplicates a stream.
                    Some('&') => {
                        at += 1;
                        while chars
                            .get(at + 1)
                            .is_some_and(|c| c.is_ascii_digit() || *c == '-')
                        {
                            at += 1;
                        }
                    }
                    _ => out.push(Token::ReadFrom),
                }
            }
            _ => word.text.push(c),
        }
        at += 1;
    }
    end_word(&mut word, &mut quoted, &mut testing, &mut out);
    out
}
