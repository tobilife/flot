//! Rust source as tokens, past comments, strings and characters: where a
//! function's body is, and what the `cfg`s of a file read.

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `(`, `[` or `{`, and the index of the token that closes it.
    Open(char, usize),
    /// `)`, `]` or `}`.
    Close,
    /// An identifier, a keyword or a number, or a piece of one.
    Word,
    /// A character of punctuation.
    Punct(char),
    /// A string or a character.
    Literal,
}

/// A token: its kind, the bytes of the text it is, and the index of the
/// innermost bracket open where it starts, none outside all; for a closing
/// bracket, the one it closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) within: Option<usize>,
}

/// The tokens of `text`, each bracket that opens with the one that closes
/// it; `None` when a comment or a string is not closed, or the brackets do
/// not pair.
pub(super) fn tokens(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|&(_, c)| c);
    let byte = |i: usize| chars.get(i).map_or(text.len(), |&(at, _)| at);
    let mut tokens: Vec<Token> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        let start = i;
        let within = open.last().copied();
        let kind = match c {
            '/' if at(i + 1) == Some('/') => {
                while at(i).is_some_and(|c| c != '\n') {
                    i += 1;
                }
                continue;
            }
            '/' if at(i + 1) == Some('*') => {
                let mut depth = 0;
                loop {
                    match (at(i)?, at(i + 1)) {
                        ('/', Some('*')) => (depth, i) = (depth + 1, i + 2),
                        ('*', Some('/')) => {
                            (depth, i) = (depth - 1, i + 2);
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => i += 1,
                    }
                }
                continue;
            }
            '"' => {
                i = quoted(&chars, i + 1, '"')?;
                Kind::Literal
            }
            '\'' if at(i + 1) == Some('\\') => {
                i = quoted(&chars, i + 1, '\'')?;
                Kind::Literal
            }
            '\'' if at(i + 2) == Some('\'') => {
                i += 2;
                Kind::Literal
            }
            c if c == '_' || c.is_alphanumeric() => {
                while at(i + 1).is_some_and(|c| c == '_' || c.is_alphanumeric()) {
                    i += 1;
                }
                let word: String = chars[start..=i].iter().map(|&(_, c)| c).collect();
                let mut hashes = 0;
                while at(i + 1 + hashes) == Some('#') {
                    hashes += 1;
                }
                if matches!(word.as_str(), "r" | "br" | "cr") && at(i + 1 + hashes) == Some('"') {
                    i = raw(&chars, i + 2 + hashes, hashes)?;
                    Kind::Literal
                } else {
                    Kind::Word
                }
            }
            '(' | '[' | '{' => {
                open.push(tokens.len());
                Kind::Open(c, 0)
            }
            ')' | ']' | '}' => {
                let opened = open.pop()?;
                let Kind::Open(kind, _) = tokens[opened].kind else {
                    return None;
                };
                if !matches!((kind, c), ('(', ')') | ('[', ']') | ('{', '}')) {
                    return None;
                }
                tokens[opened].kind = Kind::Open(kind, tokens.len());
                Kind::Close
            }
            c if c.is_whitespace() => {
                i += 1;
                continue;
            }
            c => Kind::Punct(c),
        };
        tokens.push(Token {
            kind,
            start: byte(start),
            end: byte(i + 1),
            within,
        });
        i += 1;
    }
    open.is_empty().then_some(tokens)
}

/// The bytes of `text` at which the brace that closes it, its last
/// character, and the brace that opens it are; `None` when it does not end
/// with a closing brace or its tokens do not pair.
pub(super) fn body(text: &str) -> Option<(usize, usize)> {
    let tokens = tokens(text)?;
    let close = tokens.last().filter(|close| close.end == text.len())?;
    let open = tokens
        .iter()
        .find(|token| token.kind == Kind::Open('{', tokens.len() - 1))?;
    Some((open.start, close.start))
}

/// The index of the `end` that closes what starts at `i`, past escapes.
fn quoted(chars: &[(usize, char)], mut i: usize, end: char) -> Option<usize> {
    loop {
        match chars.get(i)?.1 {
            '\\' => i += 2,
            c if c == end => return Some(i),
            _ => i += 1,
        }
    }
}

/// The index of the last `#` that closes a raw string starting at `i`.
fn raw(chars: &[(usize, char)], mut i: usize, hashes: usize) -> Option<usize> {
    loop {
        if chars.get(i)?.1 == '"'
            && (1..=hashes).all(|n| chars.get(i + n).is_some_and(|&(_, c)| c == '#'))
        {
            return Some(i + hashes);
        }
        i += 1;
    }
}
