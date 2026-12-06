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
/// not pair. Each loop is over the characters, so none runs on for ever.
pub(super) fn tokens(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|&(_, c)| c);
    let byte = |i: usize| chars.get(i).map_or(text.len(), |&(at, _)| at);
    let word = |c: char| c == '_' || c.is_alphanumeric();
    let mut tokens: Vec<Token> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut next = 0;
    for (i, &(_, c)) in chars.iter().enumerate() {
        if i < next {
            continue;
        }
        let within = open.last().copied();
        // What the token is, none for a comment or a space, and the index
        // of the character past it.
        let (kind, end) = match c {
            '/' if at(i + 1) == Some('/') => (None, ended(&chars, i, |c| c == '\n')),
            '/' if at(i + 1) == Some('*') => (None, comment(&chars, i)?),
            '"' => (Some(Kind::Literal), quoted(&chars, i + 1, '"')? + 1),
            '\'' if at(i + 1) == Some('\\') => {
                (Some(Kind::Literal), quoted(&chars, i + 1, '\'')? + 1)
            }
            '\'' if at(i + 2) == Some('\'') => (Some(Kind::Literal), i + 3),
            c if word(c) => {
                let end = ended(&chars, i, |c| !word(c));
                let prefix: String = chars[i..end].iter().map(|&(_, c)| c).collect();
                let hashes = ended(&chars, end, |c| c != '#') - end;
                if matches!(prefix.as_str(), "r" | "br" | "cr") && at(end + hashes) == Some('"') {
                    (
                        Some(Kind::Literal),
                        raw(&chars, end + hashes + 1, hashes)? + 1,
                    )
                } else {
                    (Some(Kind::Word), end)
                }
            }
            '(' | '[' | '{' => {
                open.push(tokens.len());
                (Some(Kind::Open(c, 0)), i + 1)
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
                (Some(Kind::Close), i + 1)
            }
            c if c.is_whitespace() => (None, i + 1),
            c => (Some(Kind::Punct(c)), i + 1),
        };
        next = end;
        if let Some(kind) = kind {
            tokens.push(Token {
                kind,
                start: byte(i),
                end: byte(end),
                within,
            });
        }
    }
    open.is_empty().then_some(tokens)
}

/// The index of the first character at or past `i` that `ends`, or of the
/// end.
fn ended(chars: &[(usize, char)], i: usize, ends: impl Fn(char) -> bool) -> usize {
    chars[i..]
        .iter()
        .position(|&(_, c)| ends(c))
        .map_or(chars.len(), |n| i + n)
}

/// The index past the block comment that opens at `i`, which may hold
/// others.
fn comment(chars: &[(usize, char)], i: usize) -> Option<usize> {
    let mut depth = 0_u32;
    let mut next = i;
    for j in i..chars.len() {
        if j < next {
            continue;
        }
        match (chars[j].1, chars.get(j + 1).map(|&(_, c)| c)) {
            ('/', Some('*')) => (depth, next) = (depth + 1, j + 2),
            ('*', Some('/')) => {
                (depth, next) = (depth.checked_sub(1)?, j + 2);
                if depth == 0 {
                    return Some(next);
                }
            }
            _ => {}
        }
    }
    None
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
fn quoted(chars: &[(usize, char)], i: usize, end: char) -> Option<usize> {
    let mut next = i;
    for (j, &(_, c)) in chars.iter().enumerate().skip(i) {
        if j < next {
            continue;
        }
        match c {
            '\\' => next = j + 2,
            c if c == end => return Some(j),
            _ => {}
        }
    }
    None
}

/// The index of the last `#` that closes a raw string starting at `i`.
fn raw(chars: &[(usize, char)], i: usize, hashes: usize) -> Option<usize> {
    let closes = |j: usize| {
        chars[j].1 == '"' && (1..=hashes).all(|n| chars.get(j + n).is_some_and(|&(_, c)| c == '#'))
    };
    (i..chars.len()).find(|&j| closes(j)).map(|j| j + hashes)
}
